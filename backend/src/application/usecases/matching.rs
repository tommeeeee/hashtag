//! Matching use cases: prompt search and the legacy v1 match endpoint.

use super::super::ports::MatchResult;
use super::super::services::{
    support::{
        compute_search_cache_key, extract_prompt_criteria, normalize_query_prompt,
        retry_matching_invalidation, user,
    },
    AppResult, ServiceError, Services,
};
use crate::domain::{entities::PromptCriteria, error::DomainError};
use serde::Deserialize;
use serde_json::json;

/// Orchestrate prompt matching ensuring hard criteria filtering before vector similarity ranking.
#[tracing::instrument(
    skip(service, prompt, criteria),
    fields(user_id, prompt_chars = prompt.chars().count())
)]
pub async fn prompt_match(
    service: &Services,
    user_id: &str,
    prompt: &str,
    criteria: Option<&PromptCriteria>,
) -> Result<Vec<MatchResult>, ServiceError> {
    let store = service.repository.as_ref();
    if prompt.trim().is_empty() || prompt.len() > 2000 {
        return Err(DomainError::invalid("Prompt must contain 1–2000 bytes"));
    }
    if store
        .get("profile", user_id)
        .await
        .map_err(DomainError::from)?
        .is_none()
    {
        return Err(DomainError::invalid(
            "Complete your profile before matching",
        ));
    }
    retry_matching_invalidation(
        store,
        service.query_cache.as_deref(),
        service
            .persona
            .as_ref()
            .map(|persona| persona.history.as_ref()),
        user_id,
    )
    .await?;

    let parsed_criteria = match criteria {
        Some(c) => c.clone(),
        None => extract_prompt_criteria(prompt),
    };

    let normalized = normalize_query_prompt(prompt);
    let cache_key = compute_search_cache_key(user_id, &normalized, Some(&parsed_criteria));

    // 1. Check search results cache (TTL 10–30 minutes)
    if let Some(ref cache) = service.query_cache {
        if let Some(cached) = cache.get_search_results(&cache_key).await {
            tracing::info!(
                user_id,
                prompt_chars = normalized.chars().count(),
                "Service search cache hit: returning cached matches"
            );
            return Ok(cached);
        }
    }

    let result = tokio::time::timeout(
        std::time::Duration::from_secs(40),
        service
            .matcher
            .search_with_criteria(prompt, &parsed_criteria, user_id),
    )
    .await
    .map_err(|_| DomainError::Timeout("Matching provider timed out".into()))?
    .map_err(DomainError::from)?;

    // 2. Cache search results (TTL 15 min / 900s)
    if let Some(ref cache) = service.query_cache {
        let _ = cache.set_search_results(&cache_key, &result, 900).await;
    }

    tracing::info!(results = result.len(), "Prompt matching completed");
    Ok(result)
}

#[derive(Deserialize)]
pub struct Prompt {
    pub prompt: String,
}

#[tracing::instrument(skip(service, token, input), fields(user_id = tracing::field::Empty))]
pub async fn matches(service: &Services, token: Option<&str>, input: Prompt) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let results = prompt_match(service, &uid, &input.prompt, None).await?;
    Ok(json!({"matches": results}))
}
