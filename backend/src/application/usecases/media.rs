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
pub async fn create_upload_intents(
    service: &Services,
    token: Option<&str>,
    declarations: Vec<UploadDeclaration>,
) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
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
pub async fn finalize_upload(service: &Services, token: Option<&str>, asset_id: &str) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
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
    Ok(asset.to_json())
}

/// The transform job, shared by the inline worker and the Kafka consumer.
///
/// Retries are bounded so an undecodable file cannot occupy a worker forever; once attempts
/// run out the slot is released and the bytes are gone.
pub async fn process_asset(service: &Services, asset_id: &str) -> Result<(), AppError> {
    let ports = ports(service)?;
    let Some(asset) = ports.media.get_asset(asset_id).await? else {
        return Ok(());
    };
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

pub async fn list_media(service: &Services, token: Option<&str>) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
    let assets = ports.media.list_active_assets(&uid).await?;
    let used = assets
        .iter()
        .filter(|asset| asset.status.counts_toward_quota())
        .count();
    Ok(json!({
        "assets": assets.iter().map(MediaAsset::to_json).collect::<Vec<_>>(),
        "used_slots": used,
        "max_photos": service.media_limits.max_photos,
    }))
}

/// Replace the whole ladder at once; a partial order could silently drop a slot.
pub async fn reorder_media(service: &Services, token: Option<&str>, ids: Vec<String>) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
    let active = ports.media.list_active_assets(&uid).await?;
    let active_ids: Vec<String> = active.iter().map(|asset| asset.id.clone()).collect();
    validate_order(&active_ids, &ids).map_err(|e| invalid(&e))?;
    ports.media.set_positions(&ids).await?;
    let assets = ports.media.list_active_assets(&uid).await?;
    Ok(json!({
        "assets": assets.iter().map(MediaAsset::to_json).collect::<Vec<_>>(),
    }))
}

