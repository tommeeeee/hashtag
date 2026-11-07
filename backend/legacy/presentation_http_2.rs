use crate::application::service::{
    self, Block, Credentials, MessageBody, Prompt, Recipient, Respond, Services,
};
use crate::domain::{
    entities::{NotificationItem, Profile},
    error::{AppError, ErrorKind},
};
use axum::{
    extract::{ws::{Message, WebSocket, WebSocketUpgrade}, DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::{Arc, OnceLock};
use tokio::sync::Semaphore;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use uuid::Uuid;
type AppState = Arc<Services>;
type ApiResult = Result<Json<Value>, HttpError>;
#[derive(Debug)]
pub enum HttpError {
    App(AppError),
    RateLimited {
        message: String,
        retry_after_seconds: u64,
    },
}
impl From<AppError> for HttpError {
    fn from(e: AppError) -> Self {
        HttpError::App(e)
    }
}
impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        match self {
            HttpError::App(app_err) => {
                let status = match app_err.0 {
                    ErrorKind::Invalid => StatusCode::BAD_REQUEST,
                    ErrorKind::Unauthorized => StatusCode::UNAUTHORIZED,
                    ErrorKind::Forbidden => StatusCode::FORBIDDEN,
                    ErrorKind::NotFound => StatusCode::NOT_FOUND,
                    ErrorKind::Conflict => StatusCode::CONFLICT,
                    ErrorKind::Internal => StatusCode::INTERNAL_SERVER_ERROR,
                    ErrorKind::Unavailable => StatusCode::BAD_GATEWAY,
                    ErrorKind::Timeout => StatusCode::GATEWAY_TIMEOUT,
                };
                (status, Json(json!({"error": app_err.1}))).into_response()
            }
            HttpError::RateLimited {
                message,
                retry_after_seconds,
            } => {
                let mut res = (
                    StatusCode::TOO_MANY_REQUESTS,
                    Json(json!({
                        "error": message,
                        "retry_after_seconds": retry_after_seconds
                    })),
                )
                    .into_response();
                if let Ok(val) = HeaderValue::from_str(&retry_after_seconds.to_string()) {
                    res.headers_mut()
                        .insert(axum::http::header::RETRY_AFTER, val);
                }
                res
            }
        }
    }
}
fn token(headers: &HeaderMap) -> Option<&str> {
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
    Router::new()
        .route("/health", get(|| async { Json(json!({"status":"ok"})) }))
        .route("/api/auth/otp/request", post(otp_request))
        .route("/api/auth/otp/verify", post(otp_verify))
        .route("/v1/auth/otp/request", post(otp_request))
        .route("/v1/auth/otp/verify", post(otp_verify))
        .route("/v1/auth/register", post(register))
        .route("/v1/auth/login", post(login))
        .route("/v1/profile", get(profile_get).put(profile_put))
        .route(
            "/v1/profile/birth-chart/interpret",
            post(birth_chart_interpret).layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
        )
        .route(
            "/api/profile/birth-chart/interpret",
            post(birth_chart_interpret).layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
        )
        .route("/v1/matches", post(matches))
        .route("/v2/persona", get(persona_get))
        .route("/v2/persona/extract", post(persona_extract))
        .route("/v2/persona/confirm", post(persona_confirm))
        .route("/v2/matches", post(persona_matches))
        .route("/v1/interests", get(interests).post(interest_create))
        .route("/v1/interests/{id}/respond", post(interest_respond))
        .route("/v1/conversations", get(conversations))
        .route(
            "/v1/conversations/{id}/messages",
            get(messages).post(message_create),
        )
        .route("/api/notifications", get(notifications_get))
        .route("/api/notifications/read", post(notifications_read))
        .route("/v1/notifications", get(notifications))
        .route("/v1/notifications/read", post(notifications_read))
        .route("/ws", get(ws_handler))
        .route("/v1/blocks", post(block))
        .with_state(Arc::new(services))
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(
            CorsLayer::new()
                .allow_origin(origins)
                .allow_methods([
                    axum::http::Method::GET,
                    axum::http::Method::POST,
                    axum::http::Method::PUT,
                ])
                .allow_headers([
                    axum::http::header::AUTHORIZATION,
                    axum::http::header::CONTENT_TYPE,
                ]),
        )
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn(load_shed))
}
// Bound concurrent requests and expensive password work per API process. A shared
// ingress rate limiter is still required for distributed abuse protection.
async fn load_shed(request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    static REQUESTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
    static AUTH: OnceLock<Arc<Semaphore>> = OnceLock::new();
    let Ok(_request_permit) = REQUESTS
        .get_or_init(|| Arc::new(Semaphore::new(1024)))
        .clone()
        .try_acquire_owned()
    else {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({"error":"Server busy; retry shortly"})),
        )
            .into_response();
    };
    let _auth_permit = if request.uri().path().starts_with("/v1/auth/")
        || request.uri().path().starts_with("/api/auth/")
    {
        match AUTH
            .get_or_init(|| Arc::new(Semaphore::new(128)))
            .clone()
            .try_acquire_owned()
        {
            Ok(permit) => Some(permit),
            Err(_) => {
                return (
                    StatusCode::TOO_MANY_REQUESTS,
                    Json(json!({"error":"Authentication busy; retry shortly"})),
                )
                    .into_response()
            }
        }
    } else {
        None
    };
    match tokio::time::timeout(std::time::Duration::from_secs(45), next.run(request)).await {
        Ok(response) => response,
        Err(_) => (
            StatusCode::GATEWAY_TIMEOUT,
            Json(json!({"error":"Request timed out"})),
        )
            .into_response(),
    }
}
async fn register(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Credentials>,
) -> ApiResult {
    Ok(Json(
        service::register_with_token(&service, token(&headers), input).await?,
    ))
}
async fn login(State(service): State<AppState>, Json(input): Json<Credentials>) -> ApiResult {
    Ok(Json(service::login(&service, input).await?))
}
async fn profile_get(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(service::profile_get(&service, token(&headers)).await?))
}
async fn interests(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(service::interests(&service, token(&headers)).await?))
}
async fn conversations(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(
        service::conversations(&service, token(&headers)).await?,
    ))
}
async fn notifications(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(
        service::notifications(&service, token(&headers)).await?,
    ))
}
async fn enforce_user_rate_limit(
    store: &dyn crate::application::ports::Repository,
    limiter: Option<&Arc<dyn crate::application::ports::RateLimiterPort>>,
    user_id: &str,
    action: &str,
    window_secs: u64,
    max_requests: i64,
) -> Result<(), HttpError> {
    let key = format!("ratelimit:{action}:{user_id}");

    if let Some(limiter) = limiter {
        match limiter.check(&key, window_secs, max_requests).await {
            Ok((true, _)) => return Ok(()),
            Ok((false, retry_after)) => {
                return Err(HttpError::RateLimited {
                    message: format!("Rate limit exceeded for {action}. Please try again shortly."),
                    retry_after_seconds: retry_after.max(1),
                })
            }
            Err(error) => {
                tracing::warn!(error = %error, "Shared rate limiter unavailable; using store fallback")
            }
        }
    }

    // Store-backed fallback rate limiter when Redis is offline
    let now = Utc::now().timestamp();
    let mut count = 1i64;
    let mut reset_at = now + (window_secs as i64);
    if let Ok(Some(existing)) = store.get("rate_limit", &key).await {
        let prev_reset = existing["reset_at"].as_i64().unwrap_or(0);
        if prev_reset > now {
            count = existing["count"].as_i64().unwrap_or(0) + 1;
            reset_at = prev_reset;
            if count > max_requests {
                let retry = (reset_at - now).max(1) as u64;
                return Err(HttpError::RateLimited {
                    message: format!("Rate limit exceeded for {action}. Please try again shortly."),
                    retry_after_seconds: retry,
                });
            }
        }
    }
    let _ = store
        .put(
            "rate_limit",
            &key,
            user_id,
            "",
            json!({ "count": count, "reset_at": reset_at }),
        )
        .await;
    Ok(())
}

