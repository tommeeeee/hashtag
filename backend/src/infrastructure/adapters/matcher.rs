//! Matching port adapter delegating to vector/hybrid search.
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
        matching::search_store(prompt, user_id, &self.store)
            .await
            .map_err(|e| {
                tracing::warn!(error=%e,"matching failed");
                AppError(
                    ErrorKind::Unavailable,
                    "Matching provider unavailable".into(),
                )
            })
    }
    async fn search_with_criteria(
        &self,
        prompt: &str,
        _criteria: &PromptCriteria,
        user_id: &str,
    ) -> Result<Vec<MatchResult>, AppError> {
        let results = self.search(prompt, user_id).await?;
        Ok(results)
    }
}
