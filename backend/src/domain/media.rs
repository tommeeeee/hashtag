//! Media domain rules: accepted photo formats, quota, status machine and variant ladder.
//!
//! Pure logic only — no HTTP, no storage SDK. The upload flow is presigned-direct, so the
//! bytes never pass through this process; the rules here are what makes trusting them safe:
//! the client *declares* a format and size, but the server decides from the object it reads.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Members get exactly five photo slots. Enforced in the use case, never in a handler.
pub const DEFAULT_MAX_PHOTOS: usize = 5;
/// Per-file ceiling for a declared upload; large enough for a phone camera JPEG.
pub const DEFAULT_MAX_BYTES: u64 = 12 * 1024 * 1024;
/// Presigned PUT validity. Short on purpose: a slot is reserved the moment it is issued.
pub const DEFAULT_UPLOAD_TTL_SECS: i64 = 300;
/// Worker gives up after this many transform attempts so one bad file cannot loop forever.
pub const MAX_PROCESSING_ATTEMPTS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaStatus {
    /// Intent issued, waiting for the client PUT.
    Pending,
    /// Bytes verified in the bucket; queued for transform.
    Processing,
    /// Variants published, safe to render.
    Ready,
    /// Rejected or unrecoverable; objects removed.
    Failed,
    /// Member removed it. Terminal.
    Deleted,
}

impl MediaStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Ready => "ready",
            Self::Failed => "failed",
            Self::Deleted => "deleted",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "processing" => Some(Self::Processing),
            "ready" => Some(Self::Ready),
            "failed" => Some(Self::Failed),
            "deleted" => Some(Self::Deleted),
            _ => None,
        }
    }

    /// Still occupies one of the five slots.
    pub fn counts_toward_quota(&self) -> bool {
        matches!(self, Self::Pending | Self::Processing | Self::Ready)
    }

    pub fn is_public(&self) -> bool {
        *self == Self::Ready
    }
}

/// Formats the transform pipeline can decode and re-encode. Anything else is refused,
/// including SVG (script injection) and HEIC (no decoder in this build).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputFormat {
    Jpeg,
    Png,
    WebP,
}

impl InputFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Png => "png",
            Self::WebP => "webp",
        }
    }

    pub fn content_type(&self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::WebP => "image/webp",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "jpeg" | "jpg" => Some(Self::Jpeg),
            "png" => Some(Self::Png),
            "webp" => Some(Self::WebP),
            _ => None,
        }
    }
}

/// Declared but unsupported container, kept only so the client can show a useful message.
pub fn rejected_reason_for(sniffed: &[u8]) -> Option<&'static str> {
    if sniffs_heic(sniffed) {
        return Some("HEIC/HEIF is not supported; export the photo as JPEG or PNG");
    }
    if starts_with(sniffed, b"<svg") || starts_with(sniffed, b"<?xml") {
        return Some("vector images are not accepted");
    }
    if starts_with(sniffed, b"GIF8") {
        return Some("animated GIF is not accepted");
    }
    None
}

/// Magic-byte decision. The declared content type is never trusted.
pub fn sniff_format(bytes: &[u8]) -> Option<InputFormat> {
    if starts_with(bytes, &[0xFF, 0xD8, 0xFF]) {
        return Some(InputFormat::Jpeg);
    }
    if starts_with(bytes, &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(InputFormat::Png);
    }
    if bytes.len() >= 12 && starts_with(bytes, b"RIFF") && &bytes[8..12] == b"WEBP" {
        return Some(InputFormat::WebP);
    }
    None
}

fn sniffs_heic(bytes: &[u8]) -> bool {
    bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && matches!(
            &bytes[8..12],
            b"heic" | b"heix" | b"mif1" | b"msf1" | b"hevc"
        )
}

fn starts_with(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.len() >= needle.len() && &haystack[..needle.len()] == needle
}

/// One rung of the render ladder. `max_edge` keeps aspect ratio and only ever shrinks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VariantSpec {
    pub name: &'static str,
    pub max_edge: u32,
}