pub async fn delete_media(service: &Services, token: Option<&str>, asset_id: &str) -> AppResult {
    let ports = ports(service)?;
    let uid = user(service.repository.as_ref(), token).await?;
    let asset = owned_asset(ports.media, &uid, asset_id).await?;
    if !ports.media.soft_delete(&asset.id, &uid).await? {
        return Err(missing());
    }
    cleanup_objects(&ports, &asset).await;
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

/// Photos a viewer may see: rendered variants only, never the original or a bucket key.
pub async fn public_photos(service: &Services, profile_id: &str) -> AppResult {
    let ports = ports(service)?;
    let assets = ports.media.list_active_assets(profile_id).await?;
    let photos: Vec<Value> = assets
        .iter()
        .filter(|asset| asset.status.is_public())
        .map(|asset| {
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
        })
        .collect();
    Ok(json!({ "profile_id": profile_id, "photos": photos }))
}

/// Expire intents whose presigned link lapsed. A reserved slot must not stay reserved forever
/// just because the app was closed mid-upload.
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
mod tests {
    use super::*;
    use crate::application::ports::{MatchResult, Matcher, Passwords, Repository};
    use crate::application::services::support::hash;
    use crate::domain::{
        entities::Profile,
        media::{MediaLimits, RenderedImage, RenderedVariant},
    };
    use crate::infrastructure::{storage::SandboxStorage, store::Store};
    use sea_orm::{ConnectionTrait, Statement};
    use std::sync::Arc;

    const JPEG_HEAD: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00];

    /// The photo flow never indexes or hashes, so the harness refuses to pretend otherwise.
    struct UnusedMatcher;

    #[async_trait::async_trait]
    impl Matcher for UnusedMatcher {
        async fn index_profile(&self, _profile: &Profile) -> Result<(), AppError> {
            unreachable!("photo flow does not index profiles")
        }
        async fn search(
            &self,
            _prompt: &str,
            _user_id: &str,
        ) -> Result<Vec<MatchResult>, AppError> {
            unreachable!("photo flow does not search")
        }
    }

    struct UnusedPasswords;

    #[async_trait::async_trait]
    impl Passwords for UnusedPasswords {
        async fn hash(&self, _password: String) -> Result<String, AppError> {
            unreachable!("photo flow does not hash passwords")
        }
        async fn verify(&self, _password: String, _encoded: String) -> Result<bool, AppError> {
            unreachable!("photo flow does not verify passwords")
        }
    }

    /// Deterministic stand-in for the codec: these tests cover the flow, not libjpeg.
    struct StubTransform;

    #[async_trait::async_trait]
    impl MediaTransform for StubTransform {
        async fn render(
            &self,
            bytes: &[u8],
            declared: InputFormat,
        ) -> Result<RenderedImage, DomainError> {
            if !bytes.starts_with(JPEG_HEAD) {
                return Err(DomainError::Invalid("decode failed: no JPEG header".into()));
            }
            Ok(RenderedImage {
                width: 1600,
                height: 1200,
                format: declared,
                variants: RENDERED_SIZES
                    .iter()
                    .map(|size| RenderedVariant {
                        size: (*size).to_owned(),
                        width: 100,
                        height: 75,
                        bytes: vec![0xFF, 0xD8, 0xFF, size.len() as u8],
                    })
                    .collect(),
            })
        }
    }

    #[derive(Default)]
    struct RecordingQueue {
        enqueued: std::sync::Mutex<Vec<String>>,
    }

    #[async_trait::async_trait]
    impl MediaQueuePort for RecordingQueue {
        async fn enqueue_processing(&self, asset_id: &str) -> Result<(), DomainError> {
            self.enqueued.lock().unwrap().push(asset_id.to_owned());
            Ok(())
        }
    }

    struct Harness {
        service: Services,
        store: Arc<Store>,
        storage: Arc<SandboxStorage>,
        queue: Arc<RecordingQueue>,
    }

    async fn harness() -> Harness {
        let store = Arc::new(Store::connect("sqlite::memory:").await.unwrap());
        let storage = Arc::new(SandboxStorage::with_base("http://test.local"));
        let queue = Arc::new(RecordingQueue::default());
        let service = Services::new(
            store.clone() as Arc<dyn Repository>,
            Arc::new(UnusedMatcher),
            Arc::new(UnusedPasswords),
        )
        .with_storage(storage.clone() as Arc<dyn StoragePort>)
        .with_media(store.clone() as Arc<dyn MediaStorePort>)
        .with_media_queue(queue.clone() as Arc<dyn MediaQueuePort>)
        .with_media_transform(Arc::new(StubTransform));
        Harness {
            service,
            store,
            storage,
            queue,
        }
    }

    /// Writes the session record that `support::user` resolves a bearer token through.
    async fn signed_in(harness: &Harness, token: &str) -> String {
        let uid = uuid::Uuid::new_v4().to_string();
        harness
            .store
            .put(
                "session",
                &hash(token),
                &uid,
                "",
                json!({
                    "user_id": uid,
                    "expires_at": (Utc::now() + Duration::hours(1)).timestamp(),
                }),
            )
            .await
            .unwrap();
        uid
    }

    fn declarations(count: usize) -> Vec<UploadDeclaration> {
        (0..count)
            .map(|_| UploadDeclaration {
                content_type: "image/jpeg".into(),
                bytes: 4096,
            })
            .collect()
    }

    fn asset_id(intents: &Value, index: usize) -> String {
        intents["uploads"][index]["asset_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn put(harness: &Harness, uid: &str, asset_id: &str, body: &[u8]) {
        harness
            .storage
            .accept_dev_upload(&original_key(uid, asset_id), body.to_vec())
            .await
            .unwrap();
    }

    async fn stored(harness: &Harness, key: &str) -> bool {
        harness.storage.get_dev_object(key).await.unwrap().is_some()
    }

    /// Intent → PUT → finalize, i.e. the exact state the worker is handed.
    async fn prepared(harness: &Harness, token: &str, uid: &str) -> String {
        let intents = create_upload_intents(&harness.service, Some(token), declarations(1))
            .await
            .unwrap();
        let id = asset_id(&intents, 0);
        put(harness, uid, &id, JPEG_HEAD).await;
        finalize_upload(&harness.service, Some(token), &id)
            .await
            .unwrap();
        id
    }

    #[tokio::test]
    async fn concurrent_intents_cannot_overbook_five_slots() {
        let harness = harness().await;
        signed_in(&harness, "concurrent").await;
        let (first, second) = tokio::join!(
            create_upload_intents(&harness.service, Some("concurrent"), declarations(3)),
            create_upload_intents(&harness.service, Some("concurrent"), declarations(3))
        );
        assert!(first.is_err() || second.is_err());
        let listed = list_media(&harness.service, Some("concurrent"))
            .await
            .unwrap();
        let assets = listed["assets"].as_array().unwrap();
        assert!(assets.len() <= 5);
        assert!(assets
            .iter()
            .all(|a| (0..5).contains(&a["position"].as_i64().unwrap())));
    }

    #[tokio::test]
    async fn intents_reserve_slots_and_hand_back_put_targets() {
        let harness = harness().await;
        let uid = signed_in(&harness, "t1").await;
        let response = create_upload_intents(&harness.service, Some("t1"), declarations(2))
            .await
            .unwrap();
        assert_eq!(response["uploads"].as_array().unwrap().len(), 2);
        assert_eq!(response["used_slots"], 2);
        assert_eq!(
            response["max_photos"],
            MediaLimits::default().max_photos as i64
        );
        let first = &response["uploads"][0];
        assert_eq!(first["method"], "PUT");
        assert_eq!(first["headers"]["content-type"], "image/jpeg");
        assert!(first["url"]
            .as_str()
            .unwrap()
            .starts_with("http://test.local"));
        assert!(first["expires_at"].as_str().unwrap().len() > 20);
        assert_eq!(first["position"], 0);
        assert_eq!(response["uploads"][1]["position"], 1);

        let listed = list_media(&harness.service, Some("t1")).await.unwrap();
        assert_eq!(listed["assets"].as_array().unwrap().len(), 2);
        assert_eq!(listed["assets"][0]["status"], "pending");
        // A bucket key is never part of a client payload.
        assert!(!listed.to_string().contains("uploads/"));
        assert!(!listed.to_string().contains(&uid));
    }

    #[tokio::test]
    async fn intents_enforce_the_photo_quota_and_accepted_types() {
        let harness = harness().await;
        signed_in(&harness, "t1").await;
        assert!(
            create_upload_intents(&harness.service, Some("t1"), declarations(5))
                .await
                .is_ok()
        );
        let overflow = create_upload_intents(&harness.service, Some("t1"), declarations(1))
            .await
            .unwrap_err();
        assert_eq!(overflow.0, ErrorKind::Invalid);
        assert!(overflow.1.contains("limit"));

        let error = create_upload_intents(
            &harness.service,
            Some("t1"),
            vec![UploadDeclaration {
                content_type: "image/heic".into(),
                bytes: 1024,
            }],
        )
        .await
        .unwrap_err();
        assert!(error.1.contains("unsupported content type"));

        let oversized = create_upload_intents(
            &harness.service,
            Some("t1"),
            vec![UploadDeclaration {
                content_type: "image/jpeg".into(),
                bytes: harness.service.media_limits.max_bytes + 1,
            }],
        )
        .await
        .unwrap_err();
        assert!(oversized.1.contains("limit is"));
    }

    #[tokio::test]
    async fn finalize_accepts_real_bytes_and_queues_exactly_one_job() {
        let harness = harness().await;
        let uid = signed_in(&harness, "t1").await;
        let intents = create_upload_intents(&harness.service, Some("t1"), declarations(1))
            .await
            .unwrap();
        let id = asset_id(&intents, 0);
        put(&harness, &uid, &id, JPEG_HEAD).await;

        let result = finalize_upload(&harness.service, Some("t1"), &id)
            .await
            .unwrap();
        assert_eq!(result["status"], "processing");
        assert_eq!(result["format"], "jpeg");
        assert_eq!(result["bytes"], 5);
        assert_eq!(
            harness.queue.enqueued.lock().unwrap().as_slice(),
            [id.as_str()]
        );

        // A client that retries finalize must not enqueue a second job.
        let again = finalize_upload(&harness.service, Some("t1"), &id)
            .await
            .unwrap();
        assert_eq!(again["status"], "processing");
        assert_eq!(harness.queue.enqueued.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn finalize_rejects_missing_empty_and_disguised_uploads() {
        let harness = harness().await;
        let uid = signed_in(&harness, "t1").await;
        let intents = create_upload_intents(&harness.service, Some("t1"), declarations(3))
            .await
            .unwrap();
        let ids = (0..3).map(|i| asset_id(&intents, i)).collect::<Vec<_>>();

        let error = finalize_upload(&harness.service, Some("t1"), &ids[0])
            .await
            .unwrap_err();
        assert!(error.1.contains("not reached storage"));
        assert_eq!(harness.queue.enqueued.lock().unwrap().len(), 0);

        put(&harness, &uid, &ids[1], &[]).await;
        let error = finalize_upload(&harness.service, Some("t1"), &ids[1])
            .await
            .unwrap_err();
        assert!(error.1.contains("empty"));

        // SVG bytes under a declared image/jpeg content type.
        put(&harness, &uid, &ids[2], b"<svg onload=alert(1)>").await;
        let error = finalize_upload(&harness.service, Some("t1"), &ids[2])
            .await
            .unwrap_err();
        assert!(error.1.contains("vector"));
        assert!(!stored(&harness, &original_key(&uid, &ids[2])).await);

        let listed = list_media(&harness.service, Some("t1")).await.unwrap();
        let statuses = listed["assets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|asset| asset["status"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        // Failed uploads free their slot, so only the still-pending one is listed.
        assert_eq!(statuses, vec!["pending"]);
    }

    #[tokio::test]
    async fn media_calls_stay_inside_the_owning_profile() {
        let harness = harness().await;
        let owner = signed_in(&harness, "t1").await;
        signed_in(&harness, "t2").await;
        let intents = create_upload_intents(&harness.service, Some("t1"), declarations(1))
            .await
            .unwrap();
        let id = asset_id(&intents, 0);
        put(&harness, &owner, &id, JPEG_HEAD).await;

        for attempt in [
            finalize_upload(&harness.service, Some("t2"), &id).await,
            delete_media(&harness.service, Some("t2"), &id).await,
        ] {
            assert_eq!(attempt.unwrap_err().0, ErrorKind::Forbidden);
        }
        // Another member cannot read a private slot list either.
        assert!(
            list_media(&harness.service, Some("t2")).await.unwrap()["assets"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn processing_publishes_variants_and_deletes_the_original() {
        let harness = harness().await;
        let uid = signed_in(&harness, "t1").await;
        let id = prepared(&harness, "t1", &uid).await;

        process_asset(&harness.service, &id).await.unwrap();
        let ready = list_media(&harness.service, Some("t1")).await.unwrap();
        assert_eq!(ready["assets"][0]["status"], "ready");
        assert_eq!(ready["assets"][0]["width"], 1600);
        for size in RENDERED_SIZES {
            let key = variant_key(&uid, &id, size);
            assert!(stored(&harness, &key).await);
            assert_eq!(
                ready["assets"][0]["urls"][size],
                harness.storage.public_url(&key)
            );
        }
        // EXIF/GPS-bearing original must not outlive its rendered variants.
        assert!(!stored(&harness, &original_key(&uid, &id)).await);

        let photos = public_photos(&harness.service, &uid).await.unwrap();
        assert_eq!(photos["photos"].as_array().unwrap().len(), 1);
        assert!(!photos.to_string().contains("uploads/"));
    }

    #[tokio::test]
    async fn processing_failure_releases_the_slot_and_the_bytes() {
        let harness = harness().await;
        let uid = signed_in(&harness, "t1").await;
        let intents = create_upload_intents(&harness.service, Some("t1"), declarations(1))
            .await
            .unwrap();
        let id = asset_id(&intents, 0);
        // Valid JPEG magic bytes at finalize, but a payload the decoder cannot finish.
        put(&harness, &uid, &id, b"\xFF\xD8\xFFtruncated").await;
        finalize_upload(&harness.service, Some("t1"), &id)
            .await
            .unwrap();

        process_asset(&harness.service, &id).await.unwrap();
        let listed = list_media(&harness.service, Some("t1")).await.unwrap();
        assert!(listed["assets"].as_array().unwrap().is_empty());
        assert!(!stored(&harness, &original_key(&uid, &id)).await);
        let history = harness.store.list_assets(&uid).await.unwrap();
        assert_eq!(history[0].status, MediaStatus::Failed);
        assert!(history[0].error.as_ref().unwrap().contains("decode failed"));
    }

    #[tokio::test]
    async fn ordering_replaces_the_whole_ladder_or_fails() {
        let harness = harness().await;
        signed_in(&harness, "t1").await;
        let intents = create_upload_intents(&harness.service, Some("t1"), declarations(3))
            .await
            .unwrap();
        let ids = (0..3).map(|i| asset_id(&intents, i)).collect::<Vec<_>>();
        let reversed = vec![ids[2].clone(), ids[0].clone(), ids[1].clone()];

        let response = reorder_media(&harness.service, Some("t1"), reversed.clone())
            .await
            .unwrap();
        assert_eq!(
            response["assets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|asset| asset["id"].as_str().unwrap())
                .collect::<Vec<_>>(),
            reversed.iter().map(String::as_str).collect::<Vec<_>>()
        );

        let error = reorder_media(&harness.service, Some("t1"), vec![ids[0].clone()])
            .await
            .unwrap_err();
        assert!(error.1.contains("expected 3 photo ids"));
        assert!(reorder_media(
            &harness.service,
            Some("t1"),
            vec![ids[0].clone(), ids[1].clone(), "not-mine".into()]
        )
        .await
        .unwrap_err()
        .1
        .contains("does not belong"));
    }

    #[tokio::test]
    async fn delete_frees_the_slot_and_removes_every_object() {
        let harness = harness().await;
        let uid = signed_in(&harness, "t1").await;
        let id = prepared(&harness, "t1", &uid).await;
        process_asset(&harness.service, &id).await.unwrap();

        delete_media(&harness.service, Some("t1"), &id)
            .await
            .unwrap();
        assert!(
            list_media(&harness.service, Some("t1")).await.unwrap()["assets"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        for size in RENDERED_SIZES {
            assert!(!stored(&harness, &variant_key(&uid, &id, size)).await);
        }
        assert_eq!(
            delete_media(&harness.service, Some("t1"), &id)
                .await
                .unwrap_err()
                .0,
            ErrorKind::NotFound
        );
    }

    #[tokio::test]
    async fn stale_intents_expire_and_release_their_slots() {
        let harness = harness().await;
        let uid = signed_in(&harness, "t1").await;
        let intents = create_upload_intents(&harness.service, Some("t1"), declarations(1))
            .await
            .unwrap();
        let id = asset_id(&intents, 0);
        let key = original_key(&uid, &id);
        put(&harness, &uid, &id, JPEG_HEAD).await;

        // Backdate past the presign TTL: this is the abandoned-app case the sweep exists for.
        harness
            .store
            .db
            .execute(Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                format!(
                    "UPDATE media_assets SET created_at = '2000-01-01 00:00:00' WHERE id = '{id}'"
                ),
            ))
            .await
            .unwrap();

        assert_eq!(expire_stale_uploads(&harness.service).await.unwrap(), 1);
        assert!(!stored(&harness, &key).await);
        assert!(
            list_media(&harness.service, Some("t1")).await.unwrap()["assets"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        // A fresh intent is never swept.
        let fresh = create_upload_intents(&harness.service, Some("t1"), declarations(1))
            .await
            .unwrap();
        put(&harness, &uid, &asset_id(&fresh, 0), JPEG_HEAD).await;
        assert_eq!(expire_stale_uploads(&harness.service).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn endpoints_report_unwired_media_ports() {
        let store = Arc::new(Store::connect("sqlite::memory:").await.unwrap());
        let service = Services::new(
            store as Arc<dyn Repository>,
            Arc::new(UnusedMatcher),
            Arc::new(UnusedPasswords),
        );
        assert_eq!(
            list_media(&service, Some("t1")).await.unwrap_err().0,
            ErrorKind::Unavailable
        );
        let id = "anything";
        assert_eq!(
            process_asset(&service, id).await.unwrap_err().0,
            ErrorKind::Unavailable
        );
    }
}
