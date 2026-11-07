use super::super::{middleware::enforce_user_rate_limit, token, ApiResult, AppState};
use crate::application::{services::support::user, usecases::match_history};
use axum::{
    extract::{Query, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct HistoryQuery {
    lang: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
pub(crate) struct InsightsQuery {
    lang: Option<String>,
    period: Option<String>,
}

pub(crate) async fn history(
    State(service): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<HistoryQuery>,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "match_history",
        60,
        60,
    )
    .await?;
    let persona = service.persona.as_deref().ok_or_else(|| {
        crate::domain::error::AppError(
            crate::domain::error::ErrorKind::Unavailable,
            "Matching provider is not configured".into(),
        )
    })?;
    Ok(Json(
        match_history::history(persona, token(&headers), query.lang.as_deref(), query.limit)
            .await?,
    ))
}

pub(crate) async fn insights(
    State(service): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<InsightsQuery>,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "match_insights",
        60,
        30,
    )
    .await?;
    if query.period.as_deref().unwrap_or("week") != "week" {
        return Err(crate::domain::error::AppError(
            crate::domain::error::ErrorKind::Invalid,
            "Only period=week is supported".into(),
        )
        .into());
    }
    let persona = service.persona.as_deref().ok_or_else(|| {
        crate::domain::error::AppError(
            crate::domain::error::ErrorKind::Unavailable,
            "Matching provider is not configured".into(),
        )
    })?;
    Ok(Json(
        match_history::insights(persona, token(&headers), query.lang.as_deref()).await?,
    ))
}
