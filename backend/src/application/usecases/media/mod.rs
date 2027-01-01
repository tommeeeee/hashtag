//! Photo media use cases for the presigned direct-upload flow.
//!
//! Bytes travel client → bucket and never pass through this process, so every gate here
//! re-checks what the client claimed: finalize reads the object back (size + magic bytes)
//! and nothing becomes public until the transform step has re-encoded it, which is also
//! what strips the EXIF/GPS block a phone camera attaches. Keys are always built from our
//! own UUIDs — a client can never name an object.

use super::super::services::{
    support::{denied, id, invalid, missing, user},
    AppResult, Services,
};
use crate::application::ports::{
    MediaProcessor, MediaQueuePort, MediaStorePort, MediaTransform, StoragePort,
};
use crate::domain::{
    error::{AppError, DomainError, ErrorKind},
    media::{
        check_quota, next_position, rejected_reason_for, sniff_format, validate_declaration,
        validate_order, InputFormat, MediaAsset, MediaStatus, MediaVariant, UploadDeclaration,
        MAX_PROCESSING_ATTEMPTS,
    },
};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};

/// Private original. Only the bucket and the transform step ever read it.
pub fn original_key(profile_id: &str, asset_id: &str) -> String {
    format!("uploads/{profile_id}/{asset_id}/original")
}

/// Public rendered variant: immutable, keyed only by our UUIDs, safe to cache forever.
pub fn variant_key(profile_id: &str, asset_id: &str, size: &str) -> String {
    format!("public/profiles/{profile_id}/{asset_id}/{size}.jpeg")
}

pub const RENDERED_SIZES: [&str; 3] = ["thumb", "card", "hero"];

fn unwired() -> AppError {
    AppError(
        ErrorKind::Unavailable,
        "photo storage is not configured on this server".into(),
    )
}

/// Every port the photo flow needs. Missing wiring is a deployment condition, not a
/// per-request failure, so all endpoints report it the same way.
struct MediaPorts<'a> {
    storage: &'a dyn StoragePort,
    media: &'a dyn MediaStorePort,
    queue: &'a dyn MediaQueuePort,
    transform: &'a dyn MediaTransform,
}

fn ports(service: &Services) -> Result<MediaPorts<'_>, AppError> {
    Ok(MediaPorts {
        storage: service.storage.as_deref().ok_or_else(unwired)?,
        media: service.media.as_deref().ok_or_else(unwired)?,
        queue: service.media_queue.as_deref().ok_or_else(unwired)?,
        transform: service.media_transform.as_deref().ok_or_else(unwired)?,
    })
}

async fn owned_asset(
    media: &dyn MediaStorePort,
    profile_id: &str,
    asset_id: &str,
) -> Result<MediaAsset, AppError> {
    let asset = media.get_asset(asset_id).await?.ok_or_else(missing)?;
    if asset.profile_id != profile_id {
        return Err(denied());
    }
    Ok(asset)
}

/// Reject an upload: remove its bytes so a slot cannot hold junk, then tell the client why.
async fn reject(ports: &MediaPorts<'_>, asset: &MediaAsset, reason: &str) -> AppError {
    if let Err(error) = ports.media.mark_failed(&asset.id, reason).await {
        tracing::warn!(%error, asset_id = %asset.id, "could not record rejected photo");
    }
    if let Err(error) = ports.storage.delete_object(&asset.storage_key).await {
        tracing::warn!(%error, key = %asset.storage_key, "rejected upload cleanup failed");
    }
    invalid(reason)
}

