//! Culture for evidence-backed personas.
use super::defaults::default_vibe;
use serde::{Deserialize, Serialize};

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
