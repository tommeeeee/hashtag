//! Profile HTTP handlers.

use super::super::{
    middleware::{authenticate_token, enforce_user_rate_limit},
    token, ApiResult, AppState,
};
use crate::application::usecases::profile::{
    profile_get as get_profile, profile_put as put_profile,
};
use crate::domain::{
    entities::Profile,
    error::{AppError, ErrorKind},
};
use axum::{extract::State, http::HeaderMap, Json};
use serde::Deserialize;
use serde_json::json;

pub(crate) async fn profile_get(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(get_profile(&service, token(&headers)).await?))
}

#[derive(Deserialize)]
pub struct BirthChartImageInput {
    pub image_base64: String,
    pub birth_date: Option<String>,
    pub file_name: Option<String>,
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
