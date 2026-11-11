//! Persona service contracts and container for the two-prompt flow.

use super::super::ports::{EventBusPort, MatchHistoryPort, MediaStorePort, Repository};
use crate::domain::{error::AppError, persona::Persona};
use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;

#[async_trait]
pub trait PersonaAI: Send + Sync {
    async fn extract(&self, self_prompt: &str, partner_prompt: &str) -> Result<Persona, AppError>;
    async fn embeddings(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, AppError>;
    fn mode(&self) -> &str;
    fn embedding_model(&self) -> &str {
        "unknown"
    }
    async fn chat_complete(
        &self,
        _system: &str,
        _user_message: &str,
        _history: &[Value],
    ) -> Result<String, AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Unavailable,
            "Chat completion not implemented".into(),
        ))
    }
}

#[async_trait]
pub trait PersonaIndex: Send + Sync {
    async fn publish(
        &self,
        owner: &str,
        record: &Value,
        self_vector: &[f32],
        preference_vector: &[f32],
    ) -> Result<(), AppError>;
    async fn get(&self, owner: &str) -> Result<Option<Value>, AppError>;
    async fn retrieve(
        &self,
        owner: &str,
        self_vector: &[f32],
        preference_vector: &[f32],
        exclude: &[String],
    ) -> Result<Vec<(String, Value)>, AppError>;
}

pub struct PersonaServices {
    pub repository: Arc<dyn Repository>,
    pub ai: Arc<dyn PersonaAI>,
    pub index: Arc<dyn PersonaIndex>,
    pub history: Arc<dyn MatchHistoryPort>,
    pub event_bus: Arc<dyn EventBusPort>,
    pub media: Option<Arc<dyn MediaStorePort>>,
}
