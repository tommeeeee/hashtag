//! Object storage adapters: Cloudflare R2 / MinIO / AWS S3 through one SigV4 client, plus an
//! in-process sandbox backend for demo mode and Playwright runs.
//!
//! The bucket is never public. Only variant keys written by the transform worker are exposed,
//! through `MEDIA_CDN_BASE_URL`; originals live under `uploads/`, are validated by reading their
//! magic bytes back, and are deleted once derivatives exist — so the EXIF/GPS-bearing file never
//! reaches an edge cache.

use super::sigv4::{
    self, amz_timestamp, encode_key, percent_encode, presigned_url, signed_request_headers,
    SigningContext,
};
use crate::application::ports::{ObjectInfo, PresignedUpload, StoragePort};
use crate::domain::error::DomainError;
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Immutable, one-year edge cache: variant keys are UUIDs and are never overwritten.
const VARIANT_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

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

pub struct S3Storage {
    http: reqwest::Client,
    endpoint: String,
    host: String,
    bucket: String,
    cdn_base_url: String,
    context: SigningContext,
}

impl S3Storage {
    pub async fn connect(config: StorageConfig) -> Result<Self, DomainError> {
        let (scheme, host) =
            sigv4::split_endpoint(&config.endpoint_url).map_err(DomainError::invalid)?;
        let _ = scheme;
        let storage = Self {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(60))
                .build()
                .map_err(|e| DomainError::internal(format!("http client: {e}")))?,
            endpoint: config.endpoint_url.clone(),
            host,
            bucket: config.bucket.clone(),
            cdn_base_url: config.cdn_base_url.clone(),
            context: SigningContext::new(&config.access_key, &config.secret_key, &config.region),
        };
        // Fail at boot rather than at the first member upload if the bucket or keys are wrong.
        let response = storage
            .send(
                "HEAD",
                &format!("/{}", percent_encode(&config.bucket, false)),
                &[],
                &[],
                Vec::new(),
            )
            .await;
        match response {
            Ok(response) if response.status().is_success() => {
                tracing::info!(
                    bucket = %config.bucket,
                    endpoint = %config.endpoint_url,
                    cdn = %config.cdn_base_url,
                    "Media storage backend ready"
                );
                Ok(storage)
            }
            Ok(response) => Err(DomainError::Unavailable(format!(
                "media bucket '{}' rejected by {}: HTTP {}",
                config.bucket,
                config.endpoint_url,
                response.status()
            ))),
            Err(error) => Err(DomainError::Unavailable(format!(
                "media bucket '{}' unreachable at {}: {error}",
                config.bucket, config.endpoint_url
            ))),
        }
    }

    fn path(&self, key: &str) -> String {
        format!(
            "/{}{}",
            percent_encode(&self.bucket, false),
            encode_key(key)
        )
    }

    async fn send(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
        extra_headers: &[(&str, String)],
        body: Vec<u8>,
    ) -> Result<reqwest::Response, DomainError> {
        let timestamp = amz_timestamp();
        let mut headers = signed_request_headers(
            method,
            &self.host,
            path,
            query,
            extra_headers,
            &body,
            &self.context,
            &timestamp,
        );
        headers.extend(
            extra_headers
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone())),
        );
        let mut request = self.http.request(
            reqwest::Method::from_bytes(method.as_bytes())
                .map_err(|e| DomainError::internal(format!("bad method: {e}")))?,
            format!("{}{}", self.endpoint, path),
        );
        for (name, value) in headers {
            request = request.header(name, value);
        }

        if !query.is_empty() {
            request = request.query(query);
        }
        if !body.is_empty() {
            request = request.body(body);
        }
        request
            .send()
            .await
            .map_err(|e| DomainError::Unavailable(format!("bucket request failed: {e}")))
    }
}

#[async_trait]
impl StoragePort for S3Storage {
    async fn presign_put(
        &self,
        key: &str,
        content_type: &str,
        _max_bytes: u64,
        ttl_secs: i64,
    ) -> Result<PresignedUpload, DomainError> {
        let ttl = ttl_secs.clamp(30, 604_800);
        let timestamp = amz_timestamp();
        // Only `host` is signed: the browser and the native client can send the body without
        // echoing signed headers. Size and format are still enforced server-side at finalize.
        let url = presigned_url(
            "PUT",
            &self.endpoint,
            &self.host,
            &self.path(key),
            &self.context,
            &timestamp,
            ttl,
        );
        Ok(PresignedUpload {
            url,
            method: "PUT",
            headers: vec![("content-type".to_owned(), content_type.to_owned())],
            expires_at: Utc::now() + chrono::Duration::seconds(i64::from(ttl)),
        })
    }