/// thumb = list avatar, card = discover grid, hero = full-screen photo view.
pub const VARIANTS: [VariantSpec; 3] = [
    VariantSpec {
        name: "thumb",
        max_edge: 400,
    },
    VariantSpec {
        name: "card",
        max_edge: 1080,
    },
    VariantSpec {
        name: "hero",
        max_edge: 1600,
    },
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaVariant {
    pub size: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub url: String,
}

/// One rendered rung of the ladder, still holding encoded bytes in memory.
#[derive(Clone, Debug)]
pub struct RenderedVariant {
    pub size: String,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// The transform result for one original, before any variant is published.
#[derive(Clone, Debug)]
pub struct RenderedImage {
    pub width: u32,
    pub height: u32,
    pub format: InputFormat,
    pub variants: Vec<RenderedVariant>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MediaAsset {
    pub id: String,
    pub profile_id: String,
    pub status: MediaStatus,
    /// Private original key. Never returned to a client.
    pub storage_key: String,
    pub content_type: String,
    pub format: Option<InputFormat>,
    pub declared_bytes: i64,
    pub actual_bytes: Option<i64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub position: i32,
    pub variants: Vec<MediaVariant>,
    pub error: Option<String>,
    pub attempts: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub processed_at: Option<DateTime<Utc>>,
}

impl MediaAsset {
    pub fn new_pending(
        id: String,
        profile_id: &str,
        storage_key: String,
        content_type: &str,
        declared_bytes: i64,
        position: i32,
    ) -> Self {
        let now = Utc::now();
        Self {
            id,
            profile_id: profile_id.to_owned(),
            status: MediaStatus::Pending,
            storage_key,
            content_type: content_type.to_owned(),
            format: None,
            declared_bytes,
            actual_bytes: None,
            width: None,
            height: None,
            position,
            variants: Vec::new(),
            error: None,
            attempts: 0,
            created_at: now,
            updated_at: now,
            processed_at: None,
        }
    }

    pub fn public_variant(&self, size: &str) -> Option<&MediaVariant> {
        self.variants.iter().find(|v| v.size == size)
    }

    /// Client-facing projection: URLs of rendered variants only, never bucket keys.
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "status": self.status.as_str(),
            "position": self.position,
            "content_type": self.content_type,
            "format": self.format.map(|f| f.as_str()),
            "bytes": self.actual_bytes.unwrap_or(self.declared_bytes),
            "width": self.width,
            "height": self.height,
            "error": self.error,
            "created_at": self.created_at.to_rfc3339(),
            "updated_at": self.updated_at.to_rfc3339(),
            "variants": self.variants,
            "urls": {
                "thumb": self.public_variant("thumb").map(|v| v.url.clone()),
                "card": self.public_variant("card").map(|v| v.url.clone()),
                "hero": self.public_variant("hero").map(|v| v.url.clone()),
            }
        })
    }
}

/// Limits applied to a declared upload before any bucket call happens.
#[derive(Clone, Copy, Debug)]
pub struct MediaLimits {
    pub max_photos: usize,
    pub max_bytes: u64,
    pub upload_ttl_secs: i64,
}

impl Default for MediaLimits {
    fn default() -> Self {
        Self {
            max_photos: DEFAULT_MAX_PHOTOS,
            max_bytes: DEFAULT_MAX_BYTES,
            upload_ttl_secs: DEFAULT_UPLOAD_TTL_SECS,
        }
    }
}

impl MediaLimits {
    pub fn from_env() -> Self {
        let parse = |key: &str, fallback: i64| -> i64 {
            std::env::var(key)
                .ok()
                .and_then(|v| v.trim().parse::<i64>().ok())
                .filter(|v| *v > 0)
                .unwrap_or(fallback)
        };
        Self {
            max_photos: parse("MEDIA_MAX_PHOTOS", DEFAULT_MAX_PHOTOS as i64).clamp(1, 5) as usize,
            max_bytes: parse("MEDIA_MAX_BYTES", DEFAULT_MAX_BYTES as i64).max(1024) as u64,
            upload_ttl_secs: parse("MEDIA_UPLOAD_TTL_SECS", DEFAULT_UPLOAD_TTL_SECS)
                .clamp(30, 604_800),
        }
    }
}

