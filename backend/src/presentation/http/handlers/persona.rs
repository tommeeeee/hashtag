//! Two-prompt persona HTTP handlers (v2 onboarding and reciprocal matching).

use super::super::{middleware::enforce_user_rate_limit, token, ApiResult, AppState, HttpError};
use crate::application::services::persona::PersonaServices;
use crate::application::services::support::user;
use crate::application::usecases::persona::{self, ConfirmRequest, ExtractRequest};
use crate::domain::error::{AppError, ErrorKind};
use axum::{extract::State, http::HeaderMap, Json};

fn persona_service(
    service: &crate::application::services::Services,
) -> Result<&PersonaServices, HttpError> {
    service.persona.as_deref().ok_or_else(|| {
        AppError(
            ErrorKind::Unavailable,
            "Matching provider is not configured".into(),
        )
        .into()
    })
}

pub(crate) async fn persona_get(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(
        persona::get(persona_service(&service)?, token(&headers)).await?,
    ))
}

pub(crate) async fn persona_extract(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ExtractRequest>,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "persona_extract",
        60,
        10,
    )
    .await?;
    Ok(Json(
        persona::extract(persona_service(&service)?, token(&headers), input).await?,
    ))
}

pub(crate) async fn persona_confirm(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ConfirmRequest>,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "persona_confirm",
        60,
        10,
    )
    .await?;
    Ok(Json(
        persona::confirm(persona_service(&service)?, token(&headers), input).await?,
    ))
}

pub(crate) async fn persona_matches(
    State(service): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "persona_search",
        60,
        20,
    )
    .await?;
    Ok(Json(
        persona::search(
            persona_service(&service)?,
            token(&headers),
            if body.is_empty() {
                persona::MatchRequest::default()
            } else {
                serde_json::from_slice(&body)
                    .map_err(|_| AppError(ErrorKind::Invalid, "Invalid match search JSON".into()))?
            },
        )
        .await?,
    ))
}
