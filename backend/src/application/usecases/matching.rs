//! Matching use cases: prompt search and the legacy v1 match endpoint.

use super::super::ports::MatchResult;
use super::super::services::{support::user, AppResult, ServiceError, Services};
use crate::domain::{entities::PromptCriteria, error::DomainError};
use serde::Deserialize;
use serde_json::json;

/// Legacy profile/embedding matching cannot provide chart-first recommendations.
pub async fn prompt_match(
    _service: &Services,
    _user_id: &str,
    _prompt: &str,
    _criteria: Option<&PromptCriteria>,
) -> Result<Vec<MatchResult>, ServiceError> {
    Err(DomainError::Unavailable(
        "The legacy profile/embedding matching path is disabled; use /v2/matches for chart-first matching."
            .into(),
    ))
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
