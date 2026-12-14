use crate::domain::{
    entities::{Candidate, Profile, PromptCriteria},
    error::AppError,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchResult {
    pub profile: Candidate,
    pub score: f64,
    pub reason: String,
}

#[async_trait]
pub trait Matcher: Send + Sync {
    async fn index_profile(&self, profile: &Profile) -> Result<(), AppError>;
    async fn search(&self, prompt: &str, user_id: &str) -> Result<Vec<MatchResult>, AppError>;
    async fn search_with_criteria(
        &self,
        prompt: &str,
        _criteria: &PromptCriteria,
        user_id: &str,
    ) -> Result<Vec<MatchResult>, AppError> {
        self.search(prompt, user_id).await
    }
}
