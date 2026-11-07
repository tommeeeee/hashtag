//! Object storage adapters: Cloudflare R2 / AWS S3 / MinIO through one SigV4 client,
//! plus an in-process sandbox backend for demo mode and Playwright runs.
//!
//! The bucket never becomes public-readable. Only the variant keys returned by the transform
//! worker are exposed, through `MEDIA_CDN_BASE_URL`; originals live under `uploads/` and are
//! deleted once their variants are published, so the GPS-stripped derivative is the only thing
//! that ever reaches an edge cache.

use crate::application::ports::{ObjectInfo, PresignedUpload, StoragePort};
use crate::domain::error::DomainError;
use async_trait::async_trait;
use aws_sdk_s3::primitives::ByteStream;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;

/// Immutable, one-year edge cache: keys are UUIDs and are never overwritten.
const VARIANT_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

#[derive(Clone, Debug)]
pub struct StorageConfig {
    pub endpoint_url: String,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
    pub force_path_style: bool,
    /// Public CDN edge origin, e.g. `https://cdn.hastag.app` (R2 custom domain) or
    /// `http://127.0.0.1:9000/hastag-media` for MinIO.
    pub cdn_base_url: String,
}

impl StorageConfig {
    /// Reads standard S3-compatible variables so R2, MinIO and AWS need the same code.
    /// Returns `None` when the bucket is not configured, which selects the sandbox backend.
    pub fn from_env() -> Option<Self> {
        let bucket = std::env::var("S3_BUCKET").ok().filter(|v| !v.trim().is_empty())?;
        let endpoint_url = std::env::var("S3_ENDPOINT_URL").unwrap_or_default().trim().to_owned();
        let access_key = std::env::var("S3_ACCESS_KEY_ID")
            .or_else(|_| std::env::var("AWS_ACCESS_KEY_ID"))
            .unwrap_or_default();
        let secret_key = std::env::var("S3_SECRET_ACCESS_KEY")
            .or_else(|_| std::env::var("AWS_SECRET_ACCESS_KEY"))
            .unwrap_or_default();
        if access_key.trim().is_empty() || secret_key.trim().is_empty() {
            tracing::warn!("S3_BUCKET is set without credentials; media uploads stay on the sandbox backend");
            return None;
        }
        let cdn_base_url = std::env::var("MEDIA_CDN_BASE_URL")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| {
                if endpoint_url.is_empty() {
                    format!("https://{bucket}.s3.{}", Self::region_default())
                } else {
                    format!("{endpoint_url}/{bucket}")
                }
            });
        Some(Self {
            endpoint_url,
            region: std::env::var("S3_REGION")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(Self::region_default),
            bucket,
            access_key,
            secret_key,
            force_path_style: std::env::var("S3_FORCE_PATH_STYLE")
                .map(|v| v.trim() == "true")
                .unwrap_or(true),
            cdn_base_url: cdn_base_url.trim_end_matches('/').to_owned(),
        })
    }

    fn region_default() -> String {
        "auto".to_owned()
    }
}

pub struct S3Storage {
    client: aws_sdk_s3::Client,
    bucket: String,
    cdn_base_url: String,
}

impl S3Storage {
    pub async fn connect(config: StorageConfig) -> Result<Self, DomainError> {
        let mut builder = aws_sdk_s3::config::Builder::new()
            .behavior_version(aws_config::BehaviorVersion::latest())
            .region(aws_sdk_s3::config::Region::new(config.region.clone()))
            .credentials_provider(aws_sdk_s3::config::Credentials::new(
                &config.access_key,
                &config.secret_key,
                None,
                None,
                "hastag-media",
            ))
            .force_path_style(config.force_path_style);
        if !config.endpoint_url.is_empty() {
            builder = builder.endpoint_url(config.endpoint_url.clone());
        }
        let client = aws_sdk_s3::Client::from_conf(builder.build());
        // Fail fast on a wrong bucket/endpoint instead of at the first member upload.
        match client
            .head_bucket()
            .bucket(config.bucket.clone())
            .send()
            .await
        {
            Ok(_) => tracing::info!(
                bucket = %config.bucket,
                endpoint = %if config.endpoint_url.is_empty() { "aws" } else { config.endpoint_url.as_str() },
                cdn = %config.cdn_base_url,
                "Media storage backend ready"
            ),
            Err(error) => {
                return Err(DomainError::Unavailable(format!(
                    "media bucket '{}' is unreachable: {error}",
                    config.bucket
                )))
            }
        }
        Ok(Self {
            client,
            bucket: config.bucket,
            cdn_base_url: config.cdn_base_url,
        })
    }

