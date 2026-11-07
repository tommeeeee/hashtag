//! Matching HTTP handlers (v1 prompt search).

use super::super::{
    middleware::{authenticate_token, enforce_user_rate_limit},
    token, ApiResult, AppState,
};
use crate::application::usecases::matching::{matches as matches_usecase, Prompt};
use axum::{extract::State, http::HeaderMap, Json};

pub(crate) async fn matches(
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
        enforce_user_rate_limit(
            service.repository.as_ref(),
            service.rate_limiter.as_ref(),
            &uid,
            "matches",
            60,
            max_matches,
        )
        .await?;
    }
    Ok(Json(matches_usecase(&service, tok, input).await?))
}
