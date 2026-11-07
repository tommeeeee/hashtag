//! Two separate, evidence-backed narratives and a transparent reciprocal ranking.
//! Percentages are deterministic recommendation scores, never relationship probabilities.
use serde::{Deserialize, Serialize};

use crate::domain::rag_chunks::{
    decompose_user_profile, Gender, HardFilterMetadata, ProfileChunk, UserProfileInput,
};

fn version() -> u32 {
    1
}

fn default_confidence() -> f64 {
    1.0
}

fn default_weight() -> f64 {
    1.0
}

fn default_penalty() -> f64 {
    3.0
}

fn default_vibe() -> f64 {
    0.5
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AioCategory {
    #[serde(alias = "activity", alias = "Activity")]
    Activity,
    #[serde(alias = "interest", alias = "Interest")]
    Interest,
    #[serde(alias = "opinion", alias = "Opinion")]
    Opinion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AioDimension {
    // 7 Activities
    #[serde(alias = "work", alias = "WORK")]
    Work,
    #[serde(alias = "hobbies", alias = "HOBBIES")]
    Hobbies,
    #[serde(
        alias = "social_events",
        alias = "SocialEvents",
        alias = "SOCIAL_EVENTS"
    )]
    SocialEvents,
    #[serde(alias = "vacations", alias = "VACATIONS")]
    Vacations,
    #[serde(alias = "entertainment", alias = "ENTERTAINMENT")]
    Entertainment,
    #[serde(
        alias = "club_membership",
        alias = "ClubMembership",
        alias = "CLUB_MEMBERSHIP"
    )]
    ClubMembership,
    #[serde(
        alias = "community_activity",
        alias = "CommunityActivity",
        alias = "COMMUNITY_ACTIVITY"
    )]
    CommunityActivity,

    // 7 Interests
    #[serde(alias = "family", alias = "FAMILY")]
    Family,
    #[serde(alias = "home", alias = "HOME")]
    Home,
    #[serde(alias = "job", alias = "JOB")]
    Job,
    #[serde(
        alias = "community_interest",
        alias = "CommunityInterest",
        alias = "COMMUNITY_INTEREST"
    )]
    CommunityInterest,
    #[serde(alias = "recreation", alias = "RECREATION")]
    Recreation,
    #[serde(alias = "fashion", alias = "FASHION")]
    Fashion,
    #[serde(alias = "food", alias = "FOOD")]
    Food,

    // 7 Opinions
    #[serde(alias = "themselves", alias = "THEMSELVES")]
    Themselves,
    #[serde(
        alias = "social_issues",
        alias = "SocialIssues",
        alias = "SOCIAL_ISSUES"
    )]
    SocialIssues,
    #[serde(alias = "politics", alias = "POLITICS")]
    Politics,
    #[serde(alias = "business", alias = "BUSINESS")]
    Business,
    #[serde(alias = "economics", alias = "ECONOMICS")]
    Economics,
    #[serde(alias = "education", alias = "EDUCATION")]
    Education,
    #[serde(alias = "products", alias = "PRODUCTS")]
    Products,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum HabitusDisposition {
    #[serde(alias = "highbrow", alias = "Highbrow", alias = "HIGHBROW")]
    Highbrow,
    #[serde(alias = "lowbrow", alias = "Lowbrow", alias = "LOWBROW")]
    Lowbrow,
    #[default]
    #[serde(
        alias = "cultural_omnivore",
        alias = "Cultural Omnivore",
        alias = "cultural omnivore",
        alias = "CulturalOmnivore",
        alias = "CULTURAL_OMNIVORE"
    )]
    CulturalOmnivore,
}

pub type CulturalHabitus = HabitusDisposition;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct TasteVibeVector {
    pub aesthetic_craft: f64,   // 0.0 (commodity) to 1.0 (fine craftsmanship)
    pub social_energy: f64,     // 0.0 (quiet/intimate) to 1.0 (crowded/loud)
    pub status_luxury: f64,     // 0.0 (modest/frugal) to 1.0 (high luxury/VIP)
    pub omnivore_openness: f64, // 0.0 (purist/snob) to 1.0 (eclectic/open)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TasteVibeHelper {
    Array([f64; 4]),
    Object {
        #[serde(default = "default_vibe")]
        aesthetic_craft: f64,
        #[serde(default = "default_vibe")]
        social_energy: f64,
        #[serde(default = "default_vibe")]
        status_luxury: f64,
        #[serde(default = "default_vibe")]
        omnivore_openness: f64,
    },
}

impl<'de> Deserialize<'de> for TasteVibeVector {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let helper = TasteVibeHelper::deserialize(deserializer)?;
        match helper {
            TasteVibeHelper::Array(arr) => Ok(TasteVibeVector::from_array(arr)),
            TasteVibeHelper::Object {
                aesthetic_craft,
                social_energy,
                status_luxury,
                omnivore_openness,
            } => Ok(TasteVibeVector {
                aesthetic_craft,
                social_energy,
                status_luxury,
                omnivore_openness,
            }),
        }
    }
}

impl Default for TasteVibeVector {
    fn default() -> Self {
        Self::neutral()
    }
}

impl TasteVibeVector {
    pub fn neutral() -> Self {
        Self {
            aesthetic_craft: 0.5,
            social_energy: 0.5,
            status_luxury: 0.5,
            omnivore_openness: 0.5,
        }
    }

    pub fn as_array(&self) -> [f64; 4] {
        [
            self.aesthetic_craft,
            self.social_energy,
            self.status_luxury,
            self.omnivore_openness,
        ]
    }

    pub fn from_array(arr: [f64; 4]) -> Self {
        Self {
            aesthetic_craft: arr[0],
            social_energy: arr[1],
            status_luxury: arr[2],
            omnivore_openness: arr[3],
        }
    }

    pub fn cosine_similarity(&self, other: &Self) -> f64 {
        let a = self.as_array();
        let b = other.as_array();
        let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let norm_a: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
        let norm_b: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
        if norm_a == 0.0 || norm_b == 0.0 {
            0.0
        } else {
            (dot / (norm_a * norm_b)).clamp(0.0, 1.0)
        }
    }