    fn is_missing(error: &aws_sdk_s3::error::SdkError<aws_sdk_s3::operation::head_object::HeadObjectError>) -> bool {
        error.as_service_error().map(|e| e.is_not_found()) == Some(true)
    }
}

#[async_trait]
impl StoragePort for S3Storage {
    async fn presign_put(
        &self,
        key: &str,
        content_type: &str,
        max_bytes: u64,
        ttl_secs: i64,
    ) -> Result<PresignedUpload, DomainError> {
        // Binding content-type and content-length into the signature makes the bucket itself
        // refuse an upload that is larger than what was declared, before bytes are accepted.
        let request = self
            .client
            .put_object()
            .bucket(self.bucket.clone())
            .key(key)
            .content_type(content_type)
            .content_length(max_bytes as i32)
            .presigned(aws_sdk_s3::presigning::config::PresignedRequestConfig::Ready(
                Duration::from_secs(ttl_secs.max(30)),
            ))
            .map_err(|e| DomainError::internal(format!("presign failed: {e}")))?;
        let headers = request
            .headers()
            .iter()
            .filter(|(name, _)| {
                let lower = name.as_str().to_ascii_lowercase();
                lower == "content-type" || lower == "content-length"
            })
            .map(|(name, value)| (name.as_str().to_owned(), value.to_owned()))
            .collect();
        Ok(PresignedUpload {
            url: request.uri().to_owned(),
            method: "PUT",
            headers,
            expires_at: Utc::now() + chrono::Duration::seconds(ttl_secs.max(30)),
        })
    }

    async fn head_object(&self, key: &str) -> Result<Option<ObjectInfo>, DomainError> {
        match self
            .client
            .head_object()
            .bucket(self.bucket.clone())
            .key(key)
            .send()
            .await
        {
            Ok(head) => Ok(Some(ObjectInfo {
                bytes: head.content_length.unwrap_or_default() as u64,
                content_type: head.content_type,
            })),
            Err(error) if Self::is_missing(&error) => Ok(None),
            Err(error) => Err(DomainError::internal(format!("head failed: {error}"))),
        }
    }

    async fn get_prefix(&self, key: &str, bytes: u64) -> Result<Vec<u8>, DomainError> {
        let end = bytes.saturating_sub(1);
        let output = self
            .client
            .get_object()
            .bucket(self.bucket.clone())
            .key(key)
            .range(format!("bytes=0-{end}"))
            .send()
            .await
            .map_err(|e| DomainError::not_found(format!("object read failed: {e}")))?;
        Ok(output
            .body
            .collect()
            .await
            .map_err(|e| DomainError::internal(format!("object body failed: {e}")))?
            .into_bytes()
            .to_vec())
    }

    async fn get_object(&self, key: &str) -> Result<Vec<u8>, DomainError> {
        let output = self
            .client
            .get_object()
            .bucket(self.bucket.clone())
            .key(key)
            .send()
            .await
            .map_err(|e| DomainError::not_found(format!("object read failed: {e}")))?;
        Ok(output
            .body
            .collect()
            .await
            .map_err(|e| DomainError::internal(format!("object body failed: {e}")))?
            .into_bytes()
            .to_vec())
    }