#[derive(Deserialize)]
pub struct BirthChartImageInput {
    pub image_base64: String,
    pub birth_date: Option<String>,
    pub file_name: Option<String>,
}

async fn birth_chart_interpret(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<BirthChartImageInput>,
) -> ApiResult {
    let tok = token(&headers);
    let uid = authenticate_token(service.repository.as_ref(), tok).await?;
    enforce_user_rate_limit(service.repository.as_ref(), service.rate_limiter.as_ref(), &uid, "birth_chart_interpret", 60, 20)
        .await?;

    let mut birth_date_hint = input.birth_date.clone();
    let existing_profile_val = service.repository.get("profile", &uid).await.ok().flatten();
    if birth_date_hint.is_none() {
        birth_date_hint = existing_profile_val
            .as_ref()
            .and_then(|v| v["birth_date"].as_str().map(str::to_owned));
    }

    let reading = crate::infrastructure::matching::interpret_natal_chart_image(
        &input.image_base64,
        birth_date_hint.as_deref(),
        input.file_name.as_deref(),
    )
    .await
    .map_err(|e| AppError(ErrorKind::Invalid, e))?;

    // If user already has a saved profile, automatically update its birth_chart field
    if let Some(mut p_val) = existing_profile_val {
        if let Some(obj) = p_val.as_object_mut() {
            obj.insert("birth_chart".into(), json!(reading.summary_text));
        }
        let _ = service
            .repository
            .put("profile", &uid, &uid, "", p_val)
            .await;
    }

    Ok(Json(json!({
        "status": "interpreted",
        "interpretation": reading,
        "birth_chart": reading.summary_text
    })))
}

