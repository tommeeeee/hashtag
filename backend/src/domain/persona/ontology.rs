//! Ontology for evidence-backed personas.
use super::defaults::default_confidence;
use serde::{Deserialize, Serialize};

// ============================================================================
// Layer 1: GUMO Triples & Durability Hierarchy
// ============================================================================

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Durability {
    #[serde(alias = "transient", alias = "Transient")]
    Transient, // Ephemeral state: seconds/minutes/hours, excluded from persistent HNSW vector index
    #[default]
    #[serde(alias = "situational", alias = "Situational")]
    Situational, // Contextual state: weeks/months, seasonal routine, soft matching
    #[serde(alias = "persistent", alias = "Persistent")]
    Persistent, // Permanent trait: years/permanent, core identity, primary vector index
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GumoAuxiliary {
    #[serde(alias = "has_interest", alias = "HasInterest", alias = "HAS_INTEREST")]
    HasInterest,
    #[serde(alias = "has_habit", alias = "HasHabit", alias = "HAS_HABIT")]
    HasHabit,
    #[serde(alias = "has_ability", alias = "HasAbility", alias = "HAS_ABILITY")]
    HasAbility,
    #[serde(
        alias = "has_knowledge",
        alias = "HasKnowledge",
        alias = "HAS_KNOWLEDGE"
    )]
    HasKnowledge,
    #[serde(
        alias = "has_avoidance",
        alias = "HasAvoidance",
        alias = "HAS_AVOIDANCE"
    )]
    HasAvoidance,
    #[serde(alias = "has_role", alias = "HasRole", alias = "HAS_ROLE")]
    HasRole,
    #[serde(alias = "has_state", alias = "HasState", alias = "HAS_STATE")]
    HasState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RangeIntensity {
    #[serde(alias = "low", alias = "Low")]
    Low,
    #[default]
    #[serde(alias = "medium", alias = "Medium")]
    Medium,
    #[serde(alias = "high", alias = "High")]
    High,
    #[serde(alias = "extreme", alias = "Extreme")]
    Extreme,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InferenceType {
    #[default]
    #[serde(alias = "explicit", alias = "Explicit")]
    Explicit,
    #[serde(
        alias = "implicit_clue",
        alias = "ImplicitClue",
        alias = "implicitClue"
    )]
    ImplicitClue,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GumoTriple {
    pub auxiliary: GumoAuxiliary,
    #[serde(alias = "predicate_ontology_path")]
    pub predicate_path: Vec<String>,
    #[serde(default)]
    pub leaf_detail: Option<String>,
    #[serde(default)]
    pub intensity: RangeIntensity,
    #[serde(default)]
    pub durability: Durability,
    #[serde(default)]
    pub inference_type: InferenceType,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    pub evidence: String,
}

impl Default for GumoTriple {
    fn default() -> Self {
        Self {
            auxiliary: GumoAuxiliary::HasInterest,
            predicate_path: vec![],
            leaf_detail: None,
            intensity: RangeIntensity::Medium,
            durability: Durability::Situational,
            inference_type: InferenceType::Explicit,
            confidence: 1.0,
            evidence: String::new(),
        }
    }
}

// ============================================================================
// Layer 2: Psychometrics (NEO-PI-R 30 Facets & HEXACO Honesty-Humility)
// ============================================================================
