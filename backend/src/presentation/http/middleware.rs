//! HTTP middleware: admission control, bearer-token resolution, per-user quotas.

use super::HttpError;
use crate::application::{
    ports::{RateLimiterPort, Repository},
    services::support::hash,
};
use crate::domain::error::{AppError, ErrorKind};
use axum::{
    extract::Request,
    http::{HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use serde_json::json;
use std::sync::{Arc, OnceLock};
use tokio::sync::Semaphore;

pub(crate) const REQUEST_ID_HEADER: &str = "x-request-id";

/// Accepts a caller-supplied `x-request-id` (validated) or generates one, echoes it on the
/// response, and scopes the whole request so use cases and outbox writes can correlate events.
/// Runs outside the TraceLayer so the span and every nested log carry the same id.
pub(crate) async fn request_id(mut request: Request, next: Next) -> Response {
    let request_id = request
        .headers()
        .get(REQUEST_ID_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| {
            !value.is_empty() && value.len() <= 64 && value.chars().all(|c| c.is_ascii_graphic())
        })
        .map(str::to_owned)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let header_value =
        HeaderValue::from_str(&request_id).expect("request id validated as header-safe");
    request
        .headers_mut()
        .insert(REQUEST_ID_HEADER, header_value.clone());
    let mut response = crate::telemetry::scope_request_id(request_id, next.run(request)).await;
    response
        .headers_mut()
        .insert(REQUEST_ID_HEADER, header_value);
    response
}

// Bound concurrent requests and expensive password work per API process. A shared
// ingress rate limiter is still required for distributed abuse protection.
pub(crate) async fn load_shed(request: Request, next: Next) -> Response {
    static REQUESTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
    static AUTH: OnceLock<Arc<Semaphore>> = OnceLock::new();
    let max_requests = || {
        std::env::var("MAX_INFLIGHT_REQUESTS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(4096)
    };
    let max_auth = || {
        std::env::var("MAX_INFLIGHT_AUTH")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(256)
    };
    let req_sem = REQUESTS
        .get_or_init(|| Arc::new(Semaphore::new(max_requests())))
        .clone();
    let _request_permit = match req_sem.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => {
            match tokio::time::timeout(std::time::Duration::from_secs(2), req_sem.acquire_owned())
                .await
            {
                Ok(Ok(permit)) => permit,
                _ => {
                    tracing::warn!(path = %request.uri().path(), "Load shedder rejected request: too many inflight requests");
                    return (
                        StatusCode::TOO_MANY_REQUESTS,
                        Json(json!({"error":"Server busy; retry shortly"})),
                    )
                        .into_response();
                }
            }
        }
    };
    let _auth_permit = if request.uri().path().starts_with("/v1/auth/")
        || request.uri().path().starts_with("/api/auth/")
    {
        let auth_sem = AUTH
            .get_or_init(|| Arc::new(Semaphore::new(max_auth())))
            .clone();
        match auth_sem.clone().try_acquire_owned() {
            Ok(permit) => Some(permit),
            Err(_) => {
                match tokio::time::timeout(
                    std::time::Duration::from_secs(3),
                    auth_sem.acquire_owned(),
                )
                .await
                {
                    Ok(Ok(permit)) => Some(permit),
                    _ => {
                        tracing::warn!(path = %request.uri().path(), "Load shedder rejected auth request: auth concurrency exhausted");
                        return (
                            StatusCode::TOO_MANY_REQUESTS,
                            Json(json!({"error":"Authentication busy; retry shortly"})),
                        )
                            .into_response();
                    }
                }
            }
        }
    } else {
        None
    };
    match tokio::time::timeout(std::time::Duration::from_secs(90), next.run(request)).await {
        Ok(response) => response,
        Err(_) => {
            tracing::error!("Request exceeded the 90s admission timeout");
            (
                StatusCode::GATEWAY_TIMEOUT,
                Json(json!({"error":"Request timed out"})),
            )
                .into_response()
        }
    }
}

/// Enforces a per-user fixed-window quota, preferring the shared distributed limiter.
pub(crate) async fn enforce_user_rate_limit(
    store: &dyn Repository,
    limiter: Option<&Arc<dyn RateLimiterPort>>,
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

/// Resolves a bearer token to its user id. Handlers use this for quota keys only;
/// use-case authorization still happens inside the use-case layer.
pub(crate) async fn authenticate_token(
    store: &dyn Repository,
    token: Option<&str>,
) -> Result<String, AppError> {
    let unauthorized = || AppError(ErrorKind::Unauthorized, "Authentication required".into());
    let token = token.ok_or_else(unauthorized)?;
    let session = store
        .get("session", &hash(token))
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

#[cfg(test)]
mod tests {
    use super::enforce_user_rate_limit;
    use crate::infrastructure::store::Store;
    use crate::presentation::http::HttpError;
    use uuid::Uuid;

    #[tokio::test]
    async fn test_per_user_rate_limit_enforces_quota_and_retry_after() {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        let uid = format!("test_user_{}", Uuid::new_v4());

        // Allow first 2 requests within a 60s window
        assert!(
            enforce_user_rate_limit(&store, None, &uid, "matches_test", 60, 2)
                .await
                .is_ok()
        );
        assert!(
            enforce_user_rate_limit(&store, None, &uid, "matches_test", 60, 2)
                .await
                .is_ok()
        );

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