async fn profile_put(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Profile>,
) -> ApiResult {
    let tok = token(&headers);
    if let Ok(uid) = authenticate_token(service.repository.as_ref(), tok).await {
        let max_profile_puts: i64 = std::env::var("RATE_LIMIT_PROFILE_PER_MIN")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(30);
        enforce_user_rate_limit(service.repository.as_ref(), service.rate_limiter.as_ref(), &uid, "profile_put", 60, max_profile_puts).await?;
    }
    Ok(Json(
        service::profile_put(&service, tok, input).await?,
    ))
}
async fn matches(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Prompt>,
) -> ApiResult {
    let tok = token(&headers);
    if let Ok(uid) = authenticate_token(service.repository.as_ref(), tok).await {
        let max_matches: i64 = std::env::var("RATE_LIMIT_MATCHES_PER_MIN")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(30);
        enforce_user_rate_limit(service.repository.as_ref(), service.rate_limiter.as_ref(), &uid, "matches", 60, max_matches).await?;
    }
    Ok(Json(
        service::matches(&service, tok, input).await?,
    ))
}
async fn interest_create(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Recipient>,
) -> ApiResult {
    Ok(Json(
        service::interest_create(&service, token(&headers), input).await?,
    ))
}
async fn block(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Block>,
) -> ApiResult {
    Ok(Json(
        service::block(&service, token(&headers), input).await?,
    ))
}
async fn messages(
    State(service): State<AppState>,
    headers: HeaderMap,
    Path(iid): Path<String>,
) -> ApiResult {
    Ok(Json(
        service::messages(&service, token(&headers), iid).await?,
    ))
}
async fn interest_respond(
    State(service): State<AppState>,
    headers: HeaderMap,
    Path(iid): Path<String>,
    Json(input): Json<Respond>,
) -> ApiResult {
    Ok(Json(
        service::interest_respond(&service, token(&headers), iid, input).await?,
    ))
}
async fn message_create(
    State(service): State<AppState>,
    headers: HeaderMap,
    Path(iid): Path<String>,
    Json(input): Json<MessageBody>,
) -> ApiResult {
    Ok(Json(
        service::message_create(&service, token(&headers), iid, input).await?,
    ))
}

static REALTIME_BROADCAST: OnceLock<tokio::sync::broadcast::Sender<(String, String)>> = OnceLock::new();

pub fn get_realtime_sender() -> tokio::sync::broadcast::Sender<(String, String)> {
    REALTIME_BROADCAST
        .get_or_init(|| {
            let (tx, _) = tokio::sync::broadcast::channel(1024);
            tx
        })
        .clone()
}