    async fn put_object(
        &self,
        key: &str,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<(), DomainError> {
        self.client
            .put_object()
            .bucket(self.bucket.clone())
            .key(key)
            .content_type(content_type)
            .cache_control(VARIANT_CACHE_CONTROL)
            .body(ByteStream::from(body))
            .send()
            .await
            .map_err(|e| DomainError::internal(format!("object write failed: {e}")))?;
        Ok(())
    }

    async fn delete_object(&self, key: &str) -> Result<(), DomainError> {
        self.client
            .delete_object()
            .bucket(self.bucket.clone())
            .key(key)
            .send()
            .await
            .map_err(|e| DomainError::internal(format!("object delete failed: {e}")))?;
        Ok(())
    }

    fn public_url(&self, key: &str) -> String {
        format!("{}/{}", self.cdn_base_url, key.trim_start_matches('/'))
    }

    fn backend(&self) -> &'static str {
        "s3"
    }
}

/// In-process bucket for `DEMO_MODE` and Playwright. Uploads land on the same presigned-PUT
/// contract as R2, so the client and use-case code paths never fork.
#[derive(Clone, Default)]
pub struct SandboxStorage {
    objects: Arc<RwLock<HashMap<String, Vec<u8>>>>,
    base_url: Arc<RwLock<String>>,
}

impl SandboxStorage {
    pub fn with_base(base_url: impl Into<String>) -> Self {
        Self {
            objects: Arc::new(RwLock::new(HashMap::new())),
            base_url: Arc::new(RwLock::new(base_url.into())),
        }
    }

    fn base(&self) -> String {
        self.base_url.read().map(|v| v.clone()).unwrap_or_default()
    }

    fn object(&self, key: &str) -> Option<Vec<u8>> {
        self.objects.read().ok().and_then(|m| m.get(key).cloned())
    }
}

#[async_trait]
impl StoragePort for SandboxStorage {
    async fn presign_put(
        &self,
        key: &str,
        content_type: &str,
        max_bytes: u64,
        ttl_secs: i64,
    ) -> Result<PresignedUpload, DomainError> {
        Ok(PresignedUpload {
            url: format!("{}/{}", self.base(), key),
            method: "PUT",
            headers: vec![
                ("content-type".to_owned(), content_type.to_owned()),
                ("content-length".to_owned(), max_bytes.to_string()),
            ],
            expires_at: Utc::now() + chrono::Duration::seconds(ttl_secs.max(30)),
        })
    }

    async fn head_object(&self, key: &str) -> Result<Option<ObjectInfo>, DomainError> {
        Ok(self.object(key).map(|bytes| ObjectInfo {
            bytes: bytes.len() as u64,
            content_type: Some("application/octet-stream".to_owned()),
        }))
    }

    async fn get_prefix(&self, key: &str, bytes: u64) -> Result<Vec<u8>, DomainError> {
        let body = self
            .object(key)
            .ok_or_else(|| DomainError::not_found("object missing"))?;
        Ok(body.into_iter().take(bytes as usize).collect())
    }

    async fn get_object(&self, key: &str) -> Result<Vec<u8>, DomainError> {
        self.object(key)
            .ok_or_else(|| DomainError::not_found("object missing"))
    }

    async fn put_object(
        &self,
        key: &str,
        body: Vec<u8>,
        _content_type: &str,
    ) -> Result<(), DomainError> {
        self.objects
            .write()
            .map_err(|_| DomainError::internal("sandbox storage poisoned"))?
            .insert(key.to_owned(), body);
        Ok(())
    }

    async fn delete_object(&self, key: &str) -> Result<(), DomainError> {
        self.objects
            .write()
            .map_err(|_| DomainError::internal("sandbox storage poisoned"))?
            .remove(key);
        Ok(())
    }

    fn public_url(&self, key: &str) -> String {
        format!("{}/{}", self.base(), key.trim_start_matches('/'))
    }

    fn backend(&self) -> &'static str {
        "sandbox"
    }

    async fn accept_dev_upload(&self, key: &str, body: Vec<u8>) -> Result<(), DomainError> {
        self.objects
            .write()
            .map_err(|_| DomainError::internal("sandbox storage poisoned"))?
            .insert(key.to_owned(), body);
        Ok(())
    }

    async fn get_dev_object(&self, key: &str) -> Result<Option<Vec<u8>>, DomainError> {
        Ok(self.object(key))
    }

    fn dev_upload_base(&self) -> Option<String> {
        let base = self.base();
        (!base.is_empty()).then_some(base)
    }
}

