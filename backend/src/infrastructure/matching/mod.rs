//! Provider-backed embedding retrieval followed by grounded, ID-constrained RAG.
//! DEMO_MODE=true is deliberately explicit: production never silently falls back.
use serde::{Deserialize, Serialize};

pub(super) const MAX_CANDIDATES: usize = 5000;
pub(super) const MAX_RESULTS: usize = 12;
pub(super) const DEMO_DIM: usize = 1536;

pub use crate::application::ports::MatchResult;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmbeddingRecord {
    pub profile_id: String,
    pub model: String,
    pub source: String,
    pub vector: Vec<f32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Filters {
    pub country: Option<String>,
    pub gender: Option<String>,
    pub min_age: Option<u32>,
    pub max_age: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct PromptCriteria {
    pub country: Option<String>,
    pub gender: Option<String>,
    pub min_age: Option<u32>,
    pub max_age: Option<u32>,
    pub tags: Vec<String>,
    pub intent: Option<String>,
    pub exclusions: Vec<String>,
    pub mutual_constraints: bool,
}

impl From<crate::domain::entities::PromptCriteria> for PromptCriteria {
    fn from(c: crate::domain::entities::PromptCriteria) -> Self {
        Self {
            country: None,
            gender: None,
            min_age: None,
            max_age: None,
            tags: c.tags,
            intent: c.intent,
            exclusions: c.exclusions,
            // v1 prompt matching always enforces reciprocity in both directions.
            mutual_constraints: true,
        }
    }
}

impl From<PromptCriteria> for crate::domain::entities::PromptCriteria {
    fn from(c: PromptCriteria) -> Self {
        Self {
            tags: c.tags,
            intent: c.intent,
            exclusions: c.exclusions,
            mutual_constraints: if c.mutual_constraints {
                vec!["mutual_compatibility_required".into()]
            } else {
                vec![]
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MatchScoreBreakdown {
    pub vector_similarity: f64,
    pub matched_tags: Vec<String>,
    pub matched_intent: Option<String>,
    pub hard_filters_passed: bool,
    pub mutual_constraints_passed: bool,
    pub criteria_details: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CandidateEvaluation {
    pub passed_hard_filters: bool,
    pub passed_mutual_constraints: bool,
    pub matched_tags: Vec<String>,
    pub matched_intent: Option<String>,
    pub vector_similarity: f64,
    pub breakdown: MatchScoreBreakdown,
    pub reason: String,
}

mod chart_stories;
mod criteria;
mod indexing;
mod provider;
mod search;

pub use crate::domain::birth_chart::NatalChartInterpretation;
pub use chart_stories::*;
pub use criteria::*;
pub use indexing::*;
pub use provider::*;
pub use search::*;

#[cfg(test)]
mod tests;
