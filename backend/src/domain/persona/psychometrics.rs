//! Psychometrics for evidence-backed personas.
use super::defaults::default_confidence;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NeoDomain {
    #[serde(alias = "openness", alias = "Openness")]
    Openness,
    #[serde(alias = "conscientiousness", alias = "Conscientiousness")]
    Conscientiousness,
    #[serde(alias = "extraversion", alias = "Extraversion")]
    Extraversion,
    #[serde(alias = "agreeableness", alias = "Agreeableness")]
    Agreeableness,
    #[serde(alias = "neuroticism", alias = "Neuroticism")]
    Neuroticism,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NeoFacet {
    // Openness (O1 - O6)
    #[serde(
        alias = "fantasy",
        alias = "FANTASY",
        alias = "O1Fantasy",
        alias = "o1_fantasy",
        alias = "O1_FANTASY"
    )]
    Fantasy,
    #[serde(
        alias = "aesthetics",
        alias = "AESTHETICS",
        alias = "O2Aesthetics",
        alias = "o2_aesthetics",
        alias = "O2_AESTHETICS"
    )]
    Aesthetics,
    #[serde(
        alias = "feelings",
        alias = "FEELINGS",
        alias = "O3Feelings",
        alias = "o3_feelings",
        alias = "O3_FEELINGS"
    )]
    Feelings,
    #[serde(
        alias = "actions",
        alias = "ACTIONS",
        alias = "O4Actions",
        alias = "o4_actions",
        alias = "O4_ACTIONS"
    )]
    Actions,
    #[serde(
        alias = "ideas",
        alias = "IDEAS",
        alias = "O5Ideas",
        alias = "o5_ideas",
        alias = "O5_IDEAS"
    )]
    Ideas,
    #[serde(
        alias = "values",
        alias = "VALUES",
        alias = "O6Values",
        alias = "o6_values",
        alias = "O6_VALUES"
    )]
    Values,

    // Conscientiousness (C1 - C6)
    #[serde(
        alias = "competence",
        alias = "COMPETENCE",
        alias = "C1Competence",
        alias = "c1_competence",
        alias = "C1_COMPETENCE"
    )]
    Competence,
    #[serde(
        alias = "order",
        alias = "ORDER",
        alias = "C2Order",
        alias = "c2_order",
        alias = "C2_ORDER"
    )]
    Order,
    #[serde(
        alias = "dutifulness",
        alias = "DUTIFULNESS",
        alias = "C3Dutifulness",
        alias = "c3_dutifulness",
        alias = "C3_DUTIFULNESS"
    )]
    Dutifulness,
    #[serde(
        alias = "achievement_striving",
        alias = "AchievementStriving",
        alias = "ACHIEVEMENT_STRIVING",
        alias = "C4AchievementStriving",
        alias = "c4_achievement_striving",
        alias = "C4_ACHIEVEMENT_STRIVING"
    )]
    AchievementStriving,
    #[serde(
        alias = "self_discipline",
        alias = "SelfDiscipline",
        alias = "SELF_DISCIPLINE",
        alias = "C5SelfDiscipline",
        alias = "c5_self_discipline",
        alias = "C5_SELF_DISCIPLINE"
    )]
    SelfDiscipline,
    #[serde(
        alias = "deliberation",
        alias = "DELIBERATION",
        alias = "C6Deliberation",
        alias = "c6_deliberation",
        alias = "C6_DELIBERATION"
    )]
    Deliberation,

    // Extraversion (E1 - E6)
    #[serde(
        alias = "warmth",
        alias = "WARMTH",
        alias = "E1Warmth",
        alias = "e1_warmth",
        alias = "E1_WARMTH"
    )]
    Warmth,
    #[serde(
        alias = "gregariousness",
        alias = "GREGARIOUSNESS",
        alias = "E2Gregariousness",
        alias = "e2_gregariousness",
        alias = "E2_GREGARIOUSNESS"
    )]
    Gregariousness,
    #[serde(
        alias = "assertiveness",
        alias = "ASSERTIVENESS",
        alias = "E3Assertiveness",
        alias = "e3_assertiveness",
        alias = "E3_ASSERTIVENESS"
    )]
    Assertiveness,
    #[serde(
        alias = "activity_level",
        alias = "ActivityLevel",
        alias = "ACTIVITY_LEVEL",
        alias = "E4ActivityLevel",
        alias = "e4_activity_level",
        alias = "E4_ACTIVITY_LEVEL"
    )]
    ActivityLevel,
    #[serde(
        alias = "excitement_seeking",
        alias = "ExcitementSeeking",
        alias = "EXCITEMENT_SEEKING",
        alias = "E5ExcitementSeeking",
        alias = "e5_excitement_seeking",
        alias = "E5_EXCITEMENT_SEEKING"
    )]
    ExcitementSeeking,
    #[serde(
        alias = "positive_emotions",
        alias = "PositiveEmotions",
        alias = "POSITIVE_EMOTIONS",
        alias = "E6PositiveEmotions",
        alias = "e6_positive_emotions",
        alias = "E6_POSITIVE_EMOTIONS"
    )]
    PositiveEmotions,

    // Agreeableness (A1 - A6)
    #[serde(
        alias = "trust",
        alias = "TRUST",
        alias = "A1Trust",
        alias = "a1_trust",
        alias = "A1_TRUST"
    )]
    Trust,
    #[serde(
        alias = "straightforwardness",
        alias = "STRAIGHTFORWARDNESS",
        alias = "A2Straightforwardness",
        alias = "a2_straightforwardness",
        alias = "A2_STRAIGHTFORWARDNESS"
    )]
    Straightforwardness,
    #[serde(
        alias = "altruism",
        alias = "ALTRUISM",
        alias = "A3Altruism",
        alias = "a3_altruism",
        alias = "A3_ALTRUISM"
    )]
    Altruism,
    #[serde(
        alias = "compliance",
        alias = "COMPLIANCE",
        alias = "A4Compliance",
        alias = "a4_compliance",
        alias = "A4_COMPLIANCE"
    )]
    Compliance,
    #[serde(
        alias = "modesty",
        alias = "MODESTY",
        alias = "A5Modesty",
        alias = "a5_modesty",
        alias = "A5_MODESTY"
    )]
    Modesty,
    #[serde(
        alias = "tender_mindedness",
        alias = "TenderMindedness",
        alias = "TENDER_MINDEDNESS",
        alias = "A6TenderMindedness",
        alias = "a6_tender_mindedness",
        alias = "A6_TENDER_MINDEDNESS"
    )]
    TenderMindedness,

    // Neuroticism (N1 - N6)
    #[serde(
        alias = "anxiety",
        alias = "ANXIETY",
        alias = "N1Anxiety",
        alias = "n1_anxiety",
        alias = "N1_ANXIETY"
    )]
    Anxiety,
    #[serde(
        alias = "angry_hostility",
        alias = "AngryHostility",
        alias = "ANGRY_HOSTILITY",
        alias = "N2AngryHostility",
        alias = "n2_angry_hostility",
        alias = "N2_ANGRY_HOSTILITY"
    )]
    AngryHostility,
    #[serde(
        alias = "depression",
        alias = "DEPRESSION",
        alias = "N3Depression",
        alias = "n3_depression",
        alias = "N3_DEPRESSION"
    )]
    Depression,
    #[serde(
        alias = "self_consciousness",
        alias = "SelfConsciousness",
        alias = "SELF_CONSCIOUSNESS",
        alias = "N4SelfConsciousness",
        alias = "n4_self_consciousness",
        alias = "N4_SELF_CONSCIOUSNESS"
    )]
    SelfConsciousness,
    #[serde(
        alias = "impulsiveness",
        alias = "IMPULSIVENESS",
        alias = "N5Impulsiveness",
        alias = "n5_impulsiveness",
        alias = "N5_IMPULSIVENESS"
    )]
    Impulsiveness,
    #[serde(
        alias = "vulnerability",
        alias = "VULNERABILITY",
        alias = "N6Vulnerability",
        alias = "n6_vulnerability",
        alias = "N6_VULNERABILITY"
    )]
    Vulnerability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FacetDirection {
    #[serde(alias = "high", alias = "High")]
    High,
    #[serde(alias = "moderate", alias = "Moderate")]
    Moderate,
    #[serde(alias = "low", alias = "Low")]
    Low,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HexacoFacet {
    #[serde(
        alias = "sincerity",
        alias = "SINCERITY",
        alias = "H1Sincerity",
        alias = "h1_sincerity",
        alias = "H1_SINCERITY"
    )]
    Sincerity,
    #[serde(
        alias = "fairness",
        alias = "FAIRNESS",
        alias = "H2Fairness",
        alias = "h2_fairness",
        alias = "H2_FAIRNESS"
    )]
    Fairness,
    #[serde(
        alias = "greed_avoidance",
        alias = "GreedAvoidance",
        alias = "GREED_AVOIDANCE",
        alias = "H3GreedAvoidance",
        alias = "h3_greed_avoidance",
        alias = "H3_GREED_AVOIDANCE"
    )]
    GreedAvoidance,
    #[serde(
        alias = "modesty",
        alias = "MODESTY",
        alias = "H4Modesty",
        alias = "h4_modesty",
        alias = "H4_MODESTY"
    )]
    Modesty,
    #[serde(alias = "altruism", alias = "ALTRUISM")]
    Altruism,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NeoFacetScore {
    pub domain: NeoDomain,
    pub facet: NeoFacet,
    pub direction: FacetDirection,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    pub evidence: String,
}