/// Issue one presigned PUT per declared photo and reserve the slot immediately.
#[tracing::instrument(
    skip(service, token, declarations),
    fields(user_id = tracing::field::Empty, declared = declarations.len())
)]
pub async fn create_upload_intents(
    service: &Services,
    token: Option<&str>,
    declarations: Vec<UploadDeclaration>,
) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let limits = service.media_limits;

    let mut formats = Vec::with_capacity(declarations.len());
    for declaration in &declarations {
        formats.push(validate_declaration(declaration, &limits).map_err(|e| invalid(&e))?);
    }
    let active = ports.media.list_active_assets(&uid).await?;
    let used = active
        .iter()
        .filter(|asset| asset.status.counts_toward_quota())
        .count();
    check_quota(used, formats.len(), &limits).map_err(|e| invalid(&e))?;

    let mut positions: Vec<i32> = active.iter().map(|asset| asset.position).collect();
    let mut reserved: Vec<MediaAsset> = Vec::with_capacity(formats.len());
    let mut uploads = Vec::with_capacity(formats.len());
    for (declaration, format) in declarations.iter().zip(formats.iter()) {
        let asset_id = id();
        let position = next_position(&positions);
        positions.push(position);
        let key = original_key(&uid, &asset_id);
        let presigned = match ports
            .storage
            .presign_put(
                &key,
                format.content_type(),
                limits.max_bytes,
                limits.upload_ttl_secs,
            )
            .await
        {
            Ok(presigned) => presigned,
            Err(error) => {
                // A half-issued batch must not keep slots reserved with no link to finish them.
                for asset in reserved {
                    let _ = ports.media.soft_delete(&asset.id, &uid).await;
                }
                return Err(AppError(ErrorKind::Unavailable, error.to_string()));
            }
        };
        let asset = MediaAsset::new_pending(
            asset_id.clone(),
            &uid,
            key,
            format.content_type(),
            declaration.bytes as i64,
            position,
        );
        if let Err(error) = ports.media.insert_asset(&asset).await {
            for previous in reserved {
                let _ = ports.media.soft_delete(&previous.id, &uid).await;
            }
            return Err(AppError(
                ErrorKind::Conflict,
                format!("Photo slots changed; refresh and retry: {error}"),
            ));
        }
        reserved.push(asset);
        uploads.push(json!({
            "asset_id": asset_id,
            "url": presigned.url,
            "method": presigned.method,
            "headers": presigned
                .headers
                .into_iter()
                .map(|(name, value)| (name, Value::String(value)))
                .collect::<serde_json::Map<_, _>>(),
            "expires_at": presigned.expires_at.to_rfc3339(),
            "position": position,
        }));
    }
    Ok(json!({
        "uploads": uploads,
        "used_slots": used + uploads.len(),
        "max_photos": limits.max_photos,
        "max_bytes": limits.max_bytes,
    }))
}

/// Called by the client once the PUT lands: verifies the object, then queues the transform.
#[tracing::instrument(
    skip(service, token),
    fields(user_id = tracing::field::Empty, asset_id)
)]
pub async fn finalize_upload(service: &Services, token: Option<&str>, asset_id: &str) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let asset = owned_asset(ports.media, &uid, asset_id).await?;

    // Idempotent by design: a client that retries finalize gets the same answer.
    if asset.status != MediaStatus::Pending {
        if matches!(asset.status, MediaStatus::Failed | MediaStatus::Deleted) {
            return Err(invalid(
                "this photo upload is no longer active; start a new one",
            ));
        }
        return Ok(asset.to_json());
    }

    if (Utc::now() - asset.created_at).num_seconds() >= service.media_limits.upload_ttl_secs {
        return Err(reject(
            &ports,
            &asset,
            "upload link expired; choose the photo again",
        )
        .await);
    }
    let info = ports
        .storage
        .head_object(&asset.storage_key)
        .await?
        .ok_or_else(|| invalid("the photo has not reached storage yet; retry shortly"))?;
    if info.bytes == 0 {
        return Err(reject(&ports, &asset, "uploaded photo is empty").await);
    }
    if info.bytes > service.media_limits.max_bytes {
        let reason = format!(
            "uploaded photo is {} bytes, limit is {} bytes",
            info.bytes, service.media_limits.max_bytes
        );
        return Err(reject(&ports, &asset, &reason).await);
    }

    // The declared content type was only a hint; the bytes decide what we accept.
    let prefix = ports.storage.get_prefix(&asset.storage_key, 32).await?;
    let Some(format): Option<InputFormat> = sniff_format(&prefix) else {
        let reason =
            rejected_reason_for(&prefix).unwrap_or("uploaded data is not a supported image format");
        return Err(reject(&ports, &asset, reason).await);
    };

    let mut asset = asset;
    ports
        .media
        .mark_processing(&asset.id, format, info.bytes as i64)
        .await?;
    ports.queue.enqueue_processing(&asset.id).await?;
    asset.status = MediaStatus::Processing;
    asset.format = Some(format);
    asset.actual_bytes = Some(info.bytes as i64);
    tracing::info!(
        bytes = info.bytes,
        ?format,
        "Upload finalized; transform queued"
    );
    Ok(asset.to_json())
}

