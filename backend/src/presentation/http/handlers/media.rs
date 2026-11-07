use super::super::{
    middleware::{authenticate_token, enforce_user_rate_limit},
    token, ApiResult, AppState, HttpError,
};
use crate::{
    application::{services::support::user, usecases::media},
    domain::{
        error::{AppError, ErrorKind},
        media::UploadDeclaration,
    },
};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Declaration {
    content_type: String,
    bytes: u64,
}
#[derive(Deserialize)]
pub struct IntentInput {
    files: Vec<Declaration>,
}
#[derive(Deserialize)]
pub struct OrderInput {
    ids: Vec<String>,
}
fn invalid(message: &str) -> HttpError {
    AppError(ErrorKind::Invalid, message.into()).into()
}

pub async fn list(State(s): State<AppState>, h: HeaderMap) -> ApiResult {
    Ok(Json(media::list_media(&s, token(&h)).await?))
}
pub async fn intents(
    State(s): State<AppState>,
    h: HeaderMap,
    Json(input): Json<IntentInput>,
) -> ApiResult {
    let uid = authenticate_token(s.repository.as_ref(), token(&h)).await?;
    enforce_user_rate_limit(
        s.repository.as_ref(),
        s.rate_limiter.as_ref(),
        &uid,
        "photo_upload",
        60,
        15,
    )
    .await?;
    Ok(Json(
        media::create_upload_intents(
            &s,
            token(&h),
            input
                .files
                .into_iter()
                .map(|f| UploadDeclaration {
                    content_type: f.content_type,
                    bytes: f.bytes,
                })
                .collect(),
        )
        .await?,
    ))
}
pub async fn finalize(
    State(s): State<AppState>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    Ok(Json(media::finalize_upload(&s, token(&h), &id).await?))
}
pub async fn delete(State(s): State<AppState>, h: HeaderMap, Path(id): Path<String>) -> ApiResult {
    Ok(Json(media::delete_media(&s, token(&h), &id).await?))
}
pub async fn reorder(
    State(s): State<AppState>,
    h: HeaderMap,
    Json(input): Json<OrderInput>,
) -> ApiResult {
    Ok(Json(media::reorder_media(&s, token(&h), input.ids).await?))
}
pub async fn public(State(s): State<AppState>, h: HeaderMap, Path(id): Path<String>) -> ApiResult {
    let uid = user(s.repository.as_ref(), token(&h)).await?;
    if crate::application::services::support::blocked(s.repository.as_ref(), &uid, &id).await? {
        return Err(AppError(ErrorKind::NotFound, "Not found".into()).into());
    }
    Ok(Json(media::public_photos(&s, &id).await?))
}

// Only demo storage accepts API-hosted bytes. Auth, ownership, pending status and expiry
// are checked even in local mode; there is no arbitrary-key upload or original GET.
pub async fn sandbox_put(
    State(s): State<AppState>,
    h: HeaderMap,
    Path(key): Path<String>,
    body: Bytes,
) -> Result<StatusCode, HttpError> {
    let uid = user(s.repository.as_ref(), token(&h)).await?;
    let storage = s
        .storage
        .as_ref()
        .ok_or_else(|| invalid("Storage unavailable"))?;
    if storage.backend() != "sandbox" {
        return Err(invalid("Sandbox disabled"));
    }
    let parts: Vec<_> = key.split('/').collect();
    if parts.len() != 4 || parts[0] != "uploads" || parts[1] != uid || parts[3] != "original" {
        return Err(invalid("Invalid upload target"));
    }
    let asset = s
        .media
        .as_ref()
        .unwrap()
        .get_asset(parts[2])
        .await
        .map_err(AppError::from)?
        .ok_or_else(|| invalid("Upload not found"))?;
    if asset.storage_key != key
        || asset.profile_id != uid
        || asset.status != crate::domain::media::MediaStatus::Pending
        || (chrono::Utc::now() - asset.created_at).num_seconds() >= s.media_limits.upload_ttl_secs
    {
        return Err(invalid("Upload expired or inactive"));
    }
    if body.is_empty() || body.len() as u64 > s.media_limits.max_bytes {
        return Err(invalid("Invalid photo size"));
    }
    storage
        .accept_dev_upload(&key, body.to_vec())
        .await
        .map_err(AppError::from)?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn sandbox_get(
    State(s): State<AppState>,
    Path(key): Path<String>,
) -> Result<Response, HttpError> {
    if !key.starts_with("public/profiles/") {
        return Err(AppError(ErrorKind::NotFound, "Not found".into()).into());
    }
    let storage = s
        .storage
        .as_ref()
        .ok_or_else(|| invalid("Storage unavailable"))?;
    if storage.backend() != "sandbox" {
        return Err(invalid("Sandbox disabled"));
    }
    let bytes = storage
        .get_dev_object(&key)
        .await
        .map_err(AppError::from)?
        .ok_or_else(|| AppError(ErrorKind::NotFound, "Not found".into()))?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        bytes,
    )
        .into_response())
}
