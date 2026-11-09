//! In-process sandbox storage adapter for DEMO_MODE and deterministic E2E tests.
use crate::application::ports::{ObjectInfo, PresignedUpload, StoragePort};
use crate::domain::error::DomainError;
use crate::infrastructure::sigv4::encode_key;
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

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