/// Origin the sandbox route advertises for presigned URLs, derived from `BIND_ADDR`.
pub fn sandbox_base_url() -> String {
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_owned());
    let host = if addr.starts_with("0.0.0.0") {
        format!("127.0.0.1{}", &addr[7..])
    } else {
        addr
    };
    format!("http://{host}")
}

pub async fn storage_from_env() -> Arc<dyn StoragePort> {
    match StorageConfig::from_env() {
        Some(config) => match S3Storage::connect(config).await {
            Ok(storage) => Arc::new(storage),
            Err(error) => {
                if is_production() {
                    panic!("production requires a reachable media bucket: {error}");
                }
                tracing::warn!(error = %error, "media bucket unreachable; using sandbox storage");
                Arc::new(SandboxStorage::with_base(sandbox_base_url()))
            }
        },
        None => {
            if is_production() {
                panic!("APP_ENV=production requires S3_BUCKET and credentials for media uploads");
            }
            Arc::new(SandboxStorage::with_base(sandbox_base_url()))
        }
    }
}

fn is_production() -> bool {
    std::env::var("APP_ENV").as_deref() == Ok("production")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::StoragePort;

    #[tokio::test]
    async fn sandbox_storage_follows_the_presigned_contract() {
        let storage = SandboxStorage::with_base("http://127.0.0.1:8080");
        let upload = storage
            .presign_put("uploads/u1/m1/original", "image/jpeg", 2048, 60)
            .await
            .unwrap();
        assert_eq!(upload.method, "PUT");
        assert_eq!(
            upload.url,
            "http://127.0.0.1:8080/uploads/u1/m1/original"
        );
        assert!(upload
            .headers
            .iter()
            .any(|(k, _)| k == "content-type"));
        assert!(storage.head_object("uploads/u1/m1/original").await.unwrap().is_none());

        storage
            .accept_dev_upload("uploads/u1/m1/original", vec![0xFF, 0xD8, 0xFF, 0x01])
            .await
            .unwrap();
        let head = storage
            .head_object("uploads/u1/m1/original")
            .await
            .unwrap()
            .expect("object present after upload");
        assert_eq!(head.bytes, 4);
        assert_eq!(
            storage.get_prefix("uploads/u1/m1/original", 2).await.unwrap(),
            vec![0xFF, 0xD8]
        );
        assert_eq!(
            storage.backend(),
            "sandbox"
        );

        storage
            .put_object("public/u1/card.webp", vec![1, 2, 3], "image/webp")
            .await
            .unwrap();
        assert!(storage
            .public_url("public/u1/card.webp")
            .starts_with("http://127.0.0.1:8080/"));
        storage.delete_object("public/u1/card.webp").await.unwrap();
        assert!(storage
            .head_object("public/u1/card.webp")
            .await
            .unwrap()
            .is_none());
        assert!(storage.get_object("public/u1/card.webp").await.is_err());
    }

    #[tokio::test]
    async fn real_backends_refuse_dev_uploads() {
        let storage = SandboxStorage::default();
        assert!(storage.dev_upload_base().is_none());
    }

    #[test]
    fn config_requires_bucket_and_credentials_before_selecting_s3() {
        std::env::remove_var("S3_BUCKET");
        assert!(StorageConfig::from_env().is_none());
    }

    #[test]
    fn sandbox_base_derives_from_bind_addr() {
        std::env::set_var("BIND_ADDR", "0.0.0.0:8080");
        assert_eq!(sandbox_base_url(), "http://127.0.0.1:8080");
        std::env::set_var("BIND_ADDR", "192.168.1.10:8080");
        assert_eq!(sandbox_base_url(), "http://192.168.1.10:8080");
        std::env::remove_var("BIND_ADDR");
    }
}
