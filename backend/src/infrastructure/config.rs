//! Runtime settings are parsed at the infrastructure boundary.
use crate::domain::media::{
    MediaLimits, DEFAULT_MAX_BYTES, DEFAULT_MAX_PHOTOS, DEFAULT_UPLOAD_TTL_SECS,
};

pub fn media_limits_from_env() -> MediaLimits {
    let parse = |key: &str, fallback: i64| -> i64 {
        std::env::var(key)
            .ok()
            .and_then(|v| v.trim().parse::<i64>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(fallback)
    };
    MediaLimits {
        max_photos: parse("MEDIA_MAX_PHOTOS", DEFAULT_MAX_PHOTOS as i64).clamp(1, 5) as usize,
        max_bytes: parse("MEDIA_MAX_BYTES", DEFAULT_MAX_BYTES as i64).max(1024) as u64,
        upload_ttl_secs: parse("MEDIA_UPLOAD_TTL_SECS", DEFAULT_UPLOAD_TTL_SECS).clamp(30, 604_800),
    }
}