async fn authenticate_token(
    store: &dyn crate::application::ports::Repository,
    token: Option<&str>,
) -> Result<String, AppError> {
    let unauthorized = || AppError(ErrorKind::Unauthorized, "Authentication required".into());
    let token = token.ok_or_else(unauthorized)?;
    let hash = format!("{:x}", Sha256::digest(token.as_bytes()));
    let session = store
        .get("session", &hash)
        .await?
        .ok_or_else(unauthorized)?;
    if session["expires_at"].as_i64().unwrap_or(0) < Utc::now().timestamp() {
        return Err(unauthorized());
    }
    session["user_id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(unauthorized)
}

async fn blocked(
    store: &dyn crate::application::ports::Repository,
    a: &str,
    b: &str,
) -> Result<bool, AppError> {
    Ok(store.get("block", &format!("{a}:{b}")).await?.is_some()
        || store.get("block", &format!("{b}:{a}")).await?.is_some())
}

fn validate_and_normalize_phone(phone: &str) -> Result<String, AppError> {
    let clean: String = phone
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')' | '.'))
        .collect();
    if clean.is_empty() || clean.len() > 32 {
        return Err(AppError(ErrorKind::Invalid, "Phone number is required".into()));
    }
    let normalized = if clean.len() == 10 && clean.starts_with('0') && clean.chars().all(|c| c.is_ascii_digit()) {
        format!("+66{}", &clean[1..])
    } else if !clean.starts_with('+') {
        format!("+{}", clean)
    } else {
        clean
    };
    let digits = normalized.strip_prefix('+').unwrap_or(&normalized);
    if digits.len() < 7 || digits.len() > 15 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError(
            ErrorKind::Invalid,
            "Valid international phone number required".into(),
        ));
    }
    Ok(normalized)
}

fn generate_otp_code() -> String {
    let random = Uuid::new_v4().as_u128() as u32;
    format!("{:06}", random % 1_000_000)
}

#[derive(Deserialize)]
pub struct OtpRequestInput {
    pub phone: String,
}

async fn otp_request(
    State(service): State<AppState>,
    Json(input): Json<OtpRequestInput>,
) -> ApiResult {
    let phone = validate_and_normalize_phone(&input.phone)?;
    let cooldown_sec: u64 = 60;
    let ttl_sec: u64 = 300;
    let now = Utc::now().timestamp();
    let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");

    // Shared atomic OTP port (Redis Lua when configured, in-memory otherwise).
    if let Some(otp) = &service.otp {
        let cooldown = otp.request_otp(&phone).await.map_err(|error| match error {
            crate::domain::error::DomainError::OtpRateLimited => HttpError::App(AppError(
                ErrorKind::Conflict,
                "Please wait before requesting another OTP code".into(),
            )),
            other => HttpError::App(AppError::from(other)),
        })?;
        let body = if demo {
            json!({
                "status": "sent",
                "cooldown_sec": cooldown,
                "demo_code": otp.last_mock_code(&phone)
            })
        } else {
            json!({
                "status": "sent",
                "cooldown_sec": cooldown
            })
        };
        return Ok(Json(body));
    }

    // Store-backed fallback when no OTP port is wired (offline tests).
    let mut issued_code = String::new();
    {
        let store = service.repository.as_ref();
        if let Some(existing) = store.get("otp_cooldown", &phone).await? {
            let expires_at = existing["expires_at"].as_i64().unwrap_or(0);
            if expires_at > now {
                return Err(AppError(
                    ErrorKind::Conflict,
                    "Please wait before requesting another OTP code".into(),
                ).into());
            }
        }

        let mut hourly_requests = 1;
        if let Some(existing_hour) = store.get("otp_hourly", &phone).await? {
            let reset_at = existing_hour["reset_at"].as_i64().unwrap_or(0);
            if reset_at > now {
                hourly_requests = existing_hour["count"].as_i64().unwrap_or(0) + 1;
                if hourly_requests > 5 {
                    return Err(AppError(
                        ErrorKind::Forbidden,
                        "Too many OTP requests this hour. Please try again later.".into(),
                    ).into());
                }
            }
        }
        store
            .put(
                "otp_hourly",
                &phone,
                &phone,
                "",
                json!({
                    "count": hourly_requests,
                    "reset_at": now + 3600
                }),
            )
            .await?;

        store
            .put(
                "otp_cooldown",
                &phone,
                &phone,
                "",
                json!({
                    "expires_at": now + (cooldown_sec as i64)
                }),
            )
            .await?;

        let code = generate_otp_code();
        issued_code = code.clone();
        tracing::info!("[OTP MOCK] Sent OTP {} to {}", code, phone);
        eprintln!("[OTP MOCK] Sent OTP {} to {}", code, phone);

        store
            .put(
                "otp",
                &phone,
                &phone,
                "",
                json!({
                    "code": code,
                    "attempts": 0,
                    "expires_at": now + (ttl_sec as i64)
                }),
            )
            .await?;
    }

    let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");
    if demo {
        Ok(Json(json!({
            "status": "sent",
            "cooldown_sec": cooldown_sec,
            "demo_code": issued_code
        })))
    } else {
        Ok(Json(json!({
            "status": "sent",
            "cooldown_sec": cooldown_sec
        })))
    }
}