/// The transform job, shared by the inline worker and the Kafka consumer.
///
/// Retries are bounded so an undecodable file cannot occupy a worker forever; once attempts
/// run out the slot is released and the bytes are gone.
#[tracing::instrument(
    skip(service),
    fields(asset_id, profile_id = tracing::field::Empty, attempts = tracing::field::Empty)
)]
pub async fn process_asset(service: &Services, asset_id: &str) -> Result<(), AppError> {
    let ports = ports(service)?;
    let Some(asset) = ports.media.get_asset(asset_id).await? else {
        return Ok(());
    };
    tracing::Span::current().record("profile_id", tracing::field::display(&asset.profile_id));
    if asset.status != MediaStatus::Processing {
        return Ok(());
    }
    let Some(declared) = asset.format else {
        let _ = ports
            .media
            .mark_failed(asset_id, "photo format was never verified")
            .await;
        return Ok(());
    };
    let attempts = ports.media.record_attempt(asset_id).await?;
    tracing::Span::current().record("attempts", attempts);
    if attempts > MAX_PROCESSING_ATTEMPTS {
        let _ = reject(&ports, &asset, "photo processing failed repeatedly").await;
        return Ok(());
    }

    let body = ports
        .storage
        .get_object(&asset.storage_key, service.media_limits.max_bytes)
        .await?;
    if body.len() as u64 > service.media_limits.max_bytes || sniff_format(&body) != Some(declared) {
        let _ = reject(
            &ports,
            &asset,
            "uploaded image changed or exceeded size limit",
        )
        .await;
        return Ok(());
    }
    let rendered = match ports.transform.render(&body, declared).await {
        Ok(rendered) => rendered,
        Err(error) => {
            let _ = reject(&ports, &asset, &error.to_string()).await;
            return Ok(());
        }
    };

    let mut variants = Vec::with_capacity(rendered.variants.len());
    for variant in &rendered.variants {
        let key = variant_key(&asset.profile_id, &asset.id, &variant.size);
        ports
            .storage
            .put_object(&key, variant.bytes.clone(), "image/jpeg")
            .await?;
        variants.push(MediaVariant {
            size: variant.size.clone(),
            width: variant.width,
            height: variant.height,
            bytes: variant.bytes.len() as u64,
            url: ports.storage.public_url(&key),
        });
    }
    ports
        .media
        .mark_ready(&asset.id, rendered.width, rendered.height, &variants)
        .await?;
    tracing::info!(
        variants = variants.len(),
        width = rendered.width,
        height = rendered.height,
        "Photo processed and published"
    );

    // Local matching is opt-in. The owner requests a suggestion from a ready photo.
    if service
        .persona
        .as_ref()
        .is_some_and(|p| p.ai.mode() != "local")
    {
        let gender_hint = service
            .repository
            .get("profile", &asset.profile_id)
            .await
            .ok()
            .flatten()
            .and_then(|p| p["gender"].as_str().map(str::to_owned));
        let photo_id = asset.id.clone();
        if let Ok(Some(analysis)) = tokio::task::spawn_blocking(move || {
            crate::domain::visual_profile::analyze_photo(&photo_id, &body, gender_hint.as_deref())
        })
        .await
        {
            persist_photo_analysis(service, &asset.profile_id, analysis, true).await;
        }
        let _ = refresh_profile_visual_summary(service, &asset.profile_id, true).await;
    }

    if ports
        .media
        .get_asset(&asset.id)
        .await?
        .is_some_and(|a| a.status == MediaStatus::Deleted)
    {
        cleanup_objects(&ports, &asset).await;
    }
    // The original carries GPS and device metadata; once variants exist it must not survive.
    if let Err(error) = ports.storage.delete_object(&asset.storage_key).await {
        tracing::warn!(%error, key = %asset.storage_key, "original photo cleanup failed after publish");
    }
    Ok(())
}

