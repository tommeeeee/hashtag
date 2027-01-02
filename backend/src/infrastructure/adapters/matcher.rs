//! Matching port adapter delegating to vector/hybrid search.
use super::RedisAdapter;
use crate::{
    application::ports::{MatchResult, Matcher},
    domain::{
        entities::{Profile, PromptCriteria},
        error::{AppError, ErrorKind},
    },
    infrastructure::{matching, store::Store},
};
use async_trait::async_trait;
use sha2::{Digest, Sha256};

pub struct ProviderMatcher {
    pub store: Store,
}
#[async_trait]
impl Matcher for ProviderMatcher {
    async fn index_profile(&self, profile: &Profile) -> Result<(), AppError> {
        let current_source = profile.searchable_content();
        let mut hasher = Sha256::new();
        hasher.update(current_source.as_bytes());
        let current_fingerprint = format!("{:x}", hasher.finalize());

        // Cost Bomb #3 Fix: Check if existing stored embedding has matching source or fingerprint
        if let Ok(Some(emb_record)) = self.store.get("embedding", &profile.id).await {
            let old_source = emb_record.get("source").and_then(|s| s.as_str());
            let old_fp = emb_record
                .get("profile_fingerprint")
                .and_then(|s| s.as_str());
            if old_source == Some(&current_source) || old_fp == Some(&current_fingerprint) {
                tracing::info!(profile_id = %profile.id, "ProviderMatcher: profile fingerprint matches existing embedding; skipping re-embedding");
                return Ok(());
            }
        }

        matching::index_profile(&self.store, profile)
            .await
            .map_err(|e| {
                tracing::warn!(error=%e,"profile indexing failed");
                AppError(
                    ErrorKind::Unavailable,
                    "Profile indexing provider unavailable; profile was not saved".into(),
                )
            })
    }
    async fn search(&self, prompt: &str, user_id: &str) -> Result<Vec<MatchResult>, AppError> {
        let cache = RedisAdapter::get_shared();
        let normalized = crate::application::services::support::normalize_query_prompt(prompt);
        let cache_key = crate::application::services::support::compute_search_cache_key(
            user_id,
            &normalized,
            None,
        );

        if let Some(cached) = cache.get_search_results(&cache_key).await {
            tracing::info!(user_id, "ProviderMatcher: search cache hit");
            return Ok(cached);
        }

        let results = matching::search_store(prompt, user_id, &self.store)
            .await
            .map_err(|e| {
                tracing::warn!(error=%e,"matching failed");
                AppError(
                    ErrorKind::Unavailable,
                    "Matching provider unavailable".into(),
                )
            })?;

        let _ = cache.set_search_results(&cache_key, &results, 900).await;
        Ok(results)
    }
    async fn invalidate_user_search_cache(&self, user_id: &str) -> Result<(), AppError> {
        RedisAdapter::get_shared()
            .invalidate_search_results_for_user(user_id)
            .await
            .map_err(|error| AppError(ErrorKind::Internal, error.to_string()))
    }
    async fn invalidate_all_search_cache(&self) -> Result<(), AppError> {
        RedisAdapter::get_shared()
            .invalidate_all_search_results()
            .await
            .map_err(|error| AppError(ErrorKind::Internal, error.to_string()))
    }
    async fn search_with_criteria(
        &self,
        prompt: &str,
        criteria: &PromptCriteria,
        user_id: &str,
    ) -> Result<Vec<MatchResult>, AppError> {
        let cache = RedisAdapter::get_shared();
        let normalized = crate::application::services::support::normalize_query_prompt(prompt);
        let cache_key = crate::application::services::support::compute_search_cache_key(
            user_id,
            &normalized,
            Some(criteria),
        );

        if let Some(cached) = cache.get_search_results(&cache_key).await {
            tracing::info!(user_id, "ProviderMatcher: search_with_criteria cache hit");
            return Ok(cached);
        }

        let results = self.search(prompt, user_id).await?;
        let _ = cache.set_search_results(&cache_key, &results, 900).await;
        Ok(results)
    }
}
