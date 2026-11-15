//! Persona service contracts and container for the two-prompt flow.

use super::super::ports::{EventBusPort, MatchHistoryPort, MediaStorePort, Repository};
use crate::domain::{
    error::AppError,
    persona::{text_key, HybridMatcher, LexicalMatcher, Persona, SemanticMatcher},
};
use async_trait::async_trait;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::Arc;

#[async_trait]
pub trait PersonaAI: Send + Sync {
    async fn extract(&self, self_prompt: &str, partner_prompt: &str) -> Result<Persona, AppError>;
    async fn embeddings(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, AppError>;
    fn mode(&self) -> &str;
    fn embedding_model(&self) -> &str {
        "unknown"
    }
    /// Dense-backed grounding oracle for persona validation. Embeds every trait
    /// and preference value/evidence so cross-language pairs ("baking" vs
    /// "ชอบทำขนม") are matched semantically instead of by a hardcoded alias list.
    /// Falls back to the pure lexical matcher when embeddings are unavailable.
    async fn grounding_matcher(&self, persona: &Persona) -> Box<dyn SemanticMatcher> {
        let mut texts: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut add = |t: &str| {
            let k = text_key(t);
            if !k.is_empty() && seen.insert(k) {
                texts.push(t.to_string());
            }
        };
        for t in &persona.self_profile.traits {
            add(&t.value);
            add(&t.evidence);
        }
        for c in &persona.partner_preferences.criteria {
            add(&c.value);
            add(&c.evidence);
        }
        for a in &persona.partner_preferences.discovered_attributes {
            add(&a.value);
            add(&a.evidence);
        }
        if texts.is_empty() {
            return Box::new(LexicalMatcher);
        }
        match self.embeddings(&texts).await {
            Ok(vectors) if vectors.len() == texts.len() => {
                let map = texts
                    .iter()
                    .cloned()
                    .zip(vectors)
                    .map(|(t, v)| (text_key(&t), v))
                    .collect();
                Box::new(HybridMatcher::new(map, 1.0))
            }
            _ => Box::new(LexicalMatcher),
        }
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

/// Structured filters only; semantic eligibility is still verified by the scorer.
#[derive(Clone, Debug)]
pub struct PersonaRetrieval {
    pub required_gender: Option<String>,
    pub min_age: Option<u32>,
    pub max_age: Option<u32>,
    pub per_direction_limit: usize,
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
        options: &PersonaRetrieval,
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
