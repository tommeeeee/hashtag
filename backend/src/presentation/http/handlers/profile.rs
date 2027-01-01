//! Profile HTTP handlers.

use super::super::{
    middleware::{authenticate_token, enforce_user_rate_limit},
    token, ApiResult, AppState,
};
use crate::application::usecases::profile::{
    profile_get as get_profile, profile_put as put_profile,
};
use crate::application::usecases::profile_facts::{
    create as create_fact, income_range_preview, list as list_facts, revoke as revoke_fact,
    CreateProfileFactInput,
};
use crate::domain::entities::Profile;
use crate::domain::profile_facts::IncomeRange;
use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};

pub(crate) async fn profile_get(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(get_profile(&service, token(&headers)).await?))
}

use crate::application::usecases::profile::BirthChartImageInput;

pub(crate) async fn birth_chart_interpret(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<BirthChartImageInput>,
) -> ApiResult {
    let tok = token(&headers);
    let uid = authenticate_token(service.repository.as_ref(), tok).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "birth_chart_interpret",
        60,
        20,
    )
    .await?;

    Ok(Json(
        crate::application::usecases::profile::interpret_birth_chart(&service, tok, input).await?,
    ))
}

pub(crate) async fn profile_put(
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
        enforce_user_rate_limit(
            service.repository.as_ref(),
            service.rate_limiter.as_ref(),
            &uid,
            "profile_put",
            60,
            max_profile_puts,
        )
        .await?;
    }
    Ok(Json(put_profile(&service, tok, input).await?))
}

pub(crate) async fn profile_facts_get(
    State(service): State<AppState>,
    headers: HeaderMap,
) -> ApiResult {
    Ok(Json(list_facts(&service, token(&headers)).await?))
}

pub(crate) async fn profile_fact_create(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateProfileFactInput>,
) -> ApiResult {
    let tok = token(&headers);
    let uid = authenticate_token(service.repository.as_ref(), tok).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "profile_fact_create",
        60,
        30,
    )
    .await?;
    Ok(Json(create_fact(&service, tok, input).await?))
}

pub(crate) async fn profile_fact_revoke(
    State(service): State<AppState>,
    headers: HeaderMap,
    Path(fact_id): Path<String>,
) -> ApiResult {
    Ok(Json(
        revoke_fact(&service, token(&headers), &fact_id).await?,
    ))
}

pub(crate) async fn profile_income_range_preview(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(range): Json<IncomeRange>,
) -> ApiResult {
    let tok = token(&headers);
    let uid = authenticate_token(service.repository.as_ref(), tok).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "profile_income_range_preview",
        3600,
        10,
    )
    .await?;
    Ok(Json(income_range_preview(&service, tok, range).await?))
}