    async fn head_object(&self, key: &str) -> Result<Option<ObjectInfo>, DomainError> {
        let response = self
            .send("HEAD", &self.path(key), &[], &[], Vec::new())
            .await?;
        match response.status().as_u16() {
            404 => Ok(None),
            status if (200..300).contains(&status) => Ok(Some(ObjectInfo {
                bytes: response
                    .headers()
                    .get(reqwest::header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or_default(),
                content_type: response
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned),
            })),
            status => Err(DomainError::Internal(format!("head failed: HTTP {status}"))),
        }
    }

    async fn get_prefix(&self, key: &str, bytes: u64) -> Result<Vec<u8>, DomainError> {
        let end = bytes.saturating_sub(1);
        let range = format!("bytes=0-{end}");
        let response = self
            .send(
                "GET",
                &self.path(key),
                &[],
                &[("range", range.clone())],
                Vec::new(),
            )
            .await?;
        if !response.status().is_success() {
            return Err(DomainError::NotFound(format!(
                "object read failed: HTTP {}",
                response.status()
            )));
        }
        read_bounded(response, bytes).await
    }

    async fn get_object(&self, key: &str, max_bytes: u64) -> Result<Vec<u8>, DomainError> {
        let response = self
            .send("GET", &self.path(key), &[], &[], Vec::new())
            .await?;
        if !response.status().is_success() {
            return Err(DomainError::NotFound(format!(
                "object read failed: HTTP {}",
                response.status()
            )));
        }
        read_bounded(response, max_bytes).await
    }

    async fn put_object(
        &self,
        key: &str,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<(), DomainError> {
        let response = self
            .send(
                "PUT",
                &self.path(key),
                &[],
                &[
                    ("content-type", content_type.to_owned()),
                    ("cache-control", VARIANT_CACHE_CONTROL.to_owned()),
                ],
                body,
            )
            .await?;
        if !response.status().is_success() {
            return Err(DomainError::Internal(format!(
                "object write failed: HTTP {}",
                response.status()
            )));
        }
        Ok(())
    }

    async fn delete_object(&self, key: &str) -> Result<(), DomainError> {
        // S3 deletes are idempotent: a missing key still answers 204.
        let response = self
            .send("DELETE", &self.path(key), &[], &[], Vec::new())
            .await?;
        if !response.status().is_success() {
            return Err(DomainError::Unavailable(format!(
                "object delete failed: HTTP {}",
                response.status()
            )));
        }
        Ok(())
    }

    fn public_url(&self, key: &str) -> String {
        format!(
            "{}/{}",
            self.cdn_base_url,
            encode_key(key).trim_start_matches('/')
        )
    }

    fn backend(&self) -> &'static str {
        "s3"
    }
}