/// Declared upload item from the client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadDeclaration {
    pub content_type: String,
    pub bytes: u64,
}

/// Validates one declared upload. Returns the declared format hint so the presigned PUT can
/// carry a matching content type; the real format is still decided from the bytes later.
pub fn validate_declaration(
    item: &UploadDeclaration,
    limits: &MediaLimits,
) -> Result<InputFormat, String> {
    let normalized = item.content_type.trim().to_ascii_lowercase();
    let format = InputFormat::parse(normalized.trim_start_matches("image/"))
        .filter(|_| normalized.starts_with("image/"))
        .ok_or_else(|| {
            format!(
                "unsupported content type '{}'; send image/jpeg, image/png or image/webp",
                item.content_type
            )
        })?;
    if item.bytes == 0 {
        return Err("file is empty".to_owned());
    }
    if item.bytes > limits.max_bytes {
        return Err(format!(
            "file is {} bytes, limit is {} bytes",
            item.bytes, limits.max_bytes
        ));
    }
    Ok(format)
}

/// Quota gate for a batch of intents against the slots already held.
pub fn check_quota(used: usize, requested: usize, limits: &MediaLimits) -> Result<(), String> {
    if requested == 0 {
        return Err("no uploads requested".to_owned());
    }
    if requested > limits.max_photos {
        return Err(format!(
            "cannot request {} uploads, limit is {}",
            requested, limits.max_photos
        ));
    }
    if used + requested > limits.max_photos {
        return Err(format!(
            "profile photo limit reached: {} of {} slots in use",
            used, limits.max_photos
        ));
    }
    Ok(())
}

/// Next free slot in the ladder, ignoring removed assets.
pub fn next_position(active_positions: &[i32]) -> i32 {
    let mut candidate = 0i32;
    let mut positions = active_positions.to_vec();
    positions.sort_unstable();
    positions.dedup();
    for seen in positions.into_iter().filter(|p| *p >= 0) {
        if seen == candidate {
            candidate += 1;
        }
    }
    candidate
}

