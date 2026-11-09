//! HTTP error mapping: the only place application errors become status codes.

use crate::domain::error::{AppError, ErrorKind};
use axum::{
    http::{HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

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
                // Server-side failures are actionable at error level; expected client
                // rejections stay at debug so they do not drown out real incidents.
                if status.is_server_error() {
                    tracing::error!(status = status.as_u16(), error = %app_err.1, "Request failed");
                } else {
                    tracing::debug!(status = status.as_u16(), error = %app_err.1, "Request rejected");
                }
                (status, Json(json!({"error": app_err.1}))).into_response()
            }
            HttpError::RateLimited {
                message,
                retry_after_seconds,
            } => {
                tracing::debug!(retry_after_seconds, "Rate limit enforced");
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