/// Per-photo FairFace results live on the profile record so the aggregate can be recomputed
/// without re-downloading originals that were deleted after publish.
async fn persist_photo_analysis(
    service: &Services,
    profile_id: &str,
    analysis: crate::domain::visual_profile::PhotoVisualAnalysis,
    keep: bool,
) {
    let Ok(Some(mut value)) = service.repository.get("profile", profile_id).await else {
        return;
    };
    let Some(profile) = value.as_object_mut() else {
        return;
    };
    let entry = profile
        .entry("visual_photo_analyses")
        .or_insert_with(|| json!({}));
    let Some(map) = entry.as_object_mut() else {
        return;
    };
    if keep {
        map.insert(analysis.photo_id.clone(), json!(analysis));
    } else {
        map.remove(&analysis.photo_id);
    }
    if let Err(error) = service
        .repository
        .put("profile", profile_id, profile_id, "", value)
        .await
    {
        tracing::warn!(%error, profile_id, "visual analysis cache write failed");
    }
}

/// Recalculates and aggregates the visual archetype for a profile across all ready photos (up to 5),
/// averaging predictions to prevent a single photo from skewing the user's archetype.
/// When `persist` is true the profile record is updated; read paths must pass false so a
/// GET never writes.
pub async fn refresh_profile_visual_summary(
    service: &Services,
    profile_id: &str,
    persist: bool,
) -> Result<crate::domain::visual_profile::VisualProfileSummary, AppError> {
    let ports = ports(service)?;
    let assets = ports.media.list_active_assets(profile_id).await?;
    let ready_assets: Vec<&MediaAsset> = assets
        .iter()
        .filter(|asset| asset.status == MediaStatus::Ready)
        .take(5)
        .collect();

    let profile_value = service
        .repository
        .get("profile", profile_id)
        .await
        .ok()
        .flatten();
    let gender_hint = profile_value
        .as_ref()
        .and_then(|p| p.get("gender"))
        .and_then(|g| g.as_str())
        .map(str::to_owned);
    let stored: std::collections::HashMap<
        String,
        crate::domain::visual_profile::PhotoVisualAnalysis,
    > = profile_value
        .as_ref()
        .and_then(|p| p.get("visual_photo_analyses"))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    let analyses: Vec<_> = ready_assets
        .iter()
        .filter_map(|a| stored.get(&a.id).cloned())
        .collect();

    let visual_summary =
        crate::domain::visual_profile::aggregate_photo_analyses(&analyses, gender_hint.as_deref());

    if persist {
        if let Ok(Some(mut prof_val)) = service.repository.get("profile", profile_id).await {
            if let Some(prof_obj) = prof_val.as_object_mut() {
                prof_obj.insert(
                    "visual_archetypes".into(),
                    serde_json::json!(visual_summary.archetypes),
                );
                prof_obj.insert(
                    "visual_summary".into(),
                    serde_json::json!(visual_summary.summary_th),
                );
                prof_obj.insert(
                    "visual_confidence".into(),
                    serde_json::json!(visual_summary.average_confidence),
                );
                if !visual_summary.skin_tone.is_empty() {
                    prof_obj.insert(
                        "visual_skin_tone".into(),
                        serde_json::json!(visual_summary.skin_tone),
                    );
                    prof_obj.insert(
                        "visual_skin_confidence".into(),
                        serde_json::json!(visual_summary.skin_confidence),
                    );
                }
                let _ = service
                    .repository
                    .put("profile", profile_id, profile_id, "", prof_val)
                    .await;
            }
        }
    }

    Ok(visual_summary)
}