    /// Dual-Layer Relatedness: 0.60 * Sim_WP + 0.40 * cos(v_A, v_B)
    pub fn dual_layer_relatedness(wp_sim: f64, a: &Self, b: &Self, alpha: Option<f64>) -> f64 {
        let a_weight = alpha.unwrap_or(0.60);
        let vibe_sim = a.cosine_similarity(b);
        (a_weight * wp_sim + (1.0 - a_weight) * vibe_sim).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AioItem {
    pub category: AioCategory,
    #[serde(default)]
    pub dimension: Option<AioDimension>,
    pub raw_mention: String,
    #[serde(default)]
    pub ontology_path: Vec<String>,
    #[serde(default)]
    pub vibe_vector: Option<TasteVibeVector>,
    pub evidence: String,
}

impl Default for AioItem {
    fn default() -> Self {
        Self {
            category: AioCategory::Activity,
            dimension: None,
            raw_mention: String::new(),
            ontology_path: vec![],
            vibe_vector: None,
            evidence: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CulturalCapitalProfile {
    #[serde(default)]
    pub taste_vibe: TasteVibeVector,
    #[serde(default)]
    pub habitus: HabitusDisposition,
    #[serde(default)]
    pub embodied_capital: Vec<String>,
    #[serde(default)]
    pub institutionalized_capital: Option<String>,
    #[serde(default)]
    pub economic_signal: Option<f64>,
}

// ============================================================================
// Layers 5 & 6: Mate Selection Criteria (ISM, Dealmakers, Dealbreakers, Red Flags)
// ============================================================================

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
        }
    }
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

impl Persona {
    /// Zero-parameter conversion to UserProfileInput for RAG decomposition
    pub fn to_user_profile_input(&self) -> UserProfileInput {
        self.to_user_profile_input_with_id("persona_user")
    }

    /// Parameterized conversion to UserProfileInput with designated user_id
    pub fn to_user_profile_input_with_id(&self, user_id: &str) -> UserProfileInput {
        let display_name = self
            .self_profile
            .display_name
            .clone()
            .or_else(|| {
                self.self_profile
                    .discovered_attributes
                    .iter()
                    .find(|a| {
                        (a.dimension == "demographics" || a.dimension == "identity")
                            && (a.label.contains("ชื่อ") || a.label.to_lowercase().contains("name"))
                    })
                    .map(|a| a.value.clone())
            })
            .unwrap_or_else(|| "Member".into());
        let age = self
            .self_profile
            .age
            .or_else(|| {
                self.self_profile
                    .discovered_attributes
                    .iter()
                    .find(|a| {
                        a.dimension == "demographics"
                            && (a.label.contains("อายุ") || a.label.to_lowercase().contains("age"))
                    })
                    .and_then(|a| {
                        a.value
                            .chars()
                            .filter(|c| c.is_ascii_digit())
                            .collect::<String>()
                            .parse::<u32>()
                            .ok()
                    })
            })
            .map(|a| a.clamp(18, 120) as u8)
            .unwrap_or(25);
        let gender_str = self.self_profile.gender.clone().or_else(|| {
            self.self_profile
                .discovered_attributes
                .iter()
                .find(|a| {
                    a.dimension == "demographics"
                        && (a.label.contains("เพศ") || a.label.to_lowercase().contains("gender"))
                })
                .map(|a| a.value.clone())
        });
        let gender = match gender_str.as_deref().map(|s| s.to_lowercase()).as_deref() {
            Some("male") | Some("man") | Some("ผู้ชาย") | Some("ชาย") | Some("ผช") => {
                Gender::Male
            }
            Some("female") | Some("woman") | Some("ผู้หญิง") | Some("หญิง") | Some("ผญ") => {
                Gender::Female
            }
            Some("non-binary") | Some("nonbinary") | Some("นอนไบนารี") => {
                Gender::NonBinary
            }
            _ => Gender::Any,
        };
        let location = self
            .self_profile
            .country
            .clone()
            .or_else(|| {
                self.self_profile
                    .discovered_attributes
                    .iter()
                    .find(|a| {
                        (a.dimension == "demographics" || a.dimension == "location")
                            && (a.label.contains("ประเทศ")
                                || a.label.contains("ที่อยู่")
                                || a.label.to_lowercase().contains("location"))
                    })
                    .map(|a| a.value.clone())
            })
            .unwrap_or_else(|| "Thailand".into());

        // 1. Synthesize LifestyleHobbies Aspect
        let mut lifestyle_parts = Vec::new();
        for triple in &self.self_profile.gumo_triples {
            if triple.durability == Durability::Transient {
                continue;
            }
            if !triple.predicate_path.is_empty() || triple.leaf_detail.is_some() {
                let path_str = triple.predicate_path.join(" > ");
                let item = match (&triple.leaf_detail, triple.predicate_path.is_empty()) {
                    (Some(leaf), false) => format!("{} ({})", path_str, leaf),
                    (Some(leaf), true) => leaf.clone(),
                    (None, _) => path_str,
                };
                lifestyle_parts.push(format!("{:?}: {}", triple.auxiliary, item));
            }
        }
        for aio in &self.self_profile.lifestyle_aio {
            if !aio.raw_mention.is_empty() {
                lifestyle_parts.push(aio.raw_mention.clone());
            }
        }
        for attr in &self.self_profile.discovered_attributes {
            if matches!(
                attr.dimension.to_lowercase().as_str(),
                "lifestyle"
                    | "pet"
                    | "habit"
                    | "hobby"
                    | "food"
                    | "cultural_taste"
                    | "travel"
                    | "sports"
                    | "activity"
            ) {
                lifestyle_parts.push(format!("{}: {}", attr.label, attr.value));
            }
        }
        for t in &self.self_profile.traits {
            if matches!(
                t.attribute.as_str(),
                "hobby"
                    | "drinking"
                    | "smoking"
                    | "exercise"
                    | "pet_affinity"
                    | "food"
                    | "travel"
                    | "music"
                    | "schedule"
            ) {
                lifestyle_parts.push(format!("{}: {}", t.attribute, t.value));
            }
        }
        let lifestyle_hobbies = if lifestyle_parts.is_empty() {
            self.lifestyle_aspect_preview
                .clone()
                .unwrap_or_else(|| "Active and balanced lifestyle".into())
        } else {
            lifestyle_parts.join(", ")
        };

        // 2. Synthesize PersonalityValues Aspect
        let mut psych_parts = Vec::new();
        if let Some(mbti) = &self.self_profile.mbti {
            psych_parts.push(format!("MBTI: {mbti}"));
        }
        if let Some(psych) = &self.self_profile.psychometrics {
            for facet in &psych.neo_pi_r_facets {
                psych_parts.push(format!("{:?} {:?}", facet.direction, facet.facet));
            }
            for hex in &psych.hexaco_honesty_humility {
                psych_parts.push(format!("{:?} {:?}", hex.direction, hex.facet));
            }
            if let Some(readiness) = &psych.relationship_readiness {
                if let Some(ctx) = &readiness.mating_context {
                    psych_parts.push(format!("Intent: {ctx}"));
                }
            }
        }
        for val in &self.self_profile.schwartz_values {
            psych_parts.push(format!("{:?} ({:?})", val.value_name, val.stance));
        }
        if let Some(cult) = &self.self_profile.cultural_capital {
            psych_parts.push(format!("Habitus: {:?}", cult.habitus));
            for cap in &cult.embodied_capital {
                psych_parts.push(cap.clone());
            }
        }
        for attr in &self.self_profile.discovered_attributes {
            if matches!(
                attr.dimension.to_lowercase().as_str(),
                "personality"
                    | "values"
                    | "mindset"
                    | "intellect"
                    | "philosophy"
                    | "communication"
                    | "education"
            ) {
                psych_parts.push(format!("{}: {}", attr.label, attr.value));
            }
        }
        for t in &self.self_profile.traits {
            if matches!(
                t.attribute.as_str(),
                "values" | "social_style" | "communication"
            ) {
                psych_parts.push(format!("{}: {}", t.attribute, t.value));
            }
        }
        let personality_values = if psych_parts.is_empty() {
            self.personality_aspect_preview
                .clone()
                .unwrap_or_else(|| "Warm and genuine personality".into())
        } else {
            psych_parts.join(", ")
        };

        // 3. Synthesize IdealPartnerCriteria Aspect
        let mut criteria_parts = Vec::new();
        for attr in &self.partner_preferences.discovered_attributes {
            criteria_parts.push(format!(
                "[{:?}] {}: {}",
                attr.filter_type, attr.label, attr.value
            ));
        }
        for c in &self.partner_preferences.criteria {
            criteria_parts.push(format!("{}: {}", c.attribute, c.value));
        }
        for ism in &self.partner_preferences.ism_criteria {
            criteria_parts.push(format!(
                "{:?}: {} {}",
                ism.ism_category, ism.attribute_name, ism.desired_value
            ));
        }
        for dm in &self.partner_preferences.dealmakers {
            criteria_parts.push(format!(
                "Dealmaker ({}): {}",
                dm.attribute_name, dm.desired_value
            ));
        }
        for db in &self.partner_preferences.dealbreakers {
            criteria_parts.push(format!(
                "Dealbreaker ({}): {}",
                db.attribute_name, db.desired_value
            ));
        }
        let ideal_partner_criteria = if criteria_parts.is_empty() {
            "Looking for mutual emotional connection".into()
        } else {
            criteria_parts.join("; ")
        };

        // 4. Extract and Aggregate Hashtags
        let mut tags = Vec::new();
        for attr in &self.self_profile.discovered_attributes {
            if let Some(path) = &attr.ontology_path {
                for part in path.split('/') {
                    let clean = part.trim().to_lowercase();
                    if !clean.is_empty() {
                        let tag = format!("#{clean}");
                        if !tags.contains(&tag) {
                            tags.push(tag);
                        }
                    }
                }
            }
            let clean_val = attr.value.trim().replace(' ', "");
            if !clean_val.is_empty() && clean_val.chars().count() <= 20 && !clean_val.contains('.')
            {
                let tag = format!("#{}", clean_val.to_lowercase());
                if !tags.contains(&tag) {
                    tags.push(tag);
                }
            }
        }
        for t in &self.self_profile.traits {
            let val = t.value.trim().trim_start_matches("avoid:").to_lowercase();
            if !val.is_empty() {
                let formatted = if val.starts_with('#') {
                    val
                } else {
                    format!("#{val}")
                };
                if !tags.contains(&formatted) {
                    tags.push(formatted);
                }
            }
        }
        for aio in &self.self_profile.lifestyle_aio {
            for p in &aio.ontology_path {
                let clean = p.trim().to_lowercase();
                if !clean.is_empty() {
                    let formatted = if clean.starts_with('#') {
                        clean
                    } else {
                        format!("#{clean}")
                    };
                    if !tags.contains(&formatted) {
                        tags.push(formatted);
                    }
                }
            }
        }
        if let Some(psych) = &self.self_profile.psychometrics {
            for f in &psych.neo_pi_r_facets {
                if f.direction == FacetDirection::High {
                    let formatted = format!("#{:?}", f.facet).to_lowercase();
                    if !tags.contains(&formatted) {
                        tags.push(formatted);
                    }
                }
            }
        }

        // 5. Populate HardFilterMetadata
        let metadata = crate::domain::rag_chunks::extract_hard_filter_metadata(self);

        UserProfileInput {
            user_id: user_id.to_string(),
            display_name,
            age,
            gender,
            location,
            lifestyle_hobbies,
            personality_values,
            ideal_partner_criteria,
            tags,
            metadata,
        }
    }

    /// Zero-parameter conversion to exactly 4 multi-aspect ProfileChunk instances
    pub fn to_profile_chunks(&self) -> Vec<ProfileChunk> {
        self.to_profile_chunks_with_id("persona_user")
    }

    /// Parameterized conversion to exactly 4 multi-aspect ProfileChunk instances
    pub fn to_profile_chunks_with_id(&self, user_id: &str) -> Vec<ProfileChunk> {
        let input = self.to_user_profile_input_with_id(user_id);
        decompose_user_profile(&input)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScoreComponent {
    pub direction: String,
    pub attribute: String,
    pub desired: String,
    pub actual: Option<String>,
    pub status: String,
    pub score: f64,
    pub weight: f64,
    pub evidence: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScoreThresholds {
    pub primary: f64,
    pub also_like: f64,
}
impl Default for ScoreThresholds {
    fn default() -> Self {
        Self {
            primary: 70.0,
            also_like: 40.0,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PairScore {
    pub match_percent: f64,
    pub forward_percent: f64,
    pub reverse_percent: f64,
    pub coverage: f64,
    pub reason: String,
    pub components: Vec<ScoreComponent>,
    pub thresholds: ScoreThresholds,
    pub tier: String,
}

fn allowed(attribute: &str) -> bool {
    let a = attribute.trim();
    if a.is_empty() || a.chars().count() > 100 {
        return false;
    }
    let lower = a.to_lowercase();
    if lower.starts_with("inferred_")
        || lower.contains("income")
        || lower.contains("salary")
        || lower.contains("net_worth")
        || lower.contains("religion")
        || lower.contains("ethnicity")
        || lower.contains("caste")
        || lower.contains("medical")
        || lower.contains("disease")
        || lower.contains("sexual_orientation")
    {
        return false;
    }
    true
}
fn clean(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
/// A small auditable alias set, not an inferred psychological or social classification.
pub fn normalize_value(attribute: &str, value: &str) -> String {
    let v = clean(value);
    match (attribute, v.as_str()) {
        ("gender", "woman" | "women" | "female" | "ผู้หญิง" | "หญิง" | "ผญ") => {
            "female".into()
        }
        ("gender", "man" | "men" | "male" | "ผู้ชาย" | "ชาย" | "ผช") => {
            "male".into()
        }
        ("gender", "nonbinary" | "non binary" | "นอนไบนารี") => {
            "non-binary".into()
        }
        ("country", "ไทย" | "ประเทศไทย" | "thailand" | "thai") => {
            "thailand".into()
        }
        ("country", "ญี่ปุ่น" | "ประเทศญี่ปุ่น" | "japan") => {
            "japan".into()
        }
        ("country", "สิงคโปร์" | "singapore") => "singapore".into(),
        ("country", "usa" | "us" | "america" | "united states" | "อเมริกา" | "สหรัฐอเมริกา") => {
            "united states".into()
        }
        (
            "smoking",
            "no"
            | "never"
            | "non-smoker"
            | "nonsmoker"
            | "non smoker"
            | "ไม่สูบ"
            | "ไม่สูบบุหรี่"
            | "ไม่เอาคนสูบบุหรี่"
            | "ไม่เอาคนสูบ"
            | "no smokers",
        ) => "never".into(),
        ("smoking", "yes" | "smoker" | "สูบบุหรี่" | "สูบ") => "yes".into(),
        ("drinking", "no" | "never" | "ไม่ดื่ม" | "ไม่ดื่มเหล้า" | "ไม่ดื่มแอลกอฮอล์" | "sober") => {
            "never".into()
        }
        (
            "relationship_goal",
            "serious" | "long term" | "long-term" | "จริงจัง" | "ความสัมพันธ์จริงจัง",
        ) => "long_term".into(),
        (_, "cat" | "cats" | "แมว" | "รักแมว" | "เลี้ยงแมว" | "cat lover" | "love cats") => {
            "cat".into()
        }
        (_, "dog" | "dogs" | "หมา" | "สุนัข" | "รักหมา" | "เลี้ยงหมา" | "dog lover" | "love dogs") => {
            "dog".into()
        }
        (_, "pets" | "pet" | "animals" | "สัตว์เลี้ยง" | "รักสัตว์" | "pet lover") => {
            "pets".into()
        }
        (_, "wine" | "ไวน์" | "ดื่มไวน์") => "wine".into(),
        (_, "beer" | "เบียร์" | "ดื่มเบียร์") => "beer".into(),
        (_, "craft beer" | "คราฟต์เบียร์" | "craft ipa") => {
            "craft_beer".into()
        }
        (_, "natural wine" | "ไวน์ธรรมชาติ") => "natural_wine".into(),
        (
            _,
            "liquor"
            | "เหล้า"
            | "กินเหล้า"
            | "ดื่มเหล้า"
            | "ดื่มแอลกอฮอล์"
            | "spirits"
            | "whiskey"
            | "whisky"
            | "alcohol",
        ) => "alcohol_general".into(),
        (_, "coffee" | "กาแฟ" | "กาแฟดริป" | "drip coffee") => {
            "coffee".into()
        }
        (_, "running" | "run" | "วิ่ง" | "วิ่งมาราธอน") => {
            "running".into()
        }
        (_, "gym" | "weight training" | "เวท" | "เข้ายิม" | "ยิม") => {
            "gym".into()
        }
        (_, "sports" | "sport" | "exercise" | "กีฬา" | "เล่นกีฬา" | "ออกกำลังกาย") => {
            "sports".into()
        }
        (_, "hiking" | "เดินป่า") => "hiking".into(),
        (_, "reading" | "อ่านหนังสือ") => "reading".into(),
        (_, "cooking" | "ทำอาหาร") => "cooking".into(),
        _ => v,
    }
}
/// Paths are server-owned. LLM-provided graph paths never affect scores.
pub fn ontology_path(value: &str) -> Vec<String> {
    let parts: &[&str] = match normalize_value("hobby", value).as_str() {
        "pets" => &["Lifestyle", "PetsAndNature", "CompanionAnimals"],
        "cat" => &["Lifestyle", "PetsAndNature", "CompanionAnimals", "Cat"],
        "dog" => &["Lifestyle", "PetsAndNature", "CompanionAnimals", "Dog"],
        "wine" => &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol", "Wine"],
        "natural_wine" => &[
            "Lifestyle",
            "FoodAndDining",
            "Beverages",
            "Alcohol",
            "Wine",
            "NaturalWine",
        ],
        "beer" => &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol", "Beer"],
        "craft_beer" => &[
            "Lifestyle",
            "FoodAndDining",
            "Beverages",
            "Alcohol",
            "Beer",
            "CraftBeer",
        ],
        "alcohol_general" => &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol"],
        "coffee" => &[
            "Lifestyle",
            "FoodAndDining",
            "Beverages",
            "NonAlcohol",
            "Coffee",
        ],
        "cooking" => &["Lifestyle", "FoodAndDining", "Cooking"],
        "sports" => &["Lifestyle", "Sports"],
        "running" => &["Lifestyle", "Sports", "Endurance", "Running"],
        "gym" => &["Lifestyle", "Sports", "Strength", "Gym"],
        "hiking" => &["Lifestyle", "TravelAndOutdoors", "Nature", "Hiking"],
        "reading" => &["Lifestyle", "HomeAndIntellectual", "Reading"],
        _ => &[],
    };
    parts.iter().map(|s| (*s).into()).collect()
}
pub fn wu_palmer(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let depth = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    if depth <= 1 {
        return 0.0;
    }
    2.0 * depth as f64 / (a.len() + b.len()) as f64
}

/// Dual-Layer Relatedness: 0.60 * Sim_WP(path_a, path_b) + 0.40 * cos(v_A, v_B)
pub fn dual_layer_relatedness(
    path_a: &[String],
    vibe_a: Option<&TasteVibeVector>,
    path_b: &[String],
    vibe_b: Option<&TasteVibeVector>,
    alpha: Option<f64>,
) -> f64 {
    let wp = wu_palmer(path_a, path_b);
    match (vibe_a, vibe_b) {
        (Some(va), Some(vb)) => TasteVibeVector::dual_layer_relatedness(wp, va, vb, alpha),
        _ => wp,
    }
}

pub fn source_has(source: &str, fragment: &str) -> bool {
    let source = source.to_lowercase();
    let fragment = fragment.trim().to_lowercase();
    if fragment.is_empty() {
        return false;
    }
    source.match_indices(&fragment).any(|(start, _)| {
        let end = start + fragment.len();
        // English tokens require boundaries (male must not match female).
        let left_ok = !fragment
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
            || start == 0
            || !source[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric());
        let right_ok = !fragment
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric())
            || end == source.len()
            || !source[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric());
        left_ok && right_ok
    })
}
fn value_supported(attribute: &str, value: &str, evidence: &str) -> bool {
    let value = value.strip_prefix("avoid:").unwrap_or(value);
    if scalar_supported(attribute, value, evidence) {
        return true;
    }
    let aliases = [
        "cat",
        "cats",
        "แมว",
        "รักแมว",
        "เลี้ยงแมว",
        "cat lover",
        "love cats",
        "dog",
        "dogs",
        "หมา",
        "สุนัข",
        "รักหมา",
        "เลี้ยงหมา",
        "dog lover",
        "love dogs",
        "pets",
        "pet",
        "animals",
        "สัตว์เลี้ยง",
        "รักสัตว์",
        "pet lover",
        "wine",
        "ไวน์",
        "ดื่มไวน์",
        "beer",
        "เบียร์",
        "ดื่มเบียร์",
        "craft beer",
        "คราฟต์เบียร์",
        "craft ipa",
        "natural wine",
        "ไวน์ธรรมชาติ",
        "coffee",
        "กาแฟ",
        "กาแฟดริป",
        "drip coffee",
        "running",
        "run",
        "วิ่ง",
        "วิ่งมาราธอน",
        "gym",
        "weight training",
        "เวท",
        "เข้ายิม",
        "ยิม",
        "sports",
        "sport",
        "exercise",
        "กีฬา",
        "เล่นกีฬา",
        "ออกกำลังกาย",
        "hiking",
        "เดินป่า",
        "reading",
        "อ่านหนังสือ",
        "cooking",
        "ทำอาหาร",
        "no",
        "never",
        "non-smoker",
        "nonsmoker",
        "non smoker",
        "ไม่สูบ",
        "ไม่สูบบุหรี่",
        "ไม่เอาคนสูบบุหรี่",
        "ไม่เอาคนสูบ",
        "no smokers",
        "yes",
        "smoker",
        "สูบบุหรี่",
        "สูบ",
        "ไม่ดื่ม",
        "ไม่ดื่มเหล้า",
        "ไม่ดื่มแอลกอฮอล์",
        "sober",
        "serious",
        "long term",
        "long-term",
        "จริงจัง",
        "ความสัมพันธ์จริงจัง",
    ];
    aliases.iter().any(|alias| {
        source_has(evidence, alias)
            && normalize_value(attribute, alias) == normalize_value(attribute, value)
    })
}
fn scalar_supported(attribute: &str, value: &str, source: &str) -> bool {
    if source_has(source, value) {
        return true;
    }
    // Alias normalization is allowed only when a literal equivalent occurs in this input.
    let aliases: &[&str] = match attribute {
        "gender" => &[
            "female",
            "woman",
            "women",
            "male",
            "man",
            "men",
            "ผู้หญิง",
            "ผู้ชาย",
            "หญิง",
            "ชาย",
            "ผญ",
            "ผช",
            "non-binary",
            "นอนไบนารี",
        ],
        "country" => &[
            "Thailand",
            "ไทย",
            "ประเทศไทย",
            "Japan",
            "ญี่ปุ่น",
            "Singapore",
            "สิงคโปร์",
            "United States",
            "USA",
            "อเมริกา",
        ],
        _ => &[],
    };
    aliases.iter().any(|a| {
        source_has(source, a) && normalize_value(attribute, a) == normalize_value(attribute, value)
    })
}
fn contains_age(source: &str, age: u32) -> bool {
    let age = age.to_string();
    source
        .split(|c: char| !c.is_ascii_digit())
        .any(|word| word == age)
}
/// Reject fabricated evidence/ownership rather than silently accepting provider output.
pub fn validate_persona(
    persona: &mut Persona,
    self_prompt: &str,
    partner_prompt: &str,
) -> Result<(), String> {
    if !(1..=3).contains(&persona.schema_version) {
        return Err("Unsupported persona schema version".into());
    }
    if self_prompt.trim().is_empty()
        || self_prompt.chars().count() > 6000
        || partner_prompt.chars().count() > 6000
    {
        return Err("Both narratives must contain 1–6000 characters".into());
    }
    if partner_prompt.trim().is_empty()
        && (!persona.partner_preferences.criteria.is_empty()
            || !persona.partner_preferences.discovered_attributes.is_empty()
            || !persona.partner_preferences.ism_criteria.is_empty()
            || !persona.partner_preferences.dealmakers.is_empty()
            || !persona.partner_preferences.dealbreakers.is_empty()
            || persona
                .partner_preferences
                .hard_filters
                .as_ref()
                .is_some_and(|f| {
                    f.target_gender.is_some()
                        || f.min_age.is_some()
                        || f.max_age.is_some()
                        || f.location.is_some()
                        || f.smoking.is_some()
                        || f.drinking.is_some()
                        || f.intent.is_some()
                }))
    {
        return Err("Missing partner story must not create invented preferences".into());
    }
    if persona.self_profile.traits.len() > 64
        || persona.self_profile.gumo_triples.len() > 64
        || persona.self_profile.schwartz_values.len() > 32
        || persona.self_profile.lifestyle_aio.len() > 64
        || persona.partner_preferences.criteria.len() > 32
        || persona.partner_preferences.ism_criteria.len() > 32
        || persona.partner_preferences.dealmakers.len() > 32
        || persona.partner_preferences.dealbreakers.len() > 32
        || persona.follow_up_questions.len() > 2
    {
        return Err("Extraction exceeded bounded profile limits".into());
    }
    if let Some(age) = persona.self_profile.age {
        if !(18..=120).contains(&age) || !contains_age(self_prompt, age) {
            return Err("Age must be explicitly stated in the self narrative and be 18–120".into());
        }
    }
    let p = &mut persona.self_profile;
    for (attribute, value) in [
        ("display_name", &mut p.display_name),
        ("gender", &mut p.gender),
        ("country", &mut p.country),
        ("education", &mut p.education),
        ("occupation", &mut p.occupation),
        ("mbti", &mut p.mbti),
    ] {
        if let Some(text) = value {
            if text.trim().is_empty()
                || text.chars().count() > 200
                || !scalar_supported(attribute, text, self_prompt)
            {
                return Err(format!(
                    "{attribute} needs literal evidence from the self narrative"
                ));
            }
            *text = if matches!(attribute, "gender" | "country") {
                normalize_value(attribute, text)
            } else {
                text.trim().to_owned()
            };
            if attribute == "mbti" {
                *text = text.to_uppercase();
                let letters: Vec<char> = text.chars().collect();
                if letters.len() != 4
                    || !"IE".contains(letters[0])
                    || !"NS".contains(letters[1])
                    || !"FT".contains(letters[2])
                    || !"JP".contains(letters[3])
                {
                    return Err("MBTI must be a self-reported four-letter type".into());
                }
            }
        }
    }
    // Open-ended discovered attributes validation (Self)
    for attr in &p.discovered_attributes {
        if !allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension))
        {
            return Err("Prohibited sensitive or inferred attribute".into());
        }
        if source_has(partner_prompt, &attr.evidence) && !source_has(self_prompt, &attr.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        if !attr.evidence.is_empty() && !source_has(self_prompt, &attr.evidence) {
            return Err(
                "Trait requires bounded confidence and evidence owned by the self narrative".into(),
            );
        }
        if attr.evidence.chars().count() > 600 {
            return Err("Trait evidence is too long".into());
        }
        if !attr.confidence.is_finite() || !(0.0..=1.0).contains(&attr.confidence) {
            return Err(
                "Trait requires bounded confidence and evidence owned by the self narrative".into(),
            );
        }
        if attr.value.trim().is_empty() || attr.label.trim().is_empty() {
            return Err("Discovered attribute requires non-empty label and value".into());
        }
    }

    for t in &mut p.traits {
        t.attribute = clean(&t.attribute);
        if !allowed(&t.attribute) {
            return Err("Unsupported trait attribute".into());
        }
        if source_has(partner_prompt, &t.evidence) && !source_has(self_prompt, &t.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        if t.value.trim().is_empty()
            || t.value.chars().count() > 200
            || !source_has(self_prompt, &t.evidence)
            || !t.confidence.is_finite()
            || !(0.0..=1.0).contains(&t.confidence)
        {
            return Err(
                "Trait requires bounded confidence and evidence owned by the self narrative".into(),
            );
        }
        if t.evidence.chars().count() > 600 {
            return Err("Trait evidence is too long".into());
        }
        if !value_supported(&t.attribute, &t.value, &t.evidence) {
            return Err("Trait value needs explicit support in its quoted evidence".into());
        }
        // Prevent canonical positive tags from being assigned to obvious explicit negation.
        let ev = clean(&t.evidence);
        let negative = [
            "ไม่ชอบ",
            "ไม่รัก",
            "ไม่เลี้ยง",
            "เกลียด",
            "do not like",
            "don't like",
            "dislike",
            "hate ",
            "not a fan",
        ]
        .iter()
        .any(|s| ev.contains(s));
        if negative && !t.value.starts_with("avoid:") {
            return Err("Negated traits must preserve avoid: polarity".into());
        }
        t.value = normalize_value(&t.attribute, &t.value);
        t.ontology_path = ontology_path(&t.value);
    }

    // Layer 1: GUMO Triples Validation
    for g in &p.gumo_triples {
        if source_has(partner_prompt, &g.evidence) && !source_has(self_prompt, &g.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        if !source_has(self_prompt, &g.evidence) {
            return Err("GUMO triple requires evidence owned by the self narrative".into());
        }
        if g.evidence.chars().count() > 600 {
            return Err("GUMO triple evidence is too long".into());
        }
        if !g.confidence.is_finite() || !(0.0..=1.0).contains(&g.confidence) {
            return Err("GUMO triple confidence must be between 0.0 and 1.0".into());
        }
    }

    // Layer 2: Psychometrics Validation
    if let Some(ref psych) = p.psychometrics {
        for f in &psych.neo_pi_r_facets {
            if source_has(partner_prompt, &f.evidence) && !source_has(self_prompt, &f.evidence) {
                return Err("Preference ownership violation: partner narrative evidence found in self profile".into());
            }
            if !source_has(self_prompt, &f.evidence) {
                return Err("NEO facet requires evidence owned by the self narrative".into());
            }
            if f.evidence.chars().count() > 600 {
                return Err("NEO facet evidence is too long".into());
            }
            if !f.confidence.is_finite() || !(0.0..=1.0).contains(&f.confidence) {
                return Err("NEO facet confidence must be between 0.0 and 1.0".into());
            }
        }
        for h in &psych.hexaco_honesty_humility {
            if source_has(partner_prompt, &h.evidence) && !source_has(self_prompt, &h.evidence) {
                return Err("Preference ownership violation: partner narrative evidence found in self profile".into());
            }
            if !source_has(self_prompt, &h.evidence) {
                return Err("HEXACO facet requires evidence owned by the self narrative".into());
            }
            if h.evidence.chars().count() > 600 {
                return Err("HEXACO facet evidence is too long".into());
            }
            if !h.confidence.is_finite() || !(0.0..=1.0).contains(&h.confidence) {
                return Err("HEXACO facet confidence must be between 0.0 and 1.0".into());
            }
        }
        if let Some(ref readiness) = psych.relationship_readiness {
            if let Some(ref ev) = readiness.evidence {
                if source_has(partner_prompt, ev) && !source_has(self_prompt, ev) {
                    return Err("Preference ownership violation: partner narrative evidence found in self profile".into());
                }
                if !source_has(self_prompt, ev) {
                    return Err(
                        "Relationship readiness requires evidence owned by the self narrative"
                            .into(),
                    );
                }
            }
        }
    }

    // Layer 3: Schwartz Values Validation
    for v in &p.schwartz_values {
        if source_has(partner_prompt, &v.evidence) && !source_has(self_prompt, &v.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        if !source_has(self_prompt, &v.evidence) {
            return Err("Schwartz value requires evidence owned by the self narrative".into());
        }
        if v.evidence.chars().count() > 600 {
            return Err("Schwartz value evidence is too long".into());
        }
        if !v.confidence.is_finite() || !(0.0..=1.0).contains(&v.confidence) {
            return Err("Schwartz value confidence must be between 0.0 and 1.0".into());
        }
    }

    // Layer 4: AIO Lifestyle Validation
    for a in &mut p.lifestyle_aio {
        if source_has(partner_prompt, &a.evidence) && !source_has(self_prompt, &a.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        if !source_has(self_prompt, &a.evidence) {
            return Err("AIO item requires evidence owned by the self narrative".into());
        }
        if a.evidence.chars().count() > 600 {
            return Err("AIO item evidence is too long".into());
        }
        if a.ontology_path.is_empty() {
            a.ontology_path = ontology_path(&a.raw_mention);
        }
    }

    // Open-ended discovered attributes validation (Partner)
    for attr in &persona.partner_preferences.discovered_attributes {
        if !allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension))
        {
            return Err("Prohibited sensitive or inferred attribute".into());
        }
        if source_has(self_prompt, &attr.evidence) && !source_has(partner_prompt, &attr.evidence) {
            return Err(
                "Preference ownership violation: self narrative evidence found in partner preferences"
                    .into(),
            );
        }
        if !attr.evidence.is_empty() && !source_has(partner_prompt, &attr.evidence) {
            return Err(
                "Criteria require allowed attributes, finite weights and evidence owned by the partner narrative".into(),
            );
        }
        if attr.evidence.chars().count() > 600 {
            return Err("Criterion evidence is too long".into());
        }
        if !attr.confidence.is_finite() || !(0.0..=1.0).contains(&attr.confidence) {
            return Err(
                "Criteria require allowed attributes, finite weights and evidence owned by the partner narrative".into(),
            );
        }
        if attr.value.trim().is_empty() || attr.label.trim().is_empty() {
            return Err("Discovered attribute requires non-empty label and value".into());
        }
    }

    // Baseline Partner Criteria Validation
    for c in &mut persona.partner_preferences.criteria {
        c.attribute = clean(&c.attribute);
        c.kind = clean(&c.kind);
        if !allowed(&c.attribute)
            || !matches!(c.kind.as_str(), "hard" | "soft")
            || !c.weight.is_finite()
            || c.weight <= 0.0
            || c.weight > 1.0
            || c.evidence.chars().count() > 600
            || c.value.chars().count() > 200
        {
            return Err("Criteria require allowed attributes, finite weights and evidence owned by the partner narrative".into());
        }
        if source_has(self_prompt, &c.evidence) && !source_has(partner_prompt, &c.evidence) {
            return Err("Preference ownership violation: self narrative evidence found in partner preferences".into());
        }
        if !source_has(partner_prompt, &c.evidence) {
            return Err("Criteria require allowed attributes, finite weights and evidence owned by the partner narrative".into());
        }
        if c.value.trim().is_empty() && c.min.is_none() && c.max.is_none() {
            return Err("Criterion needs a value or numeric range".into());
        }
        if c.min.is_some_and(|x| !x.is_finite())
            || c.max.is_some_and(|x| !x.is_finite())
            || matches!((c.min,c.max),(Some(a),Some(b)) if a>b)
        {
            return Err("Invalid criterion range".into());
        }
        if c.attribute != "age" && (c.min.is_some() || c.max.is_some()) {
            return Err("Only explicit age ranges are supported".into());
        }
        if c.attribute == "age" {
            for bound in [c.min, c.max].into_iter().flatten() {
                if !(18.0..=120.0).contains(&bound)
                    || bound.fract() != 0.0
                    || !contains_age(partner_prompt, bound as u32)
                {
                    return Err(
                        "Age constraints must be explicit integers between 18 and 120".into(),
                    );
                }
            }
        }
        if c.min.is_none()
            && c.max.is_none()
            && !value_supported(&c.attribute, &c.value, &c.evidence)
        {
            return Err("Preference value needs explicit support in its quoted evidence".into());
        }
        c.value = normalize_value(&c.attribute, &c.value);
    }

    // Layers 5 & 6: ISM Criteria Validation
    for ism in &persona.partner_preferences.ism_criteria {
        if source_has(self_prompt, &ism.evidence) && !source_has(partner_prompt, &ism.evidence) {
            return Err("Preference ownership violation: self narrative evidence found in partner preferences".into());
        }
        if !source_has(partner_prompt, &ism.evidence) {
            return Err("ISM criterion requires evidence owned by the partner narrative".into());
        }
        if ism.evidence.chars().count() > 600 {
            return Err("ISM criterion evidence is too long".into());
        }
        if !ism.importance_weight.is_finite() || ism.importance_weight <= 0.0 {
            return Err("ISM criterion importance weight must be positive".into());
        }
    }

    // Dealmakers Validation
    for dm in &persona.partner_preferences.dealmakers {
        if source_has(self_prompt, &dm.evidence) && !source_has(partner_prompt, &dm.evidence) {
            return Err("Preference ownership violation: self narrative evidence found in partner preferences".into());
        }
        if !source_has(partner_prompt, &dm.evidence) {
            return Err("Dealmaker requires evidence owned by the partner narrative".into());
        }
        if dm.evidence.chars().count() > 600 {
            return Err("Dealmaker evidence is too long".into());
        }
        if !dm.importance_weight.is_finite() || dm.importance_weight <= 0.0 {
            return Err("Dealmaker importance weight must be positive".into());
        }
    }

    // Dealbreakers Validation
    for db in &persona.partner_preferences.dealbreakers {
        if source_has(self_prompt, &db.evidence) && !source_has(partner_prompt, &db.evidence) {
            return Err("Preference ownership violation: self narrative evidence found in partner preferences".into());
        }
        if !source_has(partner_prompt, &db.evidence) {
            return Err("Dealbreaker requires evidence owned by the partner narrative".into());
        }
        if db.evidence.chars().count() > 600 {
            return Err("Dealbreaker evidence is too long".into());
        }
        if !db.importance_weight.is_finite() || db.importance_weight <= 0.0 {
            return Err("Dealbreaker importance weight must be positive".into());
        }
        if !db.asymmetric_penalty_multiplier.is_finite() || db.asymmetric_penalty_multiplier <= 0.0
        {
            return Err("Dealbreaker asymmetric penalty multiplier must be positive".into());
        }
    }

    if persona
        .follow_up_questions
        .iter()
        .any(|q| q.trim().is_empty() || q.chars().count() > 300)
    {
        return Err("Follow-up questions must be short".into());
    }
    Ok(())
}

#[derive(Clone)]
struct Actual {
    value: String,
    confidence: f64,
    evidence: Option<String>,
    vibe: Option<TasteVibeVector>,
}
fn actual_values(p: &SelfProfile, attribute: &str) -> Vec<Actual> {
    let scalar = match attribute {
        "age" => p.age.map(|x| x.to_string()),
        "gender" => p.gender.clone(),
        "country" => p.country.clone(),
        "education" => p.education.clone(),
        "occupation" => p.occupation.clone(),
        "mbti" => p.mbti.clone(),
        _ => None,
    };
    if let Some(value) = scalar {
        return vec![Actual {
            value,
            confidence: 1.0,
            evidence: None,
            vibe: None,
        }];
    }
    let mut results: Vec<Actual> = p
        .traits
        .iter()
        .filter(|t| t.attribute == attribute && t.confidence.is_finite() && t.confidence > 0.0)
        .map(|t| Actual {
            value: t.value.clone(),
            confidence: t.confidence.clamp(0.0, 1.0),
            evidence: Some(t.evidence.clone()),
            vibe: t.taste_vibe.clone(),
        })
        .collect();
    if results.is_empty() {
        for a in &p.discovered_attributes {
            let matches = a.dimension.eq_ignore_ascii_case(attribute)
                || a.label.eq_ignore_ascii_case(attribute);
            if matches && a.confidence.is_finite() && a.confidence > 0.0 {
                results.push(Actual {
                    value: a.value.clone(),
                    confidence: a.confidence.clamp(0.0, 1.0),
                    evidence: Some(a.evidence.clone()),
                    vibe: a.vibe_vector.as_ref().map(|v| TasteVibeVector {
                        aesthetic_craft: v.get(0).copied().unwrap_or(0.5) as f64,
                        social_energy: v.get(1).copied().unwrap_or(0.5) as f64,
                        status_luxury: v.get(2).copied().unwrap_or(0.5) as f64,
                        omnivore_openness: v.get(3).copied().unwrap_or(0.5) as f64,
                    }),
                });
            }
        }
    }
    results
}
fn similarity(c: &Criterion, actual: &Actual, hard: bool) -> f64 {
    if c.attribute == "age" {
        let Ok(age) = actual.value.parse::<f64>() else {
            return 0.0;
        };
        if c.min.is_some_and(|min| age < min) || c.max.is_some_and(|max| age > max) {
            return 0.0;
        }
        if c.min.is_none() && c.max.is_none() {
            return if c.value.parse::<f64>().ok() == Some(age) {
                1.0
            } else {
                0.0
            };
        }
        return 1.0;
    }
    let desired = normalize_value(&c.attribute, &c.value);
    let observed = normalize_value(&c.attribute, &actual.value);
    if desired == observed {
        return 1.0;
    }
    if desired.starts_with("avoid:") || observed.starts_with("avoid:") {
        return 0.0;
    }
    if !matches!(
        c.attribute.as_str(),
        "hobby" | "pet_affinity" | "exercise" | "drinking" | "food" | "travel" | "music"
    ) {
        return 0.0;
    }
    let a = ontology_path(&desired);
    let b = ontology_path(&observed);
    if hard {
        // An explicitly broad requirement accepts descendants, never siblings.
        return if !a.is_empty() && b.starts_with(&a) {
            1.0
        } else {
            0.0
        };
    }
    // Dual-layer relatedness: 0.60 * ontology (Wu & Palmer) + 0.40 * taste-vibe cosine
    // whenever both sides carry a vibe vector.
    dual_layer_relatedness(
        &a,
        c.preferred_vibe.as_ref(),
        &b,
        actual.vibe.as_ref(),
        None,
    )
}
fn discovered_attribute_similarity(pref: &DiscoveredAttribute, cand: &DiscoveredAttribute) -> f64 {
    let p_val = clean(&pref.value);
    let c_val = clean(&cand.value);

    // 1. Exact or normalized value equality
    if !p_val.is_empty() && !c_val.is_empty() {
        if p_val == c_val {
            return 1.0;
        }
        // Substring / token inclusion (e.g. "วิ่ง" and "วิ่งมาราธอน", or "แมว" and "รักแมว")
        if (p_val.chars().count() >= 2 && c_val.chars().count() >= 2)
            && (p_val.contains(&c_val) || c_val.contains(&p_val))
        {
            return 0.9;
        }
    }

    // 2. Ontology path similarity (Wu & Palmer and dual-layer relatedness)
    if let (Some(path_a_str), Some(path_b_str)) = (&pref.ontology_path, &cand.ontology_path) {
        if path_a_str == path_b_str {
            return 1.0;
        }
        let segs_a: Vec<String> = path_a_str
            .split(['/', '>'])
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        let segs_b: Vec<String> = path_b_str
            .split(['/', '>'])
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        if !segs_a.is_empty() && !segs_b.is_empty() {
            let vibe_a = pref.vibe_vector.as_ref().map(|va| TasteVibeVector {
                aesthetic_craft: va.get(0).copied().unwrap_or(0.5) as f64,
                social_energy: va.get(1).copied().unwrap_or(0.5) as f64,
                status_luxury: va.get(2).copied().unwrap_or(0.5) as f64,
                omnivore_openness: va.get(3).copied().unwrap_or(0.5) as f64,
            });
            let vibe_b = cand.vibe_vector.as_ref().map(|vb| TasteVibeVector {
                aesthetic_craft: vb.get(0).copied().unwrap_or(0.5) as f64,
                social_energy: vb.get(1).copied().unwrap_or(0.5) as f64,
                status_luxury: vb.get(2).copied().unwrap_or(0.5) as f64,
                omnivore_openness: vb.get(3).copied().unwrap_or(0.5) as f64,
            });
            let score =
                dual_layer_relatedness(&segs_a, vibe_a.as_ref(), &segs_b, vibe_b.as_ref(), None);
            if score > 0.0 {
                return score;
            }
        }
    }

    // 3. Label match with partial value overlap
    let p_lbl = clean(&pref.label);
    let c_lbl = clean(&cand.label);
    if !p_lbl.is_empty() && p_lbl == c_lbl {
        if !p_val.is_empty() && !c_val.is_empty() {
            let p_words: Vec<&str> = p_val.split_whitespace().collect();
            let c_words: Vec<&str> = c_val.split_whitespace().collect();
            if p_words.iter().any(|w| c_words.contains(w)) {
                return 0.8;
            }
        }
        return 0.5;
    }

    0.0
}

struct Direction {
    score: f64,
    covered: f64,
    total: f64,
    components: Vec<ScoreComponent>,
}

fn direction(prefs: &PartnerPreferences, profile: &SelfProfile, label: &str) -> Option<Direction> {
    let mut result = Direction {
        score: 0.0,
        covered: 0.0,
        total: 0.0,
        components: vec![],
    };
    for c in &prefs.criteria {
        if !c.weight.is_finite()
            || c.weight <= 0.0
            || c.weight > 1.0
            || !allowed(&c.attribute)
            || !matches!(c.kind.as_str(), "hard" | "soft")
        {
            return None;
        }
        let values = actual_values(profile, &c.attribute);
        let hard = c.kind == "hard";
        let best = values
            .iter()
            .map(|a| (a, similarity(c, a, hard)))
            .max_by(|(a, x), (b, y)| (x * a.confidence).total_cmp(&(y * b.confidence)));
        if hard && best.is_none_or(|(a, s)| s < 1.0 || a.confidence < 0.8) {
            return None;
        }
        let score = best.map(|(a, s)| s * a.confidence).unwrap_or(0.0);
        // Missing evidence remains in denominator; adding vague criteria cannot inflate coverage.
        let coverage = best.map(|(a, _)| a.confidence).unwrap_or(0.0);
        // Hard requirements govern eligibility, never inflate alignment percentages.
        if !hard {
            result.total += c.weight;
            result.covered += c.weight * coverage;
            result.score += c.weight * score;
        }
        result.components.push(ScoreComponent {
            direction: label.into(),
            attribute: c.attribute.clone(),
            desired: if c.value.is_empty() {
                format!(
                    "{}–{}",
                    c.min.map(|n| n.to_string()).unwrap_or_else(|| "any".into()),
                    c.max.map(|n| n.to_string()).unwrap_or_else(|| "any".into())
                )
            } else {
                c.value.clone()
            },
            actual: best.map(|(a, _)| a.value.clone()),
            status: if hard {
                "required_pass"
            } else if best.is_none() {
                "missing"
            } else if score == 0.0 {
                "conflicting"
            } else if score >= 0.999 {
                "matched"
            } else {
                "related"
            }
            .into(),
            score: round(score * 100.0),
            weight: if hard { 0.0 } else { c.weight },
            evidence: best.and_then(|(a, _)| a.evidence.clone()),
        });
    }

    // 2. Process dynamic discovered_attributes (Schema v3 open-ended preference nodes)
    for pref in &prefs.discovered_attributes {
        if prefs
            .criteria
            .iter()
            .any(|c| c.attribute.eq_ignore_ascii_case(&pref.label))
        {
            continue;
        }

        let best_node_match = profile
            .discovered_attributes
            .iter()
            .filter(|c| c.confidence.is_finite() && c.confidence > 0.0)
            .map(|c| {
                let sim = discovered_attribute_similarity(pref, c);
                (c, sim)
            })
            .max_by(|(c1, s1), (c2, s2)| {
                let conf1 = c1.confidence.clamp(0.0, 1.0);
                let conf2 = c2.confidence.clamp(0.0, 1.0);
                (s1 * conf1).total_cmp(&(s2 * conf2))
            });

        let scalar_match = match pref.label.to_lowercase().as_str() {
            "gender" | "เพศ" | "เพศที่มองหา" => {
                profile.gender.as_ref().map(|g| {
                    let sim = if clean(g) == clean(&pref.value) {
                        1.0
                    } else {
                        0.0
                    };
                    (g.clone(), sim)
                })
            }
            "age" | "อายุ" => profile.age.map(|a| {
                let sim = if let Ok(desired) = pref.value.parse::<u32>() {
                    if desired == a {
                        1.0
                    } else {
                        0.0
                    }
                } else {
                    1.0
                };
                (a.to_string(), sim)
            }),
            _ => None,
        };

        let fallback_match = if best_node_match.is_none()
            || best_node_match.map(|(_, s)| s <= 0.0).unwrap_or(true)
        {
            let actuals = actual_values(profile, &pref.label);
            actuals
                .into_iter()
                .filter(|a| a.confidence > 0.0)
                .map(|a| {
                    let a_val = clean(&a.value);
                    let p_val = clean(&pref.value);
                    let val_sim = if a_val == p_val {
                        1.0
                    } else if a_val.len() >= 2
                        && p_val.len() >= 2
                        && (a_val.contains(&p_val) || p_val.contains(&a_val))
                    {
                        0.8
                    } else {
                        0.3
                    };
                    (a.value, a.evidence, val_sim, a.confidence)
                })
                .max_by(|(_, _, s1, c1), (_, _, s2, c2)| (s1 * c1).total_cmp(&(s2 * c2)))
        } else {
            None
        };

        let (cand_val, cand_evidence, similarity, cand_conf) = if let Some((c, s)) = best_node_match
        {
            if s > 0.0 {
                (
                    Some(c.value.clone()),
                    Some(c.evidence.clone()),
                    s,
                    c.confidence.clamp(0.0, 1.0),
                )
            } else if let Some((s_val, s_sim)) = scalar_match {
                (Some(s_val), None, s_sim, 1.0)
            } else if let Some((fb_val, fb_ev, fb_sim, fb_conf)) = fallback_match {
                (Some(fb_val), fb_ev, fb_sim, fb_conf.clamp(0.0, 1.0))
            } else {
                (None, None, 0.0, 0.0)
            }
        } else if let Some((s_val, s_sim)) = scalar_match {
            (Some(s_val), None, s_sim, 1.0)
        } else if let Some((fb_val, fb_ev, fb_sim, fb_conf)) = fallback_match {
            (Some(fb_val), fb_ev, fb_sim, fb_conf.clamp(0.0, 1.0))
        } else {
            (None, None, 0.0, 0.0)
        };

        if pref.filter_type == AttributeFilterType::Dealbreaker {
            let violated = similarity >= 0.8;
            if violated {
                result.score /= 3.0; // Asymmetric penalty
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: pref.label.clone(),
                    desired: format!("avoid {}", pref.value),
                    actual: cand_val,
                    status: "dealbreaker_violation".into(),
                    score: 0.0,
                    weight: 3.0,
                    evidence: cand_evidence,
                });
            } else {
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: pref.label.clone(),
                    desired: format!("avoid {}", pref.value),
                    actual: None,
                    status: "required_pass".into(),
                    score: 100.0,
                    weight: 0.0,
                    evidence: None,
                });
            }
        } else {
            let base_weight = if pref.confidence.is_finite() && pref.confidence > 0.0 {
                pref.confidence.clamp(0.1, 1.0)
            } else {
                1.0
            };
            let weight = if pref.filter_type == AttributeFilterType::Dealmaker {
                base_weight * 1.2
            } else {
                base_weight
            };

            let score = similarity * cand_conf;
            let coverage = if similarity > 0.0 { cand_conf } else { 0.0 };

            result.total += weight;
            result.covered += weight * coverage;
            result.score += weight * score;

            let status = if score >= 0.99 {
                "matched"
            } else if score >= 0.4 {
                "related"
            } else if cand_val.is_none() || score == 0.0 {
                "missing"
            } else {
                "conflicting"
            };

            result.components.push(ScoreComponent {
                direction: label.into(),
                attribute: pref.label.clone(),
                desired: pref.value.clone(),
                actual: cand_val,
                status: status.into(),
                score: round(score * 100.0),
                weight: round(weight),
                evidence: cand_evidence,
            });
        }
    }

    // Only dealbreakers whose attribute is actually observable from stated evidence can
    // change eligibility. Unobservable red-flag labels never become silent inferences.
    for breaker in &prefs.dealbreakers {
        let Some(attribute) = observable_dealbreaker(&breaker.attribute_name) else {
            continue;
        };
        let values = actual_values(profile, attribute);
        let observed = values
            .iter()
            .filter(|a| a.confidence >= 0.8)
            .max_by(|a, b| a.confidence.total_cmp(&b.confidence));
        let violated = observed.is_some_and(|a| normalize_value(attribute, &a.value) == "yes");
        match breaker.filter_type {
            FilterSeverity::HardDisqualifier => {
                if violated || observed.is_none() {
                    return None;
                }
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: attribute.into(),
                    desired: format!("avoid {}", breaker.attribute_name),
                    actual: observed.map(|a| a.value.clone()),
                    status: "required_pass".into(),
                    score: 0.0,
                    weight: 0.0,
                    evidence: observed.and_then(|a| a.evidence.clone()),
                });
            }
            FilterSeverity::SoftDealbreaker if violated => {
                // Prospect-theory asymmetry: a violation costs more than a matching
                // positive is worth. The multiplier is bounded so one flag cannot zero a pair.
                let multiplier = breaker.asymmetric_penalty_multiplier.clamp(1.0, 5.0);
                result.score /= multiplier;
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: attribute.into(),
                    desired: format!("avoid {}", breaker.attribute_name),
                    actual: observed.map(|a| a.value.clone()),
                    status: "dealbreaker_violation".into(),
                    score: 0.0,
                    weight: round(multiplier),
                    evidence: observed.and_then(|a| a.evidence.clone()),
                });
            }
            _ => {}
        }
    }

    if result.total > 0.0 {
        result.score /= result.total;
    }
    Some(result)
}

/// Map a dealbreaker label to a self-profile attribute the user can actually state.
/// Labels such as "arrogance" or "hostility" are intentionally excluded: inferring them
/// from prose would violate the anti-stereotype rule.
fn observable_dealbreaker(name: &str) -> Option<&'static str> {
    match name {
        "smoking" => Some("smoking"),
        _ => None,
    }
}
fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}
/// A zero score in either direction yields zero reciprocal score.
pub fn harmonic_mean(a: f64, b: f64) -> f64 {
    if !a.is_finite() || !b.is_finite() || a <= 0.0 || b <= 0.0 {
        0.0
    } else {
        2.0 * a * b / (a + b)
    }
}
/// `None` means the pair is ineligible (including unknown hard requirements).
/// Below-threshold eligible pairs remain inspectable but should not be recommended.
pub fn score_pair(viewer: &Persona, candidate: &Persona) -> Option<PairScore> {
    if !(1..=3).contains(&viewer.schema_version) || !(1..=3).contains(&candidate.schema_version) {
        return None;
    }
    let forward = direction(
        &viewer.partner_preferences,
        &candidate.self_profile,
        "you_to_them",
    )?;
    let reverse = direction(
        &candidate.partner_preferences,
        &viewer.self_profile,
        "them_to_you",
    )?;
    let percent = if forward.total > 0.0 && reverse.total > 0.0 {
        round(100.0 * harmonic_mean(forward.score, reverse.score))
    } else {
        0.0
    };
    let coverage = if forward.total + reverse.total > 0.0 {
        (forward.covered + reverse.covered) / (forward.total + reverse.total)
    } else {
        0.0
    };
    let thresholds = ScoreThresholds::default();
    let tier = if percent >= thresholds.primary {
        "primary"
    } else if percent >= thresholds.also_like {
        "also_like"
    } else {
        "below_threshold"
    };
    let mut components = forward.components;
    components.extend(reverse.components);
    let positive = components
        .iter()
        .filter(|c| c.score > 0.0)
        .map(|c| c.attribute.as_str())
        .collect::<Vec<_>>();
    let reason = if forward.total == 0.0 || reverse.total == 0.0 {
        "More preference evidence is needed to assess both directions; no reciprocal preference was assumed.".into()
    } else if positive.is_empty() {
        "No supported preference overlap was found in these narratives.".into()
    } else {
        format!("Evidence-backed overlap: {}. Score combines both people's stated preferences; it is not a probability of relationship success.",positive.join(", "))
    };
    Some(PairScore {
        match_percent: percent,
        forward_percent: round(forward.score * 100.0),
        reverse_percent: round(reverse.score * 100.0),
        coverage: round(coverage),
        reason,
        components,
        thresholds,
        tier: tier.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn criterion(attribute: &str, value: &str, kind: &str) -> Criterion {
        Criterion {
            attribute: attribute.into(),
            value: value.into(),
            kind: kind.into(),
            weight: 1.0,
            evidence: value.into(),
            min: None,
            max: None,
            ..Default::default()
        }
    }
    fn person(pet: &str, wants: &str) -> Persona {
        Persona {
            self_profile: SelfProfile {
                age: Some(30),
                traits: vec![EvidenceTrait {
                    attribute: "pet_affinity".into(),
                    value: pet.into(),
                    evidence: pet.into(),
                    confidence: 1.0,
                    ontology_path: vec![],
                    ..Default::default()
                }],
                ..Default::default()
            },
            partner_preferences: PartnerPreferences {
                criteria: vec![criterion("pet_affinity", wants, "soft")],
                ..Default::default()
            },
            ..Default::default()
        }
    }
    #[test]
    fn reciprocal_is_symmetric_and_harmonic() {
        let a = person("cat", "dog");
        let b = person("dog", "pets");
        let x = score_pair(&a, &b).unwrap();
        let y = score_pair(&b, &a).unwrap();
        assert_eq!(x.match_percent, y.match_percent);
        assert_eq!(x.forward_percent, y.reverse_percent);
        assert_eq!(harmonic_mean(1.0, 0.25), 0.4);
        assert!(harmonic_mean(1.0, 0.25) < 0.625);
    }
    #[test]
    fn hard_failure_and_unknown_apply_in_both_directions() {
        let mut a = person("cat", "cat");
        let mut b = person("dog", "cat");
        a.partner_preferences.criteria[0].kind = "hard".into();
        assert!(score_pair(&a, &b).is_none());
        b.self_profile.traits.clear();
        assert!(score_pair(&a, &b).is_none());
        a.partner_preferences.criteria[0].kind = "soft".into();
        b.partner_preferences.criteria = vec![criterion("gender", "female", "hard")];
        assert!(score_pair(&a, &b).is_none());
    }
    #[test]
    fn related_interests_are_explained_and_thresholded() {
        let a = person("cat", "cat");
        let b = person("dog", "dog");
        let s = score_pair(&a, &b).unwrap();
        assert_eq!(s.match_percent, 75.0);
        assert_eq!(s.tier, "primary");
        assert_eq!(s.components[0].status, "related");
        assert!(wu_palmer(&ontology_path("wine"), &ontology_path("beer")) > 0.0);
        assert_eq!(
            wu_palmer(&ontology_path("wine"), &ontology_path("running")),
            0.0
        );
    }
    #[test]
    fn taste_vibe_refines_related_interest_scores() {
        let mut a = person("cat", "dog");
        let mut b = person("dog", "pets");
        let vibe = TasteVibeVector::from_array([0.9, 0.2, 0.8, 0.7]);
        a.partner_preferences.criteria[0].preferred_vibe = Some(vibe.clone());
        b.self_profile.traits[0].taste_vibe = Some(vibe);
        let boosted = score_pair(&a, &b).unwrap();
        // Taxonomy alone gives 75% for cat/dog; a matching 4-D vibe raises that direction.
        assert!(boosted.forward_percent > 75.0);
        assert!(boosted.match_percent > 75.0);
    }
    #[test]
    fn observable_dealbreakers_are_asymmetric_and_hard_filters_exclude() {
        fn smoking_breaker(severity: FilterSeverity) -> MateCriterion {
            MateCriterion {
                attribute_name: "smoking".into(),
                desired_value: "avoid".into(),
                filter_type: severity,
                importance_weight: 1.0,
                asymmetric_penalty_multiplier: 3.0,
                ..Default::default()
            }
        }
        fn smoker() -> Persona {
            let mut p = person("cat", "cat");
            p.self_profile.traits.push(EvidenceTrait {
                attribute: "smoking".into(),
                value: "smoker".into(),
                evidence: "smoker".into(),
                confidence: 1.0,
                ..Default::default()
            });
            p
        }
        let mut viewer = person("cat", "cat");
        viewer.partner_preferences.dealbreakers =
            vec![smoking_breaker(FilterSeverity::SoftDealbreaker)];

        let penalized = score_pair(&viewer, &smoker()).unwrap();
        // 100% forward alignment divided by the 3x asymmetric penalty.
        assert!(penalized.forward_percent < 50.0);
        assert!(penalized
            .components
            .iter()
            .any(|c| c.status == "dealbreaker_violation"));

        viewer.partner_preferences.dealbreakers[0].filter_type = FilterSeverity::HardDisqualifier;
        assert!(score_pair(&viewer, &smoker()).is_none());
        // Unknown hard dealbreaker facts are not assumed to match.
        assert!(score_pair(&viewer, &person("cat", "cat")).is_none());
    }
    #[test]
    fn missing_soft_evidence_lowers_score_and_coverage() {
        let a = person("cat", "cat");
        let mut b = person("cat", "cat");
        b.partner_preferences
            .criteria
            .push(criterion("occupation", "Engineer", "soft"));
        let s = score_pair(&a, &b).unwrap();
        assert_eq!(s.match_percent, 66.67);
        assert_eq!(s.tier, "also_like");
        assert!(s.coverage < 1.0);
        assert!(s.components.iter().any(|c| c.status == "missing"));
        b.partner_preferences.criteria.clear();
        let s = score_pair(&a, &b).unwrap();
        assert_eq!(s.match_percent, 0.0);
        assert_eq!(s.reverse_percent, 0.0);
    }
    #[test]
    fn validation_enforces_source_ownership_and_replaces_graph_paths() {
        let mut a = person("cat", "dog");
        a.self_profile.age = None;
        a.self_profile.traits[0].ontology_path = vec!["Malicious".into()];
        validate_persona(&mut a, "I love my cat", "I would like someone with a dog").unwrap();
        assert_eq!(a.self_profile.traits[0].ontology_path, ontology_path("cat"));
        a.self_profile.traits[0].evidence = "dog".into();
        assert!(
            validate_persona(&mut a, "I love my cat", "I would like someone with a dog").is_err()
        );
    }
    #[test]
    fn negation_is_not_positive_affinity() {
        let mut a = person("cat", "dog");
        a.self_profile.age = None;
        a.self_profile.traits[0].evidence = "ไม่ชอบแมว".into();
        assert!(validate_persona(&mut a, "ฉันไม่ชอบแมว", "dog").is_err());
        a.self_profile.traits[0].value = "avoid:cat".into();
        validate_persona(&mut a, "ฉันไม่ชอบแมว", "dog").unwrap();
        assert_eq!(
            score_pair(&a, &person("dog", "cat"))
                .unwrap()
                .reverse_percent,
            0.0
        );
    }
    #[test]
    fn sensitive_inference_and_nonfinite_confidence_rejected() {
        let mut a = person("cat", "dog");
        a.self_profile.age = None;
        a.self_profile.traits[0].attribute = "inferred_income".into();
        assert!(validate_persona(&mut a, "cat", "dog").is_err());
        a.self_profile.traits[0].attribute = "pet_affinity".into();
        a.self_profile.traits[0].confidence = f64::NAN;
        assert!(validate_persona(&mut a, "cat", "dog").is_err());
    }
    #[test]
    fn exact_age_and_aliases_need_evidence() {
        let mut a = person("cat", "dog");
        a.self_profile.gender = Some("female".into());
        a.self_profile.country = Some("Thailand".into());
        validate_persona(&mut a, "ผู้หญิง อายุ 30 อยู่ประเทศไทย cat", "dog").unwrap();
        assert_eq!(a.self_profile.gender.as_deref(), Some("female"));
        assert_eq!(a.self_profile.country.as_deref(), Some("thailand"));
        a.self_profile.age = Some(31);
        assert!(validate_persona(&mut a, "ผู้หญิง อายุ 30 อยู่ประเทศไทย cat", "dog").is_err());
    }
    #[test]
    fn values_cannot_be_invented_from_unrelated_evidence() {
        let mut a = person("cat", "dog");
        a.self_profile.age = None;
        a.self_profile.traits[0].evidence = "I like dogs".into();
        assert!(validate_persona(&mut a, "I like dogs", "dog").is_err());
        assert!(!source_has("female", "male"));
        assert!(!scalar_supported("gender", "male", "I am female"));
        assert!(!source_has("cathedral", "cat"));
    }
    #[test]
    fn eligibility_alone_does_not_create_compatibility() {
        let mut a = person("cat", "cat");
        let mut b = person("cat", "cat");
        a.partner_preferences.criteria[0].kind = "hard".into();
        b.partner_preferences.criteria[0].kind = "hard".into();
        let score = score_pair(&a, &b).unwrap();
        assert_eq!(score.match_percent, 0.0);
        assert_eq!(score.coverage, 0.0);
        assert!(score
            .components
            .iter()
            .all(|c| c.status == "required_pass" && c.weight == 0.0));
    }

    #[test]
    fn test_gumo_triples_durability_and_serde() {
        assert!(Durability::Transient < Durability::Situational);
        assert!(Durability::Situational < Durability::Persistent);

        let json_str = r#"{
            "auxiliary": "hasInterest",
            "predicate_path": ["Lifestyle", "Beverage", "Wine", "NaturalWine"],
            "leaf_detail": "Pet Nat",
            "intensity": "HIGH",
            "durability": "PERSISTENT",
            "inference_type": "EXPLICIT",
            "confidence": 0.95,
            "evidence": "I love drinking natural wine"
        }"#;
        let triple: GumoTriple = serde_json::from_str(json_str).unwrap();
        assert_eq!(triple.auxiliary, GumoAuxiliary::HasInterest);
        assert_eq!(triple.durability, Durability::Persistent);
        assert_eq!(triple.intensity, RangeIntensity::High);
        assert_eq!(triple.leaf_detail.as_deref(), Some("Pet Nat"));
    }

    #[test]
    fn test_psychometrics_neo_pi_r_30_facets_and_hexaco() {
        let profile = PsychometricsProfile {
            neo_pi_r_facets: vec![
                NeoFacetScore {
                    domain: NeoDomain::Openness,
                    facet: NeoFacet::Aesthetics,
                    direction: FacetDirection::High,
                    confidence: 0.9,
                    evidence: "love art galleries".into(),
                },
                NeoFacetScore {
                    domain: NeoDomain::Conscientiousness,
                    facet: NeoFacet::Order,
                    direction: FacetDirection::Moderate,
                    confidence: 0.8,
                    evidence: "keep things tidy".into(),
                },
            ],
            hexaco_honesty_humility: vec![
                HexacoFacetScore {
                    facet: HexacoFacet::Sincerity,
                    direction: FacetDirection::High,
                    confidence: 0.95,
                    evidence: "always honest".into(),
                },
                HexacoFacetScore {
                    facet: HexacoFacet::GreedAvoidance,
                    direction: FacetDirection::High,
                    confidence: 0.85,
                    evidence: "don't care for luxury cars".into(),
                },
            ],
            relationship_readiness: Some(RelationshipReadiness {
                mating_context: Some("LONG_TERM_COMMITTED".into()),
                social_ratio: Some(0.4),
                evidence: Some("seeking serious life partner".into()),
            }),
        };

        let serialized = serde_json::to_string(&profile).unwrap();
        let deserialized: PsychometricsProfile = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized.neo_pi_r_facets.len(), 2);
        assert_eq!(deserialized.hexaco_honesty_humility.len(), 2);
        assert_eq!(deserialized.neo_pi_r_facets[0].facet, NeoFacet::Aesthetics);
        assert_eq!(
            deserialized.hexaco_honesty_humility[0].facet,
            HexacoFacet::Sincerity
        );
    }

    #[test]
    fn test_schwartz_19_values_angles_distance_and_stance() {
        let v_act = SchwartzValueType::SelfDirectionAction;
        let v_conf = SchwartzValueType::ConformityRules;
        let v_tht = SchwartzValueType::SelfDirectionThought;

        assert_eq!(v_act.angle_degrees(), 0.0);
        assert_eq!(v_conf.angle_degrees(), 180.0);
        assert_eq!(v_tht.angle_degrees(), 340.0);

        // Circular distance between 0 and 180 is 180
        assert_eq!(v_act.circular_distance(&v_conf), 180.0);
        // Cosine compatibility is -1.0 (diametrically opposed)
        assert!((v_act.circular_compatibility(&v_conf) - (-1.0)).abs() < 1e-6);

        // Circular distance between 0 and 340 is 20
        assert_eq!(v_act.circular_distance(&v_tht), 20.0);
        // Cosine compatibility is positive (~0.9397)
        assert!(v_act.circular_compatibility(&v_tht) > 0.93);

        // Quadrants
        assert_eq!(
            v_act.higher_order_quadrant(),
            HigherOrderValueQuadrant::OpennessToChange
        );
        assert_eq!(
            v_conf.higher_order_quadrant(),
            HigherOrderValueQuadrant::Conservation
        );
        assert_eq!(
            SchwartzValueType::Achievement.higher_order_quadrant(),
            HigherOrderValueQuadrant::SelfEnhancement
        );
        assert_eq!(
            SchwartzValueType::UniversalismConcern.higher_order_quadrant(),
            HigherOrderValueQuadrant::SelfTranscendence
        );

        // Stance
        let score = SchwartzValueScore {
            value_name: SchwartzValueType::SelfDirectionAction,
            stance: ValueStance::Constrained,
            confidence: 0.88,
            evidence: "feeling restricted at my current job".into(),
        };
        assert_eq!(score.stance, ValueStance::Constrained);
    }

    #[test]
    fn test_taste_vibe_vector_and_dual_layer_relatedness() {
        // Test array deserialization (from project spec)
        let array_json = r#"[0.85, 0.25, 0.40, 0.85]"#;
        let vibe_arr: TasteVibeVector = serde_json::from_str(array_json).unwrap();
        assert_eq!(vibe_arr.aesthetic_craft, 0.85);
        assert_eq!(vibe_arr.social_energy, 0.25);
        assert_eq!(vibe_arr.status_luxury, 0.40);
        assert_eq!(vibe_arr.omnivore_openness, 0.85);

        // Test object deserialization
        let obj_json = r#"{"aesthetic_craft": 0.80, "social_energy": 0.30, "status_luxury": 0.35, "omnivore_openness": 0.90}"#;
        let vibe_obj: TasteVibeVector = serde_json::from_str(obj_json).unwrap();
        assert_eq!(vibe_obj.aesthetic_craft, 0.80);

        // Cosine similarity
        let sim = vibe_arr.cosine_similarity(&vibe_obj);
        assert!(
            sim > 0.98,
            "Highbrow/Omnivore craft taste vectors must have near-1.0 cosine similarity: {}",
            sim
        );

        // Dual-layer relatedness (Natural Wine vs Craft Beer)
        let wine_path = ontology_path("wine");
        let beer_path = ontology_path("beer");
        let wp = wu_palmer(&wine_path, &beer_path);
        assert!(wp > 0.0);

        let rel = TasteVibeVector::dual_layer_relatedness(wp, &vibe_arr, &vibe_obj, Some(0.60));
        assert!(
            rel > 0.70,
            "Wine vs Beer vibe bridge should exceed 0.70 relatedness, got {}",
            rel
        );
    }

    #[test]
    fn test_mate_selection_criteria_and_asymmetric_penalty() {
        let ism = IsmCriterion {
            ism_category: IsmCategory::WarmthTrust,
            attribute_name: "emotional_stability".into(),
            desired_value: "calm and supportive".into(),
            importance_weight: 1.0,
            evidence: "want someone warm and supportive".into(),
        };
        assert_eq!(ism.ism_category, IsmCategory::WarmthTrust);

        let factor_warmth = CsajbokFactor::Warmth;
        assert!(factor_warmth.is_dealmaker());
        assert!(!factor_warmth.is_dealbreaker());
        assert!(!factor_warmth.is_red_flag());

        let factor_abusive = CsajbokFactor::Abusive;
        assert!(!factor_abusive.is_dealmaker());
        assert!(factor_abusive.is_dealbreaker());
        assert!(!factor_abusive.is_red_flag());

        let factor_clingy = CsajbokFactor::Clingy;
        assert!(!factor_clingy.is_dealmaker());
        assert!(!factor_clingy.is_dealbreaker());
        assert!(factor_clingy.is_red_flag());

        // Asymmetric penalty multiplier
        let db = MateCriterion {
            target_dimension: "IsmMateCriteria".into(),
            attribute_name: "temper".into(),
            desired_value: "non-hostile".into(),
            filter_type: FilterSeverity::SoftDealbreaker,
            ism_category: Some(IsmCategory::WarmthTrust),
            csajbok_factor: Some(CsajbokFactor::Hostile),
            importance_weight: 1.0,
            asymmetric_penalty_multiplier: 3.0,
            evidence: "no angry or hostile people".into(),
            ..Default::default()
        };
        assert_eq!(db.asymmetric_penalty_multiplier, 3.0);
    }

    #[test]
    fn test_strict_preference_ownership_isolation() {
        let self_text = "ชื่อแอน ผู้หญิง อายุ 28 อยู่ประเทศไทย ชอบอ่านหนังสือและดื่มชา";
        let partner_text = "อยากเจอผู้ชายอายุ 28 ถึง 35 ปี ที่รักสัตว์และชอบออกกำลังกาย";

        // Case 1: Valid dual-prompt persona
        let mut p = Persona {
            schema_version: 2,
            self_profile: SelfProfile {
                display_name: Some("แอน".into()),
                gender: Some("female".into()),
                age: Some(28),
                country: Some("Thailand".into()),
                traits: vec![EvidenceTrait {
                    attribute: "hobby".into(),
                    value: "reading".into(),
                    evidence: "อ่านหนังสือ".into(),
                    confidence: 1.0,
                    ontology_path: vec![],
                    ..Default::default()
                }],
                ..Default::default()
            },
            partner_preferences: PartnerPreferences {
                criteria: vec![
                    Criterion {
                        attribute: "gender".into(),
                        value: "male".into(),
                        kind: "hard".into(),
                        weight: 1.0,
                        evidence: "ผู้ชาย".into(),
                        ..Default::default()
                    },
                    Criterion {
                        attribute: "pet_affinity".into(),
                        value: "pets".into(),
                        kind: "soft".into(),
                        weight: 1.0,
                        evidence: "รักสัตว์".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(validate_persona(&mut p, self_text, partner_text).is_ok());

        // Case 2: Self profile has evidence appearing ONLY in partner narrative
        let mut p_leak_partner_to_self = p.clone();
        p_leak_partner_to_self
            .self_profile
            .traits
            .push(EvidenceTrait {
                attribute: "hobby".into(),
                value: "exercise".into(),
                evidence: "ออกกำลังกาย".into(), // Only in partner_text!
                confidence: 1.0,
                ontology_path: vec![],
                ..Default::default()
            });
        let err =
            validate_persona(&mut p_leak_partner_to_self, self_text, partner_text).unwrap_err();
        assert!(
            err.contains(
                "Preference ownership violation: partner narrative evidence found in self profile"
            ),
            "Expected partner->self violation, got: {}",
            err
        );

        // Case 3: Partner preference has evidence appearing ONLY in self narrative
        let mut p_leak_self_to_partner = p.clone();
        p_leak_self_to_partner
            .partner_preferences
            .criteria
            .push(Criterion {
                attribute: "hobby".into(),
                value: "reading".into(),
                kind: "soft".into(),
                weight: 1.0,
                evidence: "อ่านหนังสือ".into(), // Only in self_text!
                ..Default::default()
            });
        let err =
            validate_persona(&mut p_leak_self_to_partner, self_text, partner_text).unwrap_err();
        assert!(err.contains("Preference ownership violation: self narrative evidence found in partner preferences"), "Expected self->partner violation, got: {}", err);
    }

    #[test]
    fn test_backward_compatibility_v1_and_v2_json() {
        // Legacy v1 JSON (no 6-layer fields)
        let v1_json = r#"{
            "schema_version": 1,
            "self_profile": {
                "display_name": "Bob",
                "age": 30,
                "gender": "male",
                "country": "Thailand",
                "traits": [
                    {
                        "attribute": "pet_affinity",
                        "value": "dog",
                        "evidence": "I have a golden retriever",
                        "confidence": 0.95
                    }
                ]
            },
            "partner_preferences": {
                "criteria": [
                    {
                        "attribute": "pet_affinity",
                        "value": "pets",
                        "kind": "soft",
                        "weight": 1.0,
                        "evidence": "likes animals"
                    }
                ]
            },
            "follow_up_questions": []
        }"#;

        let persona_v1: Persona = serde_json::from_str(v1_json).unwrap();
        assert_eq!(persona_v1.schema_version, 1);
        assert_eq!(persona_v1.self_profile.display_name.as_deref(), Some("Bob"));
        assert!(persona_v1.self_profile.gumo_triples.is_empty());
        assert!(persona_v1.partner_preferences.dealbreakers.is_empty());

        // V2 Persona
        let mut persona_v2 = persona_v1.clone();
        persona_v2.schema_version = 2;
        persona_v2.self_profile.gumo_triples.push(GumoTriple {
            auxiliary: GumoAuxiliary::HasInterest,
            predicate_path: vec!["Lifestyle".into(), "Pets".into(), "Dog".into()],
            leaf_detail: Some("Golden Retriever".into()),
            intensity: RangeIntensity::High,
            durability: Durability::Persistent,
            inference_type: InferenceType::Explicit,
            confidence: 0.95,
            evidence: "I have a golden retriever".into(),
        });

        // score_pair succeeds across v1 and v2 personas
        let pair_score = score_pair(&persona_v1, &persona_v2);
        assert!(pair_score.is_some());
    }

    #[test]
    fn test_persona_to_user_profile_input_and_profile_chunks() {
        let persona = Persona {
            schema_version: 2,
            self_profile: SelfProfile {
                display_name: Some("Maya".into()),
                age: Some(27),
                gender: Some("female".into()),
                country: Some("Bangkok, Thailand".into()),
                mbti: Some("ENFP".into()),
                traits: vec![EvidenceTrait {
                    attribute: "hobby".into(),
                    value: "climbing".into(),
                    evidence: "rock climbing".into(),
                    confidence: 0.95,
                    ontology_path: vec!["Lifestyle".into(), "Sports".into()],
                    ..Default::default()
                }],
                gumo_triples: vec![
                    GumoTriple {
                        auxiliary: GumoAuxiliary::HasInterest,
                        predicate_path: vec![
                            "Lifestyle".into(),
                            "Coffee".into(),
                            "SpecialtyCoffee".into(),
                        ],
                        leaf_detail: Some("Drip Coffee".into()),
                        intensity: RangeIntensity::High,
                        durability: Durability::Persistent,
                        inference_type: InferenceType::Explicit,
                        confidence: 0.9,
                        evidence: "drip coffee lover".into(),
                    },
                    GumoTriple {
                        auxiliary: GumoAuxiliary::HasState,
                        predicate_path: vec!["Mood".into(), "TiredToday".into()],
                        leaf_detail: None,
                        intensity: RangeIntensity::Low,
                        durability: Durability::Transient, // Must be omitted from permanent chunks!
                        inference_type: InferenceType::Explicit,
                        confidence: 0.7,
                        evidence: "a bit tired today".into(),
                    },
                ],
                schwartz_values: vec![SchwartzValueScore {
                    value_name: SchwartzValueType::SelfDirectionAction,
                    stance: ValueStance::Attained,
                    confidence: 0.9,
                    evidence: "freedom to explore".into(),
                }],
                lifestyle_aio: vec![AioItem {
                    category: AioCategory::Activity,
                    dimension: Some(AioDimension::Hobbies),
                    raw_mention: "Bouldering weekends".into(),
                    ontology_path: vec!["Sports".into(), "Climbing".into()],
                    vibe_vector: None,
                    evidence: "Bouldering weekends".into(),
                }],
                ..Default::default()
            },
            partner_preferences: PartnerPreferences {
                criteria: vec![Criterion {
                    attribute: "gender".into(),
                    value: "male".into(),
                    kind: "hard".into(),
                    weight: 1.0,
                    evidence: "looking for a man".into(),
                    ..Default::default()
                }],
                ism_criteria: vec![IsmCriterion {
                    ism_category: IsmCategory::WarmthTrust,
                    attribute_name: "kindness".into(),
                    desired_value: "gentle and patient".into(),
                    importance_weight: 1.0,
                    evidence: "gentle and patient".into(),
                }],
                dealmakers: vec![MateCriterion {
                    target_dimension: "LifestyleAio".into(),
                    attribute_name: "active".into(),
                    desired_value: "likes outdoors".into(),
                    filter_type: FilterSeverity::SoftDealmaker,
                    importance_weight: 1.0,
                    evidence: "likes outdoors".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        };

        // Conversion to UserProfileInput
        let input = persona.to_user_profile_input();
        assert_eq!(input.display_name, "Maya");
        assert_eq!(input.age, 27);
        assert_eq!(input.gender, Gender::Female);
        assert!(input.lifestyle_hobbies.contains("SpecialtyCoffee"));
        // Transient triple must NOT appear in lifestyle text
        assert!(!input.lifestyle_hobbies.contains("TiredToday"));
        assert!(input.personality_values.contains("ENFP"));
        assert!(input.personality_values.contains("SelfDirectionAction"));
        assert!(input.ideal_partner_criteria.contains("WarmthTrust"));

        // Conversion to exactly 4 ProfileChunk instances
        let chunks = persona.to_profile_chunks();
        assert_eq!(chunks.len(), 4);
        assert_eq!(
            chunks[0].aspect,
            crate::domain::rag_chunks::ChunkAspect::LifestyleHobbies
        );
        assert_eq!(
            chunks[1].aspect,
            crate::domain::rag_chunks::ChunkAspect::PersonalityValues
        );
        assert_eq!(
            chunks[2].aspect,
            crate::domain::rag_chunks::ChunkAspect::IdealPartnerCriteria
        );
        assert_eq!(
            chunks[3].aspect,
            crate::domain::rag_chunks::ChunkAspect::SynthesizedPersonaTags
        );

        // Verify contextual prefix formatting
        assert!(chunks[0]
            .contextual_text
            .starts_with("[Aspect: Lifestyle & Hobbies | Profile: Maya, Age: 27, Gender: Female"));
        assert!(chunks[3].contextual_text.starts_with(
            "[Aspect: Synthesized Persona Tags | Profile: Maya, Age: 27, Gender: Female"
        ));
    }
}
