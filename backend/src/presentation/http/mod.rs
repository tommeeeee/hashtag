//! HTTP presentation layer.
//!
//! - [`router`] wires routes to handlers and applies cross-cutting middleware.
//! - [`handlers`] translate HTTP requests/responses into use-case calls.
//! - [`middleware`] holds request admission, auth resolution, and rate limiting.
//! - [`error::HttpError`] maps application errors onto HTTP status codes.
//!
//! No business rules live in this layer; handlers only parse input, authenticate,
//! enforce quotas, and delegate to `application::usecases`.

pub mod error;
mod handlers;
mod realtime_hub;
pub(crate) use realtime_hub::register_controlled_realtime_client;
pub use realtime_hub::{
    dispatch_realtime_event, register_realtime_client, unregister_realtime_client,
};
pub(crate) mod middleware;

pub use error::HttpError;

use crate::application::services::Services;
use axum::{
    extract::DefaultBodyLimit,
    http::{HeaderMap, HeaderValue},
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::Arc;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use handlers::{auth, match_history, matching, media, notifications, persona, profile, social, ws};

pub(crate) type AppState = Arc<Services>;
pub(crate) type ApiResult = Result<Json<Value>, HttpError>;

pub(crate) fn token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
}

pub fn router(services: impl Into<Arc<Services>>) -> Router {
    let origins_raw = std::env::var("CORS_ORIGINS").unwrap_or_else(|_| {
        "http://localhost:8081,http://localhost:19006,http://127.0.0.1:8081".into()
    });
    let is_wildcard = origins_raw.trim() == "*";
    let origins: Vec<HeaderValue> = origins_raw
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let services = services.into();
    let http_role = std::env::var("HTTP_ROLE")
        .unwrap_or_else(|_| "all".into())
        .to_lowercase();
    let mut routes = Router::new().route("/health", get(|| async { Json(json!({"status":"ok"})) }));

    if !matches!(http_role.as_str(), "chat" | "worker") {
        routes = routes
            .route("/v1/profile/photos", get(media::list).post(media::intents))
            .route(
                "/v1/profile/photos/order",
                axum::routing::put(media::reorder),
            )
            .route("/v1/profile/photos/{id}/finalize", post(media::finalize))
            .route(
                "/v1/profile/photos/{id}",
                axum::routing::delete(media::delete),
            )
            .route("/v1/profiles/{id}/photos", get(media::public))
            .route(
                "/v1/media-sandbox/{*key}",
                get(media::sandbox_get)
                    .put(media::sandbox_put)
                    .layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
            )
            .route("/v1/auth/otp/request", post(auth::otp_request))
            .route("/v1/auth/otp/verify", post(auth::otp_verify))
            .route("/v1/auth/bind-phones", post(auth::bind_phones))
            .route("/v1/auth/set-interest", post(auth::set_interest))
            .route("/v1/auth/register", post(auth::register))
            .route("/v1/auth/login", post(auth::login))
            .route(
                "/v1/profile",
                get(profile::profile_get).put(profile::profile_put),
            )
            .route(
                "/v1/profile/charts",
                get(profile::birth_charts_get)
                    .post(profile::birth_charts_generate)
                    .delete(profile::birth_charts_clear),
            )
            .route(
                "/v1/profile/charts/stories",
                post(profile::chart_stories_generate).layer(DefaultBodyLimit::max(128 * 1024)),
            )
            .route(
                "/v1/profile/details",
                get(profile::profile_details_get).put(profile::profile_details_put),
            )
            .route("/v1/profile/birth-places", get(profile::birth_place_search))
            .route(
                "/v1/profile/birth-chart/interpret",
                post(profile::birth_chart_interpret).layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
            )
            .route("/v1/matches", post(matching::matches))
            .route("/v2/persona/look-suggestion", post(persona::suggest_look))
            .route(
                "/v2/persona/chart",
                post(persona::save_chart).delete(persona::clear_chart),
            )
            .route("/v2/persona/facts", post(persona::save_facts))
            .route("/v2/persona", get(persona::persona_get))
            .route("/v2/persona/extract", post(persona::persona_extract))
            .route("/v2/persona/confirm", post(persona::persona_confirm))
            .route(
                "/v2/persona/batch-publish",
                post(persona::persona_batch_publish).layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
            )
            .route(
                "/v2/matches",
                post(persona::persona_matches).get(persona::persona_matches),
            )
            .route("/v2/agent/chat", post(persona::persona_agent_chat))
            .route("/v2/match-history", get(match_history::history))
            .route("/v2/match-insights", get(match_history::insights))
            .route(
                "/v1/interests",
                get(social::interests).post(social::interest_create),
            )
            .route("/v1/interests/{id}/respond", post(social::interest_respond))
            .route("/v1/conversations", get(social::conversations))
            .route(
                "/v1/conversations/{id}/messages",
                get(social::messages).post(social::message_create),
            )
            .route(
                "/v1/conversations/{id}/read",
                post(social::conversation_read),
            )
            // Legacy alias kept for the mobile notifications feed; the /v1 variant
            // below is served by a different handler (social::notifications).
            .route("/api/notifications", get(notifications::notifications_get))
            .route("/v1/notifications", get(social::notifications))
            .route(
                "/v1/notifications/read",
                post(notifications::notifications_read),
            )
            .route("/v1/blocks", post(social::block));
    }
    if matches!(http_role.as_str(), "all" | "chat") {
        routes = routes.route("/ws", get(ws::ws_handler));
    }

    let cors = if is_wildcard {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([
                axum::http::Method::GET,
                axum::http::Method::POST,
                axum::http::Method::PUT,
                axum::http::Method::DELETE,
            ])
            .allow_headers([
                axum::http::header::AUTHORIZATION,
                axum::http::header::CONTENT_TYPE,
                axum::http::HeaderName::from_static(middleware::REQUEST_ID_HEADER),
            ])
            .expose_headers([axum::http::HeaderName::from_static(
                middleware::REQUEST_ID_HEADER,
            )])
    };

    routes
        .with_state(services)
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(cors)
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|request: &axum::http::Request<axum::body::Body>| {
                    let request_id = request
                        .headers()
                        .get(middleware::REQUEST_ID_HEADER)
                        .and_then(|value| value.to_str().ok())
                        .unwrap_or("-");
                    tracing::info_span!(
                        "http_request",
                        method = %request.method(),
                        path = %request.uri().path(),
                        request_id,
                    )
                })
                .on_response(
                    tower_http::trace::DefaultOnResponse::new().level(tracing::Level::INFO),
                ),
        )
        .layer(axum::middleware::from_fn(middleware::load_shed))
        .layer(axum::middleware::from_fn(middleware::request_id))
}