#[derive(Deserialize)]
pub struct OtpVerifyInput {
    pub phone: String,
    pub code: String,
}

async fn otp_verify(
    State(service): State<AppState>,
    Json(input): Json<OtpVerifyInput>,
) -> ApiResult {
    let phone = validate_and_normalize_phone(&input.phone)?;
    let code = input.code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err(HttpError::App(AppError(
            ErrorKind::Invalid,
            "Enter the 6-digit OTP code".into(),
        )));
    }

    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into());
    let mut redis_used = false;
    let mut matched = false;

    if let Ok(client) = redis::Client::open(redis_url) {
        if let Ok(mut con) = client.get_multiplexed_async_connection().await {
            let otp_key = format!("otp:code:{}", phone);
            let val: Option<String> = redis::cmd("GET")
                .arg(&otp_key)
                .query_async(&mut con)
                .await
                .unwrap_or(None);

            if let Some(raw) = val {
                if let Ok(mut parsed) = serde_json::from_str::<Value>(&raw) {
                    let attempts = parsed["attempts"].as_i64().unwrap_or(0);
                    if attempts >= 5 {
                        let _: () = redis::cmd("DEL")
                            .arg(&otp_key)
                            .query_async(&mut con)
                            .await
                            .unwrap_or(());
                        return Err(HttpError::App(AppError(
                            ErrorKind::Forbidden,
                            "Too many failed OTP verification attempts. Lockout triggered. Request a new OTP.".into(),
                        )));
                    }

                    let stored_code = parsed["code"].as_str().unwrap_or("");
                    if stored_code == code {
                        matched = true;
                        let _: () = redis::cmd("DEL")
                            .arg(&otp_key)
                            .query_async(&mut con)
                            .await
                            .unwrap_or(());
                    } else {
                        parsed["attempts"] = json!(attempts + 1);
                        let ttl: i64 = redis::cmd("TTL")
                            .arg(&otp_key)
                            .query_async(&mut con)
                            .await
                            .unwrap_or(300);
                        let _: () = redis::cmd("SETEX")
                            .arg(&otp_key)
                            .arg(if ttl > 0 { ttl } else { 300 })
                            .arg(parsed.to_string())
                            .query_async(&mut con)
                            .await
                            .unwrap_or(());
                    }
                }
            }
            redis_used = true;
        }
    }

    if !redis_used {
        let store = service.repository.as_ref();
        let record = store.get("otp", &phone).await?.ok_or_else(|| {
            AppError(
                ErrorKind::Unauthorized,
                "OTP is incorrect, expired or already used. Request a new code if necessary.".into(),
            )
        })?;
        let now = Utc::now().timestamp();
        let expires_at = record["expires_at"].as_i64().unwrap_or(0);
        if expires_at < now {
            store
                .put("otp", &phone, &phone, "", json!({"expired": true, "expires_at": 0}))
                .await?;
            return Err(HttpError::App(AppError(
                ErrorKind::Unauthorized,
                "OTP has expired. Request a new code.".into(),
            )));
        }

        let attempts = record["attempts"].as_i64().unwrap_or(0);
        if attempts >= 5 {
            store
                .put("otp", &phone, &phone, "", json!({"locked": true, "expires_at": 0}))
                .await?;
            return Err(HttpError::App(AppError(
                ErrorKind::Forbidden,
                "Too many failed OTP verification attempts. Lockout triggered. Request a new OTP.".into(),
            )));
        }

        let stored_code = record["code"].as_str().unwrap_or("");
        if stored_code == code {
            matched = true;
            store
                .put("otp", &phone, &phone, "", json!({"consumed": true, "expires_at": 0}))
                .await?;
        } else {
            let mut updated = record.clone();
            updated["attempts"] = json!(attempts + 1);
            store.put("otp", &phone, &phone, "", updated).await?;
        }
    }

    if !matched {
        return Err(HttpError::App(AppError(
            ErrorKind::Unauthorized,
            "OTP is incorrect, expired or already used. Request a new code if necessary.".into(),
        )));
    }

    let store = service.repository.as_ref();
    let user_id = match store.get("phone_account", &phone).await? {
        Some(acc) => acc["id"].as_str().unwrap_or("").to_string(),
        None => {
            let new_id = Uuid::new_v4().to_string();
            let created = store
                .create(
                    "phone_account",
                    &phone,
                    &new_id,
                    "",
                    json!({ "id": new_id, "phone": phone }),
                )
                .await?;
            if !created {
                store
                    .get("phone_account", &phone)
                    .await?
                    .and_then(|a| a["id"].as_str().map(str::to_owned))
                    .unwrap_or(new_id)
            } else {
                new_id
            }
        }
    };
    if let Ok(uid_uuid) = Uuid::parse_str(&user_id) {
        let _ = store
            .create_phone_user(&crate::domain::entities::User::with_id(uid_uuid, &phone))
            .await;
    }

    let token = format!("{}{}", Uuid::new_v4(), Uuid::new_v4());
    let token_hash = format!("{:x}", Sha256::digest(token.as_bytes()));
    store
        .put(
            "session",
            &token_hash,
            &user_id,
            "",
            json!({
                "user_id": user_id,
                "expires_at": Utc::now().timestamp() + 604800
            }),
        )
        .await?;

    Ok(Json(json!({
        "token": token,
        "user": {
            "id": user_id,
            "phone": phone
        }
    })))
}

