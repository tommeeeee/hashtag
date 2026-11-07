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
use std::sync::{Arc, OnceLock};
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

pub fn router(services: Services) -> Router {
    let origins = std::env::var("CORS_ORIGINS").unwrap_or_else(|_| {
        "http://localhost:8081,http://localhost:19006,http://127.0.0.1:8081".into()
    });
    let origins: Vec<HeaderValue> = origins
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let services = Arc::new(services);
    crate::infrastructure::media_worker::spawn(&services);
    Router::new()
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
        .route("/health", get(|| async { Json(json!({"status":"ok"})) }))
        .route("/api/auth/otp/request", post(auth::otp_request))
        .route("/api/auth/otp/verify", post(auth::otp_verify))
        .route("/v1/auth/otp/request", post(auth::otp_request))
        .route("/v1/auth/otp/verify", post(auth::otp_verify))
        .route("/v1/auth/register", post(auth::register))
        .route("/v1/auth/login", post(auth::login))
        .route(
            "/v1/profile",
            get(profile::profile_get).put(profile::profile_put),
        )
        .route(
            "/v1/profile/birth-chart/interpret",
            post(profile::birth_chart_interpret).layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
        )
        .route(
            "/api/profile/birth-chart/interpret",
            post(profile::birth_chart_interpret).layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
        )
        .route("/v1/matches", post(matching::matches))
        .route("/v2/persona", get(persona::persona_get))
        .route("/v2/persona/extract", post(persona::persona_extract))
        .route("/v2/persona/confirm", post(persona::persona_confirm))
        .route("/v2/matches", post(persona::persona_matches))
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
        .route("/api/notifications", get(notifications::notifications_get))
        .route(
            "/api/notifications/read",
            post(notifications::notifications_read),
        )
        .route("/v1/notifications", get(social::notifications))
        .route(
            "/v1/notifications/read",
            post(notifications::notifications_read),
        )
        .route("/ws", get(ws::ws_handler))
        .route("/v1/blocks", post(social::block))
        .with_state(services)
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(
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
                ]),
        )
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn(middleware::load_shed))
}

static REALTIME_BROADCAST: OnceLock<tokio::sync::broadcast::Sender<(String, String)>> =
    OnceLock::new();

pub fn get_realtime_sender() -> tokio::sync::broadcast::Sender<(String, String)> {
    REALTIME_BROADCAST
        .get_or_init(|| {
            let (tx, _) = tokio::sync::broadcast::channel(1024);
            tx
        })
        .clone()
}
