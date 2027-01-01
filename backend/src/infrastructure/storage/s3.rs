//! S3 / Cloudflare R2 / MinIO object storage adapter via SigV4.
use super::{StorageConfig, VARIANT_CACHE_CONTROL};
use crate::application::ports::{ObjectInfo, PresignedUpload, StoragePort};
use crate::domain::error::DomainError;
use crate::infrastructure::sigv4::{
    self, amz_timestamp, encode_key, percent_encode, presigned_url, signed_request_headers,
    SigningContext, UNSIGNED_PAYLOAD,
};
use async_trait::async_trait;
use chrono::Utc;

pub struct S3Storage {
    pub(super) http: reqwest::Client,
    pub(super) endpoint: String,
    pub(super) host: String,
    pub(super) bucket: String,
    pub(super) cdn_base_url: String,
    pub(super) context: SigningContext,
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

    #[tracing::instrument(
        skip(self, query, extra_headers, body),
        fields(method, path, bucket = %self.bucket, bytes = body.len())
    )]
    async fn send(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
        extra_headers: &[(&str, String)],
        body: Vec<u8>,
    ) -> Result<reqwest::Response, DomainError> {
        let started = std::time::Instant::now();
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
        let response = request.send().await;
        let latency_ms = started.elapsed().as_millis() as u64;
        match &response {
            Ok(response) => {
                tracing::debug!(
                    status = response.status().as_u16(),
                    latency_ms,
                    "Storage request completed"
                );
            }
            Err(error) => {
                tracing::warn!(%error, latency_ms, "Storage request failed");
            }
        }
        response.map_err(|e| DomainError::Unavailable(format!("bucket request failed: {e}")))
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
        // `host` and `x-amz-content-sha256` are signed. R2 requires the content-sha256
        // header on every PUT, so hand it back for the client to echo unchanged; the body
        // itself stays unsigned. Size and format are still enforced server-side at finalize.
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
            headers: vec![
                ("content-type".to_owned(), content_type.to_owned()),
                (
                    "x-amz-content-sha256".to_owned(),
                    UNSIGNED_PAYLOAD.to_owned(),
                ),
            ],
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
