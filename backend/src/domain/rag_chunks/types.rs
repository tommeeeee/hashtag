//! Core RAG profile chunk and demographic filter types.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChunkAspect {
    #[serde(alias = "LifestyleHobbies", alias = "lifestyle_hobbies")]
    LifestyleHobbies,
    #[serde(alias = "PersonalityValues", alias = "personality_values")]
    PersonalityValues,
    #[serde(alias = "IdealPartnerCriteria", alias = "ideal_partner_criteria")]
    IdealPartnerCriteria,
    #[serde(alias = "SynthesizedPersonaTags", alias = "synthesized_persona_tags")]
    SynthesizedPersonaTags,
}

impl ChunkAspect {
    pub fn as_str(&self) -> &'static str {
        match self {
            ChunkAspect::LifestyleHobbies => "lifestyle_hobbies",
            ChunkAspect::PersonalityValues => "personality_values",
            ChunkAspect::IdealPartnerCriteria => "ideal_partner_criteria",
            ChunkAspect::SynthesizedPersonaTags => "synthesized_persona_tags",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ChunkAspect::LifestyleHobbies => "Lifestyle & Hobbies",
            ChunkAspect::PersonalityValues => "Personality & Values",
            ChunkAspect::IdealPartnerCriteria => "Ideal Partner Criteria",
            ChunkAspect::SynthesizedPersonaTags => "Synthesized Persona Tags",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gender {
    #[serde(
        alias = "Male",
        alias = "male",
        alias = "MALE",
        alias = "man",
        alias = "guy"
    )]
    Male,
    #[serde(
        alias = "Female",
        alias = "female",
        alias = "FEMALE",
        alias = "woman",
        alias = "girl"
    )]
    Female,
    #[serde(
        alias = "NonBinary",
        alias = "non_binary",
        alias = "nonbinary",
        alias = "Non-Binary"
    )]
    NonBinary,
    #[serde(
        alias = "Any",
        alias = "any",
        alias = "ANY",
        alias = "all",
        alias = "All"
    )]
    Any,
}

impl Gender {
    pub fn as_str(&self) -> &'static str {
        match self {
            Gender::Male => "Male",
            Gender::Female => "Female",
            Gender::NonBinary => "NonBinary",
            Gender::Any => "Any",
        }
    }

    pub fn matches(&self, other: &Gender) -> bool {
        match (self, other) {
            (Gender::Any, _) | (_, Gender::Any) => true,
            (a, b) => a == b,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Intent {
    #[serde(alias = "Dating", alias = "dating")]
    Dating,
    #[serde(
        alias = "SeriousRelationship",
        alias = "serious_relationship",
        alias = "serious",
        alias = "Serious"
    )]
    SeriousRelationship,
    #[serde(
        alias = "Friendship",
        alias = "friendship",
        alias = "friends",
        alias = "Friends"
    )]
    Friendship,
    #[serde(alias = "Networking", alias = "networking")]
    Networking,
    #[serde(alias = "Casual", alias = "casual")]
    Casual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HabitStatus {
    #[serde(alias = "Never", alias = "never", alias = "NEVER")]
    Never,
    #[serde(
        alias = "Socially",
        alias = "socially",
        alias = "occasional",
        alias = "Occasionally"
    )]
    Socially,
    #[serde(
        alias = "Regularly",
        alias = "regularly",
        alias = "often",
        alias = "Often"
    )]
    Regularly,
    #[serde(
        alias = "DoesNotMatter",
        alias = "does_not_matter",
        alias = "any",
        alias = "Any"
    )]
    DoesNotMatter,
}

impl HabitStatus {
    pub fn is_compatible_with(&self, preference: &HabitStatus) -> bool {
        match preference {
            HabitStatus::DoesNotMatter => true,
            HabitStatus::Never => matches!(self, HabitStatus::Never),
            HabitStatus::Socially => matches!(self, HabitStatus::Never | HabitStatus::Socially),
            HabitStatus::Regularly => true,
        }
    }
}

/// Dynamic dealbreaker constraint discovered by LLM
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DynamicDealbreaker {
    pub dimension: String, // e.g. "smoking", "drinking", "pet", "diet", "lifestyle", "career"
    pub label: String,     // e.g. "สูบบุหรี่", "ดื่มสุรา", "สัตว์เลี้ยง", "อาหาร"
    pub forbidden_value: String, // e.g. "สูบ", "ดื่มหนัก", "สุนัข", "เนื้อสัตว์"
    pub ontology_path: Option<String>, // e.g. "lifestyle/habits/smoking"
    pub tolerance: f32,    // 0.0 = strict rejection
}

/// Visual Archetypes & Phenotype classification derived from Fast Vision (FairFace) + Multimodal LLM
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct VisualProfileMetadata {
    pub primary_race: Option<String>, // e.g. "East Asian", "Southeast Asian", "White"
    pub archetypes: Vec<String>,      // e.g. ["หนุ่มตี๋", "โอปป้า", "สาวหมวย", "สาวแซ่บ", "หน้าอินเตอร์"]
    pub vibes: Vec<String>,           // e.g. ["confident", "cute", "minimal_cafe", "sporty"]
    pub aesthetic_style: Option<String>, // e.g. "korean_clean", "bold_sexy", "minimal_cafe"
    pub skin_tone_desc: Option<String>, // e.g. "fair", "warm_tan", "golden"
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct HardFilterMetadata {
    pub target_gender: Option<Gender>,
    pub min_age: Option<u8>,
    pub max_age: Option<u8>,
    pub location: Option<String>,
    pub max_distance_km: Option<f64>,
    pub intent: Option<Intent>,
    pub smoking: Option<HabitStatus>,
    pub drinking: Option<HabitStatus>,
    #[serde(default)]
    pub dynamic_dealbreakers: Vec<DynamicDealbreaker>,
    #[serde(default)]
    pub visual_profile: Option<VisualProfileMetadata>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileChunk {
    pub chunk_id: String,
    pub user_id: String,
    pub aspect: ChunkAspect,
    pub contextual_text: String,
    pub raw_text: String,
    pub hashtags: Vec<String>,
    pub metadata: HardFilterMetadata,
    pub embedding: Option<Vec<f32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfileInput {
    pub user_id: String,
    pub display_name: String,
    pub age: u8,
    pub gender: Gender,
    pub location: String,
    pub lifestyle_hobbies: String,
    pub personality_values: String,
    pub ideal_partner_criteria: String,
    pub tags: Vec<String>,
    pub metadata: HardFilterMetadata,
}