#[derive(Deserialize, Default)]
pub struct NotificationQuery {
    pub since: Option<String>,
    pub limit: Option<usize>,
}

async fn notifications_get(
    State(service): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<NotificationQuery>,
) -> Result<Json<Vec<NotificationItem>>, HttpError> {
    let store = service.repository.as_ref();
    let uid = authenticate_token(store, token(&headers)).await?;
    let limit = params.limit.unwrap_or(50).clamp(1, 100);
    let user_uuid = Uuid::parse_str(&uid).unwrap_or_else(|_| Uuid::new_v4());

    let mut items = if let Ok(notes) = store.list_notifications(user_uuid, params.since.as_deref(), limit).await {
        notes
    } else {
        let raw_list = store.list("notification", Some(&uid)).await?;
        let mut list = Vec::new();
        for n in raw_list {
            let actor_id = n["actor_id"].as_str().unwrap_or("");
            if !actor_id.is_empty() && blocked(store, &uid, actor_id).await? {
                continue;
            }

            let created_at_str = n["created_at"].as_str().unwrap_or("");
            let id_str = n["id"].as_str().unwrap_or("");

            if let Some(ref since) = params.since {
                if !since.is_empty() && (created_at_str <= since.as_str() && id_str <= since.as_str()) {
                    continue;
                }
            }

            let title = n["title"].as_str().map(str::to_owned).unwrap_or_else(|| {
                match n["kind"].as_str().unwrap_or("") {
                    "interest" => "New Interest".into(),
                    "accepted" => "Match Accepted".into(),
                    "rejected" => "Interest Declined".into(),
                    "message" => "New Message".into(),
                    _ => "Notification".into(),
                }
            });

            let body = n["body"].as_str().map(str::to_owned).unwrap_or_else(|| {
                match n["kind"].as_str().unwrap_or("") {
                    "interest" => "Someone expressed interest in your profile!".into(),
                    "accepted" => "Your interest was accepted! You can now chat.".into(),
                    "rejected" => "Your interest was not accepted.".into(),
                    "message" => "You have received a new message.".into(),
                    _ => "You have a new update.".into(),
                }
            });

            let read_at = n
                .get("read_at")
                .and_then(|v| v.as_str())
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            let created_at = chrono::DateTime::parse_from_rfc3339(created_at_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());

            let id = Uuid::parse_str(id_str).unwrap_or_else(|_| Uuid::new_v4());

            list.push(NotificationItem {
                id,
                user_id: user_uuid,
                title,
                body,
                read_at,
                created_at,
            });
        }
        list
    };

    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    if items.len() > limit {
        items.truncate(limit);
    }

    Ok(Json(items))
}

#[derive(Deserialize)]
pub struct NotificationReadInput {
    pub ids: Vec<String>,
}

