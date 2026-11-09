//! Object storage adapters: Cloudflare R2 / MinIO / AWS S3 through one SigV4 client, plus an
//! in-process sandbox backend for demo mode and Playwright runs.
use crate::application::ports::StoragePort;
use std::sync::Arc;

/// Immutable, one-year edge cache: variant keys are UUIDs and are never overwritten.
pub(super) const VARIANT_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

#[derive(Clone, Debug)]
pub struct StorageConfig {
    pub endpoint_url: String,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
    /// Public CDN edge origin, e.g. `https://cdn.hastag.app` (R2 custom domain) or
    /// `http://127.0.0.1:9000/hastag-media` for MinIO.
    pub cdn_base_url: String,
}

impl StorageConfig {
    /// Reads standard S3-compatible variables so R2, MinIO and AWS share one code path.
    /// `None` means the bucket is unconfigured, which selects the sandbox backend.
    /// The lookup is injected so configuration parsing is testable without process env races.
    pub fn from_env() -> Option<Self> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    pub fn from_lookup(mut lookup: impl FnMut(&str) -> Option<String>) -> Option<Self> {
        let bucket = lookup("S3_BUCKET")?.trim().to_owned();
        if bucket.is_empty() {
            return None;
        }
        let endpoint_url = lookup("S3_ENDPOINT_URL")
            .unwrap_or_else(|| "https://s3.amazonaws.com".to_owned())
            .trim()
            .trim_end_matches('/')
            .to_owned();
        let access_key = lookup("S3_ACCESS_KEY_ID")
            .or_else(|| lookup("AWS_ACCESS_KEY_ID"))
            .unwrap_or_default();
        let secret_key = lookup("S3_SECRET_ACCESS_KEY")
            .or_else(|| lookup("AWS_SECRET_ACCESS_KEY"))
            .unwrap_or_default();
        if access_key.trim().is_empty() || secret_key.trim().is_empty() {
            tracing::warn!(
                "S3_BUCKET is set without credentials; media uploads stay on the sandbox backend"
            );
            return None;
        }
        let cdn_base_url = lookup("MEDIA_CDN_BASE_URL")
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| format!("{endpoint_url}/{bucket}"));
        Some(Self {
            endpoint_url,
            // Cloudflare R2 expects `auto`; MinIO and AWS accept an explicit region.
            region: lookup("S3_REGION")
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| "auto".to_owned()),
            bucket,
            access_key,
            secret_key,
            cdn_base_url: cdn_base_url.trim_end_matches('/').to_owned(),
        })
    }
}

mod s3;
mod sandbox;
pub use s3::S3Storage;
pub use sandbox::SandboxStorage;

/// Origin the sandbox route advertises for presigned URLs, derived from `BIND_ADDR`.
pub fn sandbox_base_url() -> String {
    base_from_bind(&std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_owned()))
}

pub(super) fn base_from_bind(addr: &str) -> String {
    let host = match addr.strip_prefix("0.0.0.0") {
        Some(rest) => format!("127.0.0.1{rest}"),
        None => addr.to_owned(),
    };
    format!("http://{host}")
}

/// Chooses the backend from the environment. Production must not silently fall back: an
/// unreachable bucket is a boot failure, not a demo-mode surprise.
pub async fn storage_from_env() -> Arc<dyn StoragePort> {
    if is_production()
        && std::env::var("MEDIA_CDN_BASE_URL")
            .unwrap_or_default()
            .trim()
            .is_empty()
    {
        panic!("APP_ENV=production requires MEDIA_CDN_BASE_URL for rendered photos");
    }
    match StorageConfig::from_env() {
        Some(config) => match S3Storage::connect(config).await {
            Ok(storage) => Arc::new(storage),
            Err(error) => {
                if is_production() {
                    panic!("production requires a reachable media bucket: {error}");
                }
                tracing::warn!(error = %error, "media bucket unavailable; using sandbox storage");
                Arc::new(SandboxStorage::with_base(sandbox_base_url()))
            }
        },
        None => {
            if is_production() {
                panic!("APP_ENV=production requires S3_BUCKET and media credentials");
            }
            tracing::info!("media backend=sandbox (no S3_BUCKET configured)");
            Arc::new(SandboxStorage::with_base(sandbox_base_url()))
        }
    }
}

fn is_production() -> bool {
    std::env::var("APP_ENV").as_deref() == Ok("production")
}

#[cfg(test)]
mod tests;
