//! Profile HTTP handlers.

use super::super::{
    middleware::{authenticate_token, enforce_user_rate_limit},
    token, ApiResult, AppState,
};
use crate::application::usecases::profile::{
    birth_charts_clear as clear_birth_charts, birth_charts_generate as generate_birth_charts,
    birth_charts_get as get_birth_charts, profile_get as get_profile, profile_put as put_profile,
};
use crate::domain::entities::Profile;
use axum::{
    extract::{Query, State},
    http::HeaderMap,
    Json,
};

pub(crate) async fn profile_get(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(get_profile(&service, token(&headers)).await?))
}

pub(crate) async fn profile_details_get(
    State(service): State<AppState>,
    headers: HeaderMap,
) -> ApiResult {
    Ok(Json(
        crate::application::usecases::profile_details::get(&service, token(&headers)).await?,
    ))
}

pub(crate) async fn profile_details_put(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<crate::domain::profile_details::ProfileDetailsInput>,
) -> ApiResult {
    Ok(Json(
        crate::application::usecases::profile_details::put(&service, token(&headers), input)
            .await?,
    ))
}

pub(crate) async fn birth_place_search(
    State(service): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<crate::application::usecases::profile_details::BirthPlaceSearch>,
) -> ApiResult {
    Ok(Json(
        crate::application::usecases::profile_details::search_birth_places(
            &service,
            token(&headers),
            &query.q,
        )
        .await?,
    ))
}

use crate::application::usecases::profile::BirthChartImageInput;

pub(crate) async fn birth_charts_get(
    State(service): State<AppState>,
    headers: HeaderMap,
) -> ApiResult {
    Ok(Json(get_birth_charts(&service, token(&headers)).await?))
}

pub(crate) async fn birth_charts_generate(
    State(service): State<AppState>,
    headers: HeaderMap,
) -> ApiResult {
    let tok = token(&headers);
    let uid = authenticate_token(service.repository.as_ref(), tok).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "birth_charts_generate",
        60,
        10,
    )
    .await?;
    Ok(Json(generate_birth_charts(&service, tok).await?))
}

pub(crate) async fn birth_charts_clear(
    State(service): State<AppState>,
    headers: HeaderMap,
) -> ApiResult {
    Ok(Json(clear_birth_charts(&service, token(&headers)).await?))
}

pub(crate) async fn birth_charts_interpret(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<crate::application::usecases::chart_interpretation::InterpretChartsRequest>,
) -> ApiResult {
    let tok = token(&headers);
    let uid = authenticate_token(service.repository.as_ref(), tok).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "birth_charts_interpret",
        60,
        5,
    )
    .await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "birth_charts_interpret_daily",
        86_400,
        30,
    )
    .await?;
    Ok(Json(
        crate::application::usecases::chart_interpretation::interpret(&service, tok, input).await?,
    ))
}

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