async fn read_bounded(mut response: reqwest::Response, limit: u64) -> Result<Vec<u8>, DomainError> {
    if response.content_length().is_some_and(|n| n > limit) {
        return Err(DomainError::Invalid(
            "object exceeds photo size limit".into(),
        ));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(read_error)? {
        if body.len() as u64 + chunk.len() as u64 > limit {
            return Err(DomainError::Invalid(
                "object exceeds photo size limit".into(),
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn read_error(error: reqwest::Error) -> DomainError {
    DomainError::Internal(format!("object body failed: {error}"))
}

/// In-process bucket for `DEMO_MODE` and Playwright. Presigned PUT, HEAD and range reads follow
/// the same contract as R2, so neither the client nor the use cases branch per environment.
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
        self.base_url
            .read()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    fn object(&self, key: &str) -> Option<Vec<u8>> {
        self.objects
            .read()
            .ok()
            .and_then(|map| map.get(key).cloned())
    }

    fn store(&self, key: &str, body: Vec<u8>) -> Result<(), DomainError> {
        self.objects
            .write()
            .map_err(|_| DomainError::Internal("sandbox storage poisoned".into()))?
            .insert(key.to_owned(), body);
        Ok(())
    }
}

#[async_trait]
impl StoragePort for SandboxStorage {
    async fn presign_put(
        &self,
        key: &str,
        content_type: &str,
        _max_bytes: u64,
        ttl_secs: i64,
    ) -> Result<PresignedUpload, DomainError> {
        let ttl = ttl_secs.clamp(30, 604_800);
        Ok(PresignedUpload {
            url: format!(
                "{}/v1/media-sandbox/{}?expires={ttl}",
                self.base(),
                encode_key(key).trim_start_matches('/')
            ),
            method: "PUT",
            headers: vec![("content-type".to_owned(), content_type.to_owned())],
            expires_at: Utc::now() + chrono::Duration::seconds(i64::from(ttl)),
        })
    }

    async fn head_object(&self, key: &str) -> Result<Option<ObjectInfo>, DomainError> {
        Ok(self.object(key).map(|bytes| ObjectInfo {
            bytes: bytes.len() as u64,
            content_type: None,
        }))
    }

    async fn get_prefix(&self, key: &str, bytes: u64) -> Result<Vec<u8>, DomainError> {
        Ok(self
            .object(key)
            .ok_or_else(|| DomainError::NotFound("object missing".into()))?
            .into_iter()
            .take(bytes as usize)
            .collect())
    }

    async fn get_object(&self, key: &str, max_bytes: u64) -> Result<Vec<u8>, DomainError> {
        let body = self
            .object(key)
            .ok_or_else(|| DomainError::NotFound("object missing".into()))?;
        if body.len() as u64 > max_bytes {
            return Err(DomainError::Invalid(
                "object exceeds photo size limit".into(),
            ));
        }
        Ok(body)
    }

    async fn put_object(
        &self,
        key: &str,
        body: Vec<u8>,
        _content_type: &str,
    ) -> Result<(), DomainError> {
        self.store(key, body)
    }

    async fn delete_object(&self, key: &str) -> Result<(), DomainError> {
        self.objects
            .write()
            .map_err(|_| DomainError::Internal("sandbox storage poisoned".into()))?
            .remove(key);
        Ok(())
    }

    fn public_url(&self, key: &str) -> String {
        format!(
            "{}/v1/media-sandbox/{}",
            self.base(),
            encode_key(key).trim_start_matches('/')
        )
    }

    fn backend(&self) -> &'static str {
        "sandbox"
    }

    async fn accept_dev_upload(&self, key: &str, body: Vec<u8>) -> Result<(), DomainError> {
        self.store(key, body)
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
    base_from_bind(&std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_owned()))
}

fn base_from_bind(addr: &str) -> String {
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
        assert!(upload
            .url
            .starts_with("http://127.0.0.1:8080/v1/media-sandbox/uploads/u1/m1/original"));
        assert_eq!(
            upload.headers[0],
            ("content-type".to_owned(), "image/jpeg".to_owned())
        );
        assert!(storage
            .head_object("uploads/u1/m1/original")
            .await
            .unwrap()
            .is_none());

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
            storage
                .get_prefix("uploads/u1/m1/original", 2)
                .await
                .unwrap(),
            vec![0xFF, 0xD8]
        );
        assert_eq!(storage.backend(), "sandbox");

        storage
            .put_object("public/u1/m1/card.jpeg", vec![1, 2, 3], "image/jpeg")
            .await
            .unwrap();
        assert!(storage
            .public_url("public/u1/m1/card.jpeg")
            .starts_with("http://127.0.0.1:8080/v1/media-sandbox/public/u1/m1/card.jpeg"));
        assert_eq!(
            storage
                .get_dev_object("public/u1/m1/card.jpeg")
                .await
                .unwrap()
                .unwrap(),
            vec![1, 2, 3]
        );
        storage
            .delete_object("public/u1/m1/card.jpeg")
            .await
            .unwrap();
        assert!(storage
            .head_object("public/u1/m1/card.jpeg")
            .await
            .unwrap()
            .is_none());
        assert!(storage
            .get_object("public/u1/m1/card.jpeg", 1024)
            .await
            .is_err());
        assert!(storage.dev_upload_base().unwrap().ends_with(":8080"));
    }

    #[tokio::test]
    async fn unconfigured_sandbox_has_no_dev_route_base() {
        let storage = SandboxStorage::default();
        assert!(storage.dev_upload_base().is_none());
    }

    #[test]
    fn s3_config_needs_credentials_and_defaults_to_the_bucket_path_origin() {
        let empty = |_: &str| None;
        assert!(StorageConfig::from_lookup(empty).is_none());

        let bucket_only = |key: &str| (key == "S3_BUCKET").then(|| "hastag-media".to_owned());
        assert!(
            StorageConfig::from_lookup(bucket_only).is_none(),
            "a bucket without keys must not select S3"
        );

        let minio = |key: &str| match key {
            "S3_BUCKET" => Some("hastag-media".to_owned()),
            "S3_ACCESS_KEY_ID" => Some("ak".to_owned()),
            "S3_SECRET_ACCESS_KEY" => Some("sk".to_owned()),
            "S3_ENDPOINT_URL" => Some("http://127.0.0.1:9000/".to_owned()),
            _ => None,
        };
        let config = StorageConfig::from_lookup(minio).expect("configured");
        assert_eq!(config.endpoint_url, "http://127.0.0.1:9000");
        assert_eq!(config.cdn_base_url, "http://127.0.0.1:9000/hastag-media");
        assert_eq!(config.region, "auto");
        assert_eq!(config.bucket, "hastag-media");

        let r2 = |key: &str| match key {
            "S3_BUCKET" => Some("hastag".to_owned()),
            "S3_ACCESS_KEY_ID" => Some("ak".to_owned()),
            "S3_SECRET_ACCESS_KEY" => Some("sk".to_owned()),
            "S3_ENDPOINT_URL" => Some("https://acct.r2.cloudflarestorage.com".to_owned()),
            "S3_REGION" => Some("auto".to_owned()),
            "MEDIA_CDN_BASE_URL" => Some("https://cdn.test/".to_owned()),
            _ => None,
        };
        let configured = StorageConfig::from_lookup(r2).unwrap();
        assert_eq!(configured.cdn_base_url, "https://cdn.test");
        assert_eq!(configured.region, "auto");
    }

    #[test]
    fn sandbox_base_derives_from_bind_addr() {
        assert_eq!(base_from_bind("0.0.0.0:8080"), "http://127.0.0.1:8080");
        assert_eq!(
            base_from_bind("192.168.1.10:8080"),
            "http://192.168.1.10:8080"
        );
        assert_eq!(base_from_bind("[::]:8080"), "http://[::]:8080");
    }

    #[tokio::test]
    async fn unreachable_bucket_fails_fast_in_a_visible_way() {
        // Port 1 is never listening, so this exercises the boot-time guard path.
        let storage = S3Storage::connect(StorageConfig {
            endpoint_url: "http://127.0.0.1:1".to_owned(),
            region: "auto".to_owned(),
            bucket: "hastag-media".to_owned(),
            access_key: "ak".to_owned(),
            secret_key: "sk".to_owned(),
            cdn_base_url: "http://cdn.test".to_owned(),
        })
        .await;
        let error = storage.err().expect("connect must fail");
        assert!(matches!(error, DomainError::Unavailable(_)));
        assert!(error.to_string().contains("hastag-media"));
    }

    #[tokio::test]
    async fn presigned_put_is_short_but_bounded() {
        let storage = S3Storage {
            http: reqwest::Client::new(),
            endpoint: "https://acct.r2.cloudflarestorage.com".to_owned(),
            host: "acct.r2.cloudflarestorage.com".to_owned(),
            bucket: "hastag-media".to_owned(),
            cdn_base_url: "https://cdn.test".to_owned(),
            context: SigningContext::new("ak", "sk", "auto"),
        };
        let upload = storage
            .presign_put("uploads/u/m/original", "image/jpeg", 10, 1)
            .await
            .unwrap();
        assert!(upload.url.contains("X-Amz-Expires=30"));
        assert!(upload.url.contains("X-Amz-Signature="));
        assert!(!upload.url.contains("sk"));
        let long = storage
            .presign_put("uploads/u/m/original", "image/jpeg", 10, 9_999_999)
            .await
            .unwrap();
        assert!(long.url.contains("X-Amz-Expires=604800"));
        assert_eq!(
            storage.public_url("public/u/m/card.jpeg"),
            "https://cdn.test/public/u/m/card.jpeg"
        );
        assert_eq!(storage.backend(), "s3");
    }
}