#[tracing::instrument(skip(service, token), fields(user_id = tracing::field::Empty))]
pub async fn list_media(service: &Services, token: Option<&str>) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let assets = ports.media.list_active_assets(&uid).await?;
    let mut assets_json: Vec<Value> = assets.iter().map(MediaAsset::to_json).collect();
    if assets_json.is_empty() {
        if let Ok(user_uuid) = uuid::Uuid::parse_str(&uid) {
            if let Some(mock) = crate::mock_users::find_mock_user_by_id(&user_uuid) {
                if !mock.photos.is_empty() {
                    for (idx, p) in mock.photos.iter().enumerate() {
                        assets_json.push(json!({
                            "id": p.id,
                            "status": "ready",
                            "position": idx,
                            "content_type": "image/jpeg",
                            "bytes": 50000,
                            "width": 800,
                            "height": 1000,
                            "urls": {
                                "thumb": p.url,
                                "card": p.url,
                                "hero": p.url,
                            }
                        }));
                    }
                } else if !mock.avatar_url.is_empty() {
                    assets_json.push(json!({
                        "id": format!("mock-asset-{}", mock.id),
                        "status": "ready",
                        "position": 0,
                        "content_type": "image/jpeg",
                        "bytes": 50000,
                        "width": 800,
                        "height": 1000,
                        "urls": {
                            "thumb": mock.avatar_url,
                            "card": mock.avatar_url,
                            "hero": mock.avatar_url,
                        }
                    }));
                }
            }
        }
    }
    let used = if assets.is_empty() {
        assets_json.len()
    } else {
        assets
            .iter()
            .filter(|asset| asset.status.counts_toward_quota())
            .count()
    };

    let visual_summary = refresh_profile_visual_summary(service, &uid, false)
        .await
        .unwrap_or_else(|_| crate::domain::visual_profile::aggregate_photo_analyses(&[], None));

    Ok(json!({
        "assets": assets_json,
        "used_slots": used,
        "max_photos": service.media_limits.max_photos,
        "visual_profile": visual_summary,
    }))
}

/// Replace the whole ladder at once; a partial order could silently drop a slot.
#[tracing::instrument(
    skip(service, token, ids),
    fields(user_id = tracing::field::Empty, count = ids.len())
)]
pub async fn reorder_media(service: &Services, token: Option<&str>, ids: Vec<String>) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let active = ports.media.list_active_assets(&uid).await?;
    let active_ids: Vec<String> = active.iter().map(|asset| asset.id.clone()).collect();
    validate_order(&active_ids, &ids).map_err(|e| invalid(&e))?;
    ports.media.set_positions(&ids).await?;
    // The archetype average depends on photo order, so recompute after a reorder.
    let _ = refresh_profile_visual_summary(service, &uid, true).await;
    let assets = ports.media.list_active_assets(&uid).await?;
    Ok(json!({
        "assets": assets.iter().map(MediaAsset::to_json).collect::<Vec<_>>(),
    }))
}

#[tracing::instrument(
    skip(service, token),
    fields(user_id = tracing::field::Empty, asset_id)
)]
pub async fn delete_media(service: &Services, token: Option<&str>, asset_id: &str) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let asset = owned_asset(ports.media, &uid, asset_id).await?;
    if !ports.media.soft_delete(&asset.id, &uid).await? {
        return Err(missing());
    }
    cleanup_objects(&ports, &asset).await;
    // The stored archetype average must not keep the deleted photo's contribution.
    persist_photo_analysis(
        service,
        &asset.profile_id,
        crate::domain::visual_profile::PhotoVisualAnalysis {
            photo_id: asset.id.clone(),
            primary_race: String::new(),
            race_confidence: 0.0,
            archetypes: Vec::new(),
            vibes: Vec::new(),
            aesthetic_style: String::new(),
            skin_tone: String::new(),
            skin_confidence: 0.0,
        },
        false,
    )
    .await;
    let _ = refresh_profile_visual_summary(service, &asset.profile_id, true).await;
    Ok(json!({ "deleted": asset.id }))
}

/// Remove every object this asset owned. CDN edges may still serve a published variant for
/// a moment, which is why those URLs are immutable UUIDs rather than stable handles.
async fn cleanup_objects(ports: &MediaPorts<'_>, asset: &MediaAsset) {
    for key in RENDERED_SIZES
        .iter()
        .map(|size| variant_key(&asset.profile_id, &asset.id, size))
        .chain(std::iter::once(asset.storage_key.clone()))
    {
        if let Err(error) = ports.storage.delete_object(&key).await {
            tracing::warn!(%error, %key, "photo object cleanup failed");
        }
    }
}

/// Public JSON representation of a ready photo asset for profile galleries and match cards.
pub fn public_photo_json(asset: &MediaAsset) -> Value {
    json!({
        "id": asset.id,
        "position": asset.position,
        "width": asset.width,
        "height": asset.height,
        "urls": {
            "thumb": asset.public_variant("thumb").map(|variant| variant.url.clone()),
            "card": asset.public_variant("card").map(|variant| variant.url.clone()),
            "hero": asset.public_variant("hero").map(|variant| variant.url.clone()),
        }
    })
}

