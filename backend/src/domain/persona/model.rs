//! Model for evidence-backed personas.
use super::defaults::version;
use super::{
    AioItem, CsajbokFactor, CulturalCapitalProfile, Durability, GumoTriple, InferenceType,
    IsmCategory, IsmCriterion, MateCriterion, PsychometricsProfile, SchwartzValueScore,
    TasteVibeVector,
};
use crate::domain::rag_chunks::HardFilterMetadata;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Persona {
    #[serde(default = "version")]
    pub schema_version: u32,
    #[serde(default)]
    pub self_profile: SelfProfile,
    #[serde(default)]
    pub partner_preferences: PartnerPreferences,
    #[serde(default)]
    pub follow_up_questions: Vec<String>,
    #[serde(default)]
    pub lifestyle_aspect_preview: Option<String>,
    #[serde(default)]
    pub personality_aspect_preview: Option<String>,
    #[serde(default)]
    pub analysis: Option<PersonaAnalysis>,
}

impl Default for Persona {
    fn default() -> Self {
        Self {
            schema_version: 1,
            self_profile: SelfProfile::default(),
            partner_preferences: PartnerPreferences::default(),
            follow_up_questions: vec![],
            lifestyle_aspect_preview: None,
            personality_aspect_preview: None,
            analysis: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PersonaAnalysis {
    pub self_summary: String,
    pub partner_summary: String,
    pub personality_observations: Vec<PersonalityObservation>,
    pub unknowns: Vec<String>,
    pub observations_reviewed: bool,
    pub provenance: Option<AnalysisProvenance>,
    #[serde(default)]
    pub source_owner_hash: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PersonalityObservation {
    pub trait_key: String,
    pub interpretation: String,
    pub basis: String,
    pub uncertainty: String,
    pub evidence: Vec<String>,
    pub alternative_explanation: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AnalysisProvenance {
    pub mode: String,
    pub model: String,
    pub schema_version: String,
    pub input_hash: String,
    pub request_id: String,
    pub processed_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeFilterType {
    #[serde(alias = "FLEXIBLE", alias = "flexible")]
    Flexible,
    #[serde(
        alias = "SOFT_PREFERENCE",
        alias = "soft_preference",
        alias = "soft",
        alias = "SOFT"
    )]
    SoftPreference,
    #[serde(alias = "DEALMAKER", alias = "dealmaker")]
    Dealmaker,
    #[serde(
        alias = "DEALBREAKER",
        alias = "dealbreaker",
        alias = "hard",
        alias = "HARD"
    )]
    Dealbreaker,
}

impl Default for AttributeFilterType {
    fn default() -> Self {
        Self::Flexible
    }
}

pub type PreferenceFilterType = AttributeFilterType;

/// Atomic Discovered Attribute extracted from free-form user narrative by LLM.
/// Represents a discrete trait, fact, lifestyle, preference, habit, or demographic.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DiscoveredAttribute {
    #[serde(alias = "category")]
    pub dimension: String,
    pub label: String,
    pub value: String,
    pub evidence: String,
    #[serde(alias = "importance")]
    pub confidence: f64,
    pub filter_type: AttributeFilterType,
    #[serde(default)]
    pub ontology_path: Option<String>,
    #[serde(default, alias = "preferred_vibe")]
    pub vibe_vector: Option<Vec<f32>>,
    #[serde(default)]
    pub research_tag: Option<String>,
}

impl Default for DiscoveredAttribute {
    fn default() -> Self {
        Self {
            dimension: String::new(),
            label: String::new(),
            value: String::new(),
            evidence: String::new(),
            confidence: 1.0,
            filter_type: AttributeFilterType::Flexible,
            ontology_path: None,
            vibe_vector: None,
            research_tag: None,
        }
    }
}

pub type SelfNode = DiscoveredAttribute;
pub type PreferenceNode = DiscoveredAttribute;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SelfProfile {
    // Dynamic open-ended attributes discovered by LLM
    #[serde(default, alias = "nodes")]
    pub discovered_attributes: Vec<DiscoveredAttribute>,

    // Existing baseline flat fields (preserved for 100% backward compatibility)
    pub display_name: Option<String>,
    pub age: Option<u32>,
    pub gender: Option<String>,
    pub country: Option<String>,
    pub education: Option<String>,
    pub occupation: Option<String>,
    pub mbti: Option<String>,
    pub traits: Vec<EvidenceTrait>,
    #[serde(default)]
    pub visual_archetypes: Vec<String>,
    #[serde(default)]
    pub visual_summary: Option<String>,
    // Pixel-measured skin tone (independent of race) and the real classifier confidence.
    // Carried so scoring can weight/gate the noisy race signal instead of trusting it blindly.
    #[serde(default)]
    pub visual_skin_tone: Option<String>,
    #[serde(default)]
    pub visual_skin_confidence: Option<f64>,
    #[serde(default)]
    pub visual_confidence: Option<f64>,

    // 6-Layer Taxonomy Extensions (with #[serde(default)])
    #[serde(default)]
    pub gumo_triples: Vec<GumoTriple>,
    #[serde(default)]
    pub psychometrics: Option<PsychometricsProfile>,
    #[serde(default)]
    pub schwartz_values: Vec<SchwartzValueScore>,
    #[serde(default)]
    pub cultural_capital: Option<CulturalCapitalProfile>,
    #[serde(default)]
    pub lifestyle_aio: Vec<AioItem>,
}

impl SelfProfile {
    pub fn all_nodes(&self) -> &[DiscoveredAttribute] {
        &self.discovered_attributes
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EvidenceTrait {
    pub attribute: String,
    pub value: String,
    pub evidence: String,
    pub confidence: f64,
    #[serde(default)]
    pub ontology_path: Vec<String>,
    #[serde(default)]
    pub durability: Option<Durability>,
    #[serde(default)]
    pub inference_type: Option<InferenceType>,
    #[serde(default)]
    pub taste_vibe: Option<TasteVibeVector>,
}

impl Default for EvidenceTrait {
    fn default() -> Self {
        Self {
            attribute: String::new(),
            value: String::new(),
            evidence: String::new(),
            confidence: 1.0,
            ontology_path: vec![],
            durability: None,
            inference_type: None,
            taste_vibe: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PartnerPreferences {
    // Dynamic open-ended preference attributes (RAG query probes)
    #[serde(default, alias = "nodes")]
    pub discovered_attributes: Vec<DiscoveredAttribute>,

    // Existing baseline flat fields
    pub criteria: Vec<Criterion>,

    // 6-Layer Taxonomy Extensions
    #[serde(default)]
    pub ism_criteria: Vec<IsmCriterion>,
    #[serde(default)]
    pub dealmakers: Vec<MateCriterion>,
    #[serde(default)]
    pub dealbreakers: Vec<MateCriterion>,
    #[serde(default)]
    pub hard_filters: Option<HardFilterMetadata>,
}

impl PartnerPreferences {
    pub fn all_nodes(&self) -> &[DiscoveredAttribute] {
        &self.discovered_attributes
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Criterion {
    pub attribute: String,
    pub value: String,
    pub kind: String,
    pub weight: f64,
    pub evidence: String,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub ism_category: Option<IsmCategory>,
    #[serde(default)]
    pub csajbok_factor: Option<CsajbokFactor>,
    #[serde(default)]
    pub asymmetric_penalty_multiplier: Option<f64>,
    #[serde(default)]
    pub preferred_vibe: Option<TasteVibeVector>,
    #[serde(default)]
    pub ontology_path: Vec<String>,
}

impl Default for Criterion {
    fn default() -> Self {
        Self {
            attribute: String::new(),
            value: String::new(),
            kind: "soft".into(),
            weight: 1.0,
            evidence: String::new(),
            min: None,
            max: None,
            ism_category: None,
            csajbok_factor: None,
            asymmetric_penalty_multiplier: None,
            preferred_vibe: None,
            ontology_path: vec![],
        }
    }
}