/// Ordering replacement must name every active asset exactly once, otherwise two clients
/// racing would silently drop a slot.
pub fn validate_order(active_ids: &[String], requested: &[String]) -> Result<(), String> {
    if requested.is_empty() {
        return Err("provide the full photo order".to_owned());
    }
    if requested.len() != active_ids.len() {
        return Err(format!(
            "expected {} photo ids, received {}",
            active_ids.len(),
            requested.len()
        ));
    }
    for id in requested {
        if !active_ids.iter().any(|active| active == id) {
            return Err(format!("photo {id} does not belong to this profile"));
        }
    }
    if requested
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len()
        != requested.len()
    {
        return Err("duplicate photo id in order".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration(content_type: &str, bytes: u64) -> UploadDeclaration {
        UploadDeclaration {
            content_type: content_type.to_owned(),
            bytes,
        }
    }

    #[test]
    fn limits_allow_five_photos_by_default() {
        let limits = MediaLimits::default();
        assert_eq!(limits.max_photos, 5);
        assert!(check_quota(4, 1, &limits).is_ok());
        assert!(check_quota(5, 1, &limits).is_err());
        assert!(check_quota(3, 3, &limits).is_err());
        assert!(check_quota(0, 6, &limits).is_err());
        assert!(check_quota(0, 0, &limits).is_err());
    }

    #[test]
    fn declaration_rejects_unsupported_types_and_oversize() {
        let limits = MediaLimits::default();
        assert_eq!(
            validate_declaration(&declaration("image/jpeg", 1024), &limits).unwrap(),
            InputFormat::Jpeg
        );
        assert_eq!(
            validate_declaration(&declaration("IMAGE/WEBP", 1024), &limits).unwrap(),
            InputFormat::WebP
        );
        assert!(validate_declaration(&declaration("image/svg+xml", 1024), &limits).is_err());
        assert!(validate_declaration(&declaration("image/heic", 1024), &limits).is_err());
        assert!(validate_declaration(&declaration("application/pdf", 1024), &limits).is_err());
        assert!(validate_declaration(&declaration("image/png", 0), &limits).is_err());
        assert!(
            validate_declaration(&declaration("image/png", DEFAULT_MAX_BYTES + 1), &limits)
                .is_err()
        );
    }

    #[test]
    fn sniffing_uses_magic_bytes_not_extensions() {
        assert_eq!(
            sniff_format(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00]),
            Some(InputFormat::Jpeg)
        );
        assert_eq!(
            sniff_format(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00]),
            Some(InputFormat::Png)
        );
        let mut webp = b"RIFF\x00\x00\x00\x00WEBPVP8 ".to_vec();
        webp.resize(16, 0);
        assert_eq!(sniff_format(&webp), Some(InputFormat::WebP));
        assert_eq!(sniff_format(b"GIF89a"), None);
        assert_eq!(sniff_format(b"<?xml version"), None);
        assert_eq!(sniff_format(&[]), None);
    }

    #[test]
    fn rejected_reason_names_heic_and_svg() {
        let mut heic = b"\x00\x00\x00\x18ftypmif1".to_vec();
        heic.resize(24, 0);
        assert!(rejected_reason_for(&heic).unwrap().contains("HEIC"));
        assert!(rejected_reason_for(b"<svg onload=alert(1)>")
            .unwrap()
            .contains("vector"));
        assert!(rejected_reason_for(b"RIFF\x00\x00\x00\x00WEBP").is_none());
    }

    #[test]
    fn status_machine_gates_quota_and_visibility() {
        assert!(MediaStatus::Pending.counts_toward_quota());
        assert!(MediaStatus::Processing.counts_toward_quota());
        assert!(MediaStatus::Ready.counts_toward_quota());
        assert!(!MediaStatus::Failed.counts_toward_quota());
        assert!(!MediaStatus::Deleted.counts_toward_quota());
        assert!(MediaStatus::Ready.is_public());
        assert!(!MediaStatus::Processing.is_public());
        assert_eq!(MediaStatus::parse("ready"), Some(MediaStatus::Ready));
        assert_eq!(MediaStatus::parse("nope"), None);
    }

    #[test]
    fn position_fills_first_gap() {
        assert_eq!(next_position(&[]), 0);
        assert_eq!(next_position(&[0]), 1);
        assert_eq!(next_position(&[0, 2]), 1);
        assert_eq!(next_position(&[0, 1, 2, 3, 4]), 5);
    }

    #[test]
    fn order_must_be_complete_and_unique() {
        let active: Vec<String> = vec!["a".into(), "b".into(), "c".into()];
        assert!(validate_order(&active, &["c".into(), "a".into(), "b".into()]).is_ok());
        assert!(validate_order(&active, &["c".into(), "a".into()]).is_err());
        assert!(validate_order(&active, &["c".into(), "a".into(), "x".into()]).is_err());
        assert!(validate_order(&active, &["a".into(), "a".into(), "b".into()]).is_err());
        assert!(validate_order(&active, &[]).is_err());
    }

    #[test]
    fn asset_json_exposes_variant_urls_not_bucket_keys() {
        let mut asset = MediaAsset::new_pending(
            "m1".into(),
            "u1",
            "uploads/u1/m1/original".into(),
            "image/jpeg",
            2048,
            0,
        );
        asset.status = MediaStatus::Ready;
        asset.variants = vec![MediaVariant {
            size: "thumb".into(),
            width: 400,
            height: 300,
            bytes: 1234,
            url: "https://cdn.example/1".into(),
        }];
        let value = asset.to_json();
        assert_eq!(value["status"], "ready");
        assert_eq!(value["urls"]["thumb"], "https://cdn.example/1");
        assert_eq!(value["urls"]["card"], Value::Null);
        let text = value.to_string();
        assert!(!text.contains("uploads/u1/m1/original"));
        assert!(!text.contains("storage_key"));
    }

    #[test]
    fn variant_ladder_covers_three_render_sizes() {
        assert_eq!(VARIANTS.len(), 3);
        assert_eq!(VARIANTS[0].name, "thumb");
        assert!(VARIANTS[0].max_edge < VARIANTS[1].max_edge);
        assert!(VARIANTS[1].max_edge < VARIANTS[2].max_edge);
    }
}