async fn notifications_read(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<NotificationReadInput>,
) -> ApiResult {
    let store = service.repository.as_ref();
    let uid = authenticate_token(store, token(&headers)).await?;
    let user_uuid = Uuid::parse_str(&uid).unwrap_or_else(|_| Uuid::new_v4());

    let uuids: Vec<Uuid> = input
        .ids
        .iter()
        .filter_map(|s| Uuid::parse_str(s).ok())
        .collect();

    let _ = store.mark_notifications_read(user_uuid, &uuids).await;

    let now_str = Utc::now().to_rfc3339();
    for id_str in &input.ids {
        if let Some(mut n) = store.get("notification", id_str).await? {
            let owner = n["owner"].as_str().or_else(|| n["user_id"].as_str()).unwrap_or("");
            if owner.is_empty() || owner == uid {
                n["read_at"] = json!(now_str);
                store.put("notification", id_str, &uid, "", n).await?;
            }
        }
    }

    Ok(Json(json!({ "status": "ok", "marked": input.ids.len() })))
}

#[derive(Deserialize, Default)]
pub struct WsConnectQuery {
    pub token: Option<String>,
    pub access_token: Option<String>,
    #[serde(alias = "userId")]
    pub user_id: Option<String>,
    pub last_seen: Option<String>,
    pub since: Option<String>,
    pub cursor: Option<String>,
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    Query(query): Query<WsConnectQuery>,
    State(service): State<AppState>,
) -> Response {
    let token_candidate = token(&headers)
        .or(query.token.as_deref())
        .or(query.access_token.as_deref());

    let user_id = match token_candidate {
        Some(t) if !t.trim().is_empty() => {
            match authenticate_token(service.repository.as_ref(), Some(t)).await {
                Ok(uid) => uid,
                Err(_) => return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response(),
            }
        }
        _ => {
            let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");
            if let Some(uid) = query.user_id.filter(|u| demo && !u.trim().is_empty()) {
                uid
            } else {
                return (StatusCode::UNAUTHORIZED, "Missing authorization token").into_response();
            }
        }
    };

    let last_seen = query.last_seen.or(query.since).or(query.cursor);

    ws.on_upgrade(move |socket| handle_websocket_connection(socket, user_id, last_seen, service))
}

