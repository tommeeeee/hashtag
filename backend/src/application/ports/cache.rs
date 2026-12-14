use crate::domain::error::DomainError;
use async_trait::async_trait;

use super::matching::MatchResult;

/// Port for per-user request throttling shared across all API replicas.
#[async_trait]
pub trait RateLimiterPort: Send + Sync {
    /// Fixed-window counter. Returns `(allowed, retry_after_secs)`.
    async fn check(
        &self,
        key: &str,
        window_secs: u64,
        max_requests: i64,
    ) -> Result<(bool, u64), DomainError>;
}

/// Port for caching query embeddings and search results (TTL 10–30 minutes).
#[async_trait]
pub trait QueryCachePort: Send + Sync {
    async fn get_query_embedding(&self, normalized_prompt: &str) -> Option<Vec<f32>>;
    async fn set_query_embedding(
        &self,
        normalized_prompt: &str,
        embedding: &[f32],
        ttl_secs: u64,
    ) -> Result<(), DomainError>;
    async fn get_search_results(&self, cache_key: &str) -> Option<Vec<MatchResult>>;
    async fn set_search_results(
        &self,
        cache_key: &str,
        results: &[MatchResult],
        ttl_secs: u64,
    ) -> Result<(), DomainError>;
}