impl Default for NeoFacetScore {
    fn default() -> Self {
        Self {
            domain: NeoDomain::Openness,
            facet: NeoFacet::Fantasy,
            direction: FacetDirection::Moderate,
            confidence: 1.0,
            evidence: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HexacoFacetScore {
    pub facet: HexacoFacet,
    pub direction: FacetDirection,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    pub evidence: String,
}

impl Default for HexacoFacetScore {
    fn default() -> Self {
        Self {
            facet: HexacoFacet::Sincerity,
            direction: FacetDirection::Moderate,
            confidence: 1.0,
            evidence: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RelationshipReadiness {
    #[serde(default)]
    pub mating_context: Option<String>,
    #[serde(default)]
    pub social_ratio: Option<f64>,
    #[serde(default)]
    pub evidence: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PsychometricsProfile {
    #[serde(default)]
    pub neo_pi_r_facets: Vec<NeoFacetScore>,
    #[serde(default)]
    pub hexaco_honesty_humility: Vec<HexacoFacetScore>,
    #[serde(default)]
    pub relationship_readiness: Option<RelationshipReadiness>,
}

pub type Psychometrics = PsychometricsProfile;

// ============================================================================
// Layer 3: Schwartz 19 Refined Values with Circular Angles & Stance
// ============================================================================
