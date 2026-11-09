//! Values for evidence-backed personas.
use super::defaults::default_confidence;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SchwartzValueType {
    #[serde(
        alias = "self_direction_action",
        alias = "SELF_DIRECTION_ACTION",
        alias = "SelfDirectionAction"
    )]
    SelfDirectionAction, // 0° / 360°
    #[serde(alias = "stimulation", alias = "STIMULATION", alias = "Stimulation")]
    Stimulation, // 20°
    #[serde(alias = "hedonism", alias = "HEDONISM", alias = "Hedonism")]
    Hedonism, // 40°
    #[serde(alias = "achievement", alias = "ACHIEVEMENT", alias = "Achievement")]
    Achievement, // 60°
    #[serde(
        alias = "power_dominance",
        alias = "POWER_DOMINANCE",
        alias = "PowerDominance"
    )]
    PowerDominance, // 80°
    #[serde(
        alias = "power_resources",
        alias = "POWER_RESOURCES",
        alias = "PowerResources"
    )]
    PowerResources, // 100°
    #[serde(alias = "face", alias = "FACE", alias = "Face")]
    Face, // 110°
    #[serde(
        alias = "security_personal",
        alias = "SECURITY_PERSONAL",
        alias = "SecurityPersonal"
    )]
    SecurityPersonal, // 120°
    #[serde(
        alias = "security_societal",
        alias = "SECURITY_SOCIETAL",
        alias = "SecuritySocietal"
    )]
    SecuritySocietal, // 140°
    #[serde(alias = "tradition", alias = "TRADITION", alias = "Tradition")]
    Tradition, // 160°
    #[serde(
        alias = "conformity_rules",
        alias = "CONFORMITY_RULES",
        alias = "ConformityRules"
    )]
    ConformityRules, // 180°
    #[serde(
        alias = "conformity_interpersonal",
        alias = "CONFORMITY_INTERPERSONAL",
        alias = "ConformityInterpersonal"
    )]
    ConformityInterpersonal, // 200°
    #[serde(alias = "humility", alias = "HUMILITY", alias = "Humility")]
    Humility, // 220°
    #[serde(
        alias = "benevolence_dependability",
        alias = "BENEVOLENCE_DEPENDABILITY",
        alias = "BenevolenceDependability"
    )]
    BenevolenceDependability, // 240°
    #[serde(
        alias = "benevolence_caring",
        alias = "BENEVOLENCE_CARING",
        alias = "BenevolenceCaring"
    )]
    BenevolenceCaring, // 260°
    #[serde(
        alias = "universalism_concern",
        alias = "UNIVERSALISM_CONCERN",
        alias = "UniversalismConcern"
    )]
    UniversalismConcern, // 280°
    #[serde(
        alias = "universalism_nature",
        alias = "UNIVERSALISM_NATURE",
        alias = "UniversalismNature"
    )]
    UniversalismNature, // 300°
    #[serde(
        alias = "universalism_tolerance",
        alias = "UNIVERSALISM_TOLERANCE",
        alias = "UniversalismTolerance"
    )]
    UniversalismTolerance, // 320°
    #[serde(
        alias = "self_direction_thought",
        alias = "SELF_DIRECTION_THOUGHT",
        alias = "SelfDirectionThought"
    )]
    SelfDirectionThought, // 340°
}

pub type SchwartzValue = SchwartzValueType;

impl SchwartzValueType {
    pub fn angle_degrees(&self) -> f64 {
        match self {
            Self::SelfDirectionAction => 0.0,
            Self::Stimulation => 20.0,
            Self::Hedonism => 40.0,
            Self::Achievement => 60.0,
            Self::PowerDominance => 80.0,
            Self::PowerResources => 100.0,
            Self::Face => 110.0,
            Self::SecurityPersonal => 120.0,
            Self::SecuritySocietal => 140.0,
            Self::Tradition => 160.0,
            Self::ConformityRules => 180.0,
            Self::ConformityInterpersonal => 200.0,
            Self::Humility => 220.0,
            Self::BenevolenceDependability => 240.0,
            Self::BenevolenceCaring => 260.0,
            Self::UniversalismConcern => 280.0,
            Self::UniversalismNature => 300.0,
            Self::UniversalismTolerance => 320.0,
            Self::SelfDirectionThought => 340.0,
        }
    }

    pub fn higher_order_quadrant(&self) -> HigherOrderValueQuadrant {
        let angle = self.angle_degrees();
        if (330.0..=360.0).contains(&angle) || (0.0..=30.0).contains(&angle) {
            HigherOrderValueQuadrant::OpennessToChange
        } else if (31.0..=105.0).contains(&angle) {
            HigherOrderValueQuadrant::SelfEnhancement
        } else if (106.0..=210.0).contains(&angle) {
            HigherOrderValueQuadrant::Conservation
        } else {
            HigherOrderValueQuadrant::SelfTranscendence
        }
    }

    pub fn circular_distance(&self, other: &Self) -> f64 {
        let diff = (self.angle_degrees() - other.angle_degrees()).abs();
        diff.min(360.0 - diff)
    }

    pub fn angular_distance(&self, other: &Self) -> f64 {
        self.circular_distance(other)
    }

    pub fn circular_compatibility(&self, other: &Self) -> f64 {
        let rad = self.circular_distance(other).to_radians();
        rad.cos()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HigherOrderValueQuadrant {
    #[serde(alias = "openness_to_change", alias = "OpennessToChange")]
    OpennessToChange,
    #[serde(alias = "self_enhancement", alias = "SelfEnhancement")]
    SelfEnhancement,
    #[serde(alias = "conservation", alias = "Conservation")]
    Conservation,
    #[serde(alias = "self_transcendence", alias = "SelfTranscendence")]
    SelfTranscendence,
}

pub type SchwartzHigherOrder = HigherOrderValueQuadrant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ValueStance {
    #[default]
    #[serde(alias = "attained", alias = "Attained")]
    Attained,
    #[serde(alias = "constrained", alias = "Constrained")]
    Constrained,
}

pub type SchwartzStance = ValueStance;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SchwartzValueScore {
    pub value_name: SchwartzValueType,
    #[serde(default)]
    pub stance: ValueStance,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    pub evidence: String,
}

impl Default for SchwartzValueScore {
    fn default() -> Self {
        Self {
            value_name: SchwartzValueType::SelfDirectionAction,
            stance: ValueStance::Attained,
            confidence: 1.0,
            evidence: String::new(),
        }
    }
}

// ============================================================================
// Layer 4: AIO 21 Dimensions & Bourdieu Cultural Capital
// ============================================================================