async fn handle_websocket_connection(
    mut socket: WebSocket,
    user_id: String,
    last_seen: Option<String>,
    service: AppState,
) {
    // 1. Reconnect Catch-up:
    if let Some(ref since) = last_seen {
        if !since.is_empty() {
            let store = service.repository.as_ref();
            let user_uuid = Uuid::parse_str(&user_id).unwrap_or_else(|_| Uuid::new_v4());
            let missed_items = if let Ok(notes) = store.list_notifications(user_uuid, Some(since), 50).await {
                notes
            } else if let Ok(raw_notes) = store.list("notification", Some(&user_id)).await {
                let mut list = Vec::new();
                for n in raw_notes {
                    let created_at_str = n["created_at"].as_str().unwrap_or("");
                    let id_str = n["id"].as_str().unwrap_or("");
                    if (created_at_str > since.as_str() || id_str > since.as_str()) && n.get("read_at").is_none() {
                        let title = n["title"].as_str().unwrap_or("Notification").to_string();
                        let body = n["body"].as_str().unwrap_or("").to_string();
                        let created_at = chrono::DateTime::parse_from_rfc3339(created_at_str)
                            .map(|dt| dt.with_timezone(&Utc))
                            .unwrap_or_else(|_| Utc::now());
                        let id = Uuid::parse_str(id_str).unwrap_or_else(|_| Uuid::new_v4());
                        list.push(NotificationItem {
                            id,
                            user_id: user_uuid,
                            title,
                            body,
                            read_at: None,
                            created_at,
                        });
                    }
                }
                list
            } else {
                Vec::new()
            };

            if !missed_items.is_empty() {
                let catchup_msg = json!({
                    "type": "catch_up",
                    "notifications": missed_items
                });
                let _ = socket.send(Message::Text(catchup_msg.to_string().into())).await;
            }
        }
    }

    // 2. Channel and Subscription:
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into());
    let sub_channel = format!("user:{}", user_id);
    let alt_channel = format!("channel:{}", user_id);
    let uid_channel = user_id.clone();
    let tx_redis = tx.clone();

    let redis_task = tokio::task::spawn_blocking(move || {
        if let Ok(client) = redis::Client::open(redis_url) {
            if let Ok(mut con) = client.get_connection() {
                let mut pubsub = con.as_pubsub();
                let _ = pubsub.subscribe(&sub_channel);
                let _ = pubsub.subscribe(&alt_channel);
                let _ = pubsub.subscribe(&uid_channel);
                let _ = pubsub.set_read_timeout(Some(std::time::Duration::from_millis(500)));
                while !tx_redis.is_closed() {
                    match pubsub.get_message() {
                        Ok(msg) => {
                            if let Ok(payload) = msg.get_payload::<String>() {
                                if tx_redis.send(payload).is_err() {
                                    break;
                                }
                            }
                        }
                        Err(e) if e.is_timeout() => {
                            continue;
                        }
                        Err(_) => break,
                    }
                }
            }
        }
    });

    let mut broadcast_rx = get_realtime_sender().subscribe();
    let uid_filter = user_id.clone();
    let tx_broadcast = tx.clone();

    let local_task = tokio::spawn(async move {
        let user_chan = format!("user:{uid_filter}");
        let alt_chan = format!("channel:{uid_filter}");
        while let Ok((target, message)) = broadcast_rx.recv().await {
            if target == uid_filter
                || target == user_chan
                || target == alt_chan
                || target == "*"
            {
                if tx_broadcast.send(message).is_err() {
                    break;
                }
            }
        }
    });

    // 3. WebSocket message loop:
    loop {
        tokio::select! {
            Some(event_str) = rx.recv() => {
                if socket.send(Message::Text(event_str.into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if text == "ping" || text.contains("\"ping\"") {
                            let _ = socket.send(Message::Text("{\"type\":\"pong\"}".into())).await;
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        let _ = socket.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    local_task.abort();
    redis_task.abort();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::store::Store;

    #[tokio::test]
    async fn test_per_user_rate_limit_enforces_quota_and_retry_after() {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        let uid = format!("test_user_{}", Uuid::new_v4());

        // Allow first 2 requests within a 60s window
        assert!(enforce_user_rate_limit(&store, None, &uid, "matches_test", 60, 2).await.is_ok());
        assert!(enforce_user_rate_limit(&store, None, &uid, "matches_test", 60, 2).await.is_ok());

        // 3rd request must be rejected with HTTP 429 RateLimited and retry_after_seconds > 0
        let err = enforce_user_rate_limit(&store, None, &uid, "matches_test", 60, 2)
            .await
            .expect_err("3rd request must exceed rate limit");
        match err {
            HttpError::RateLimited {
                message,
                retry_after_seconds,
            } => {
                assert!(message.contains("matches_test"));
                assert!(retry_after_seconds >= 1 && retry_after_seconds <= 60);
            }
            other => panic!("Expected HttpError::RateLimited, got {other:?}"),
        }
    }
}

fn persona_service(service: &Services) -> Result<&crate::application::persona::PersonaServices, HttpError> {
    service.persona.as_deref().ok_or_else(|| AppError(ErrorKind::Unavailable, "Matching provider is not configured".into()).into())
}
async fn persona_get(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(crate::application::persona::get(persona_service(&service)?, token(&headers)).await?))
}
async fn persona_extract(State(service): State<AppState>, headers: HeaderMap,
    Json(input): Json<crate::application::persona::ExtractRequest>) -> ApiResult {
    let uid = service::user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(service.repository.as_ref(), service.rate_limiter.as_ref(), &uid, "persona_extract", 60, 10).await?;
    Ok(Json(crate::application::persona::extract(persona_service(&service)?, token(&headers), input).await?))
}
async fn persona_confirm(State(service): State<AppState>, headers: HeaderMap,
    Json(input): Json<crate::application::persona::ConfirmRequest>) -> ApiResult {
    let uid = service::user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(service.repository.as_ref(), service.rate_limiter.as_ref(), &uid, "persona_confirm", 60, 10).await?;
    Ok(Json(crate::application::persona::confirm(persona_service(&service)?, token(&headers), input).await?))
}
async fn persona_matches(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    let uid = service::user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(service.repository.as_ref(), service.rate_limiter.as_ref(), &uid, "persona_search", 60, 20).await?;
    Ok(Json(crate::application::persona::matches(persona_service(&service)?, token(&headers)).await?))
}
