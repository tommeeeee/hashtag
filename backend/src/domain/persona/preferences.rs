//! Preferences for evidence-backed personas.
use super::defaults::{default_penalty, default_weight};
use super::TasteVibeVector;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IsmCategory {
    #[serde(alias = "warmth_trust", alias = "WarmthTrust")]
    WarmthTrust,
    #[serde(alias = "vitality_attractiveness", alias = "VitalityAttractiveness")]
    VitalityAttractiveness,
    #[serde(alias = "status_resources", alias = "StatusResources")]
    StatusResources,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CsajbokFactor {
    // 7 Dealmakers
    #[serde(alias = "warmth", alias = "WARMTH")]
    Warmth,
    #[serde(alias = "attractiveness", alias = "ATTRACTIVENESS")]
    Attractiveness,
    #[serde(alias = "status", alias = "STATUS")]
    Status,
    #[serde(alias = "intellect", alias = "INTELLECT")]
    Intellect,
    #[serde(alias = "stability", alias = "STABILITY")]
    Stability,
    #[serde(alias = "passion", alias = "PASSION")]
    Passion,
    #[serde(alias = "dominance", alias = "DOMINANCE")]
    Dominance,

    // 7 Dealbreakers ("Seven Deadly Sins")
    #[serde(alias = "hostile", alias = "HOSTILE")]
    Hostile,
    #[serde(alias = "ugly", alias = "UGLY")]
    Ugly,
    #[serde(alias = "loser", alias = "LOSER")]
    Loser,
    #[serde(alias = "bad_hygiene", alias = "BadHygiene", alias = "BAD_HYGIENE")]
    BadHygiene,
    #[serde(alias = "arrogant", alias = "ARROGANT")]
    Arrogant,
    #[serde(alias = "overattaching", alias = "OVERATTACHING")]
    Overattaching,
    #[serde(alias = "abusive", alias = "ABUSIVE")]
    Abusive,

    // 6 Evolutionary Red Flags
    #[serde(alias = "gross", alias = "GROSS")]
    Gross,
    #[serde(alias = "addicted", alias = "ADDICTED")]
    Addicted,
    #[serde(alias = "clingy", alias = "CLINGY")]
    Clingy,
    #[serde(alias = "promiscuous", alias = "PROMISCUOUS")]
    Promiscuous,
    #[serde(alias = "apathetic", alias = "APATHETIC")]
    Apathetic,
    #[serde(alias = "unmotivated", alias = "UNMOTIVATED")]
    Unmotivated,
}

impl CsajbokFactor {
    pub fn is_dealmaker(&self) -> bool {
        matches!(
            self,
            Self::Warmth
                | Self::Attractiveness
                | Self::Status
                | Self::Intellect
                | Self::Stability
                | Self::Passion
                | Self::Dominance
        )
    }

    pub fn is_dealbreaker(&self) -> bool {
        matches!(
            self,
            Self::Hostile
                | Self::Ugly
                | Self::Loser
                | Self::BadHygiene
                | Self::Arrogant
                | Self::Overattaching
                | Self::Abusive
        )
    }

    pub fn is_red_flag(&self) -> bool {
        matches!(
            self,
            Self::Gross
                | Self::Addicted
                | Self::Clingy
                | Self::Promiscuous
                | Self::Apathetic
                | Self::Unmotivated
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FilterSeverity {
    #[serde(
        alias = "hard_disqualifier",
        alias = "HardDisqualifier",
        alias = "hard"
    )]
    HardDisqualifier,
    #[serde(alias = "soft_dealbreaker", alias = "SoftDealbreaker")]
    SoftDealbreaker,
    #[default]
    #[serde(alias = "soft_dealmaker", alias = "SoftDealmaker", alias = "soft")]
    SoftDealmaker,
}

pub type FilterType = FilterSeverity;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct IsmCriterion {
    pub ism_category: IsmCategory,
    pub attribute_name: String,
    pub desired_value: String,
    #[serde(default = "default_weight")]
    pub importance_weight: f64,
    pub evidence: String,
}

impl Default for IsmCriterion {
    fn default() -> Self {
        Self {
            ism_category: IsmCategory::WarmthTrust,
            attribute_name: String::new(),
            desired_value: String::new(),
            importance_weight: 1.0,
            evidence: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MateCriterion {
    pub target_dimension: String, // Demographic, LifestyleAio, Psychometric, ValueBelief, IsmMateCriteria
    pub attribute_name: String,
    pub desired_value: String,
    #[serde(default)]
    pub filter_type: FilterSeverity,
    #[serde(default)]
    pub ism_category: Option<IsmCategory>,
    #[serde(default)]
    pub csajbok_factor: Option<CsajbokFactor>,
    #[serde(default = "default_weight")]
    pub importance_weight: f64,
    #[serde(default = "default_penalty")]
    pub asymmetric_penalty_multiplier: f64, // Prospect Theory: default 3.0x for dealbreakers
    #[serde(default)]
    pub ontology_path: Vec<String>,
    #[serde(default)]
    pub preferred_vibe: Option<TasteVibeVector>,
    #[serde(default)]
    pub min_numeric: Option<f64>,
    #[serde(default)]
    pub max_numeric: Option<f64>,
    pub evidence: String,
}

impl Default for MateCriterion {
    fn default() -> Self {
        Self {
            target_dimension: "LifestyleAio".into(),
            attribute_name: String::new(),
            desired_value: String::new(),
            filter_type: FilterSeverity::SoftDealmaker,
            ism_category: None,
            csajbok_factor: None,
            importance_weight: 1.0,
            asymmetric_penalty_multiplier: 3.0,
            ontology_path: vec![],
            preferred_vibe: None,
            min_numeric: None,
            max_numeric: None,
            evidence: String::new(),
        }
    }
}

// ============================================================================
// Backward-Compatible Root Entities
// ============================================================================