/// Photos a viewer may see: rendered variants only, never the original or a bucket key.
#[tracing::instrument(skip(service), fields(profile_id))]
pub async fn public_photos(service: &Services, profile_id: &str) -> AppResult {
    let ports = ports(service)?;
    let assets = ports.media.list_active_assets(profile_id).await?;
    let mut photos: Vec<Value> = assets
        .iter()
        .filter(|asset| asset.status.is_public())
        .map(public_photo_json)
        .collect();
    if photos.is_empty() {
        if let Ok(uid) = uuid::Uuid::parse_str(profile_id) {
            if let Some(mock) = crate::mock_users::find_mock_user_by_id(&uid) {
                if !mock.photos.is_empty() {
                    for (idx, p) in mock.photos.iter().enumerate() {
                        photos.push(json!({
                            "id": p.id,
                            "position": idx,
                            "width": 800,
                            "height": 1000,
                            "urls": {
                                "thumb": p.url,
                                "card": p.url,
                                "hero": p.url,
                            }
                        }));
                    }
                } else if !mock.avatar_url.is_empty() {
                    photos.push(json!({
                        "id": format!("{}-photo-0", profile_id),
                        "position": 0,
                        "width": 800,
                        "height": 1000,
                        "urls": {
                            "thumb": mock.avatar_url,
                            "card": mock.avatar_url,
                            "hero": mock.avatar_url,
                        }
                    }));
                }
            }
        }
    }
    Ok(json!({ "profile_id": profile_id, "photos": photos }))
}

/// Expire intents whose presigned link lapsed. A reserved slot must not stay reserved forever
/// just because the app was closed mid-upload.
#[tracing::instrument(skip(service), fields(expired = tracing::field::Empty))]
pub async fn expire_stale_uploads(service: &Services) -> Result<usize, AppError> {
    let ports = ports(service)?;
    let older_than: DateTime<Utc> =
        Utc::now() - Duration::seconds(service.media_limits.upload_ttl_secs.max(60));
    let mut expired = 0usize;
    for asset in ports.media.list_stale_pending(older_than).await? {
        if let Err(error) = ports.storage.delete_object(&asset.storage_key).await {
            tracing::debug!(%error, key = %asset.storage_key, "expired upload object already absent");
        }
        ports
            .media
            .mark_failed(&asset.id, "upload link expired before the photo arrived")
            .await?;
        expired += 1;
    }
    if expired > 0 {
        tracing::Span::current().record("expired", expired);
        tracing::info!(expired, "Expired stale photo uploads");
    }
    Ok(expired)
}

/// Port bridge so infrastructure workers run the job without naming buckets or codecs.
#[async_trait::async_trait]
impl MediaProcessor for Services {
    async fn process(&self, asset_id: &str) -> Result<(), DomainError> {
        process_asset(self, asset_id)
            .await
            .map_err(DomainError::from)
    }
}

#[cfg(test)]
mod tests;

/// Inference stays on the server and returns a suggestion only to the owner.
/// The search index changes only when the owner saves their chosen label.
pub async fn suggest_look(service: &Services, uid: &str) -> AppResult {
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let permit = SLOTS
        .try_acquire()
        .map_err(|_| AppError(ErrorKind::Unavailable, "ลองอีกครั้งในอีกสักครู่".into()))?;
    let ports = ports(service)?;
    let persona = service
        .repository
        .get("persona", uid)
        .await?
        .ok_or_else(missing)?;
    let gender = persona["persona"]["self_profile"]["gender"]
        .as_str()
        .map(str::to_owned);
    let asset = ports
        .media
        .list_active_assets(uid)
        .await?
        .into_iter()
        .find(|a| a.status == MediaStatus::Ready)
        .ok_or_else(|| invalid("เพิ่มรูปโปรไฟล์ที่เห็นหน้าชัดเจนก่อน"))?;
    let bytes = ports
        .storage
        .get_object(
            &variant_key(uid, &asset.id, "card"),
            service.media_limits.max_bytes,
        )
        .await?;
    let look = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        crate::domain::visual_profile::analyze_photo(&asset.id, &bytes, gender.as_deref())
            .and_then(|a| a.archetypes.into_iter().next())
    })
    .await
    .map_err(|_| unwired())?;
    Ok(json!({"suggestion":look}))
}
