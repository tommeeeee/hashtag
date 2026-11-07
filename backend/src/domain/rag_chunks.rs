use serde::{Deserialize, Serialize};

use crate::domain::persona::{AttributeFilterType, GumoAuxiliary, Persona};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChunkAspect {
    LifestyleHobbies,
    PersonalityValues,
    IdealPartnerCriteria,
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
    Male,
    Female,
    NonBinary,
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
    Dating,
    SeriousRelationship,
    Friendship,
    Networking,
    Casual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HabitStatus {
    Never,
    Socially,
    Regularly,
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

/// Dynamic contextual prefix formatting that never forces non-existent demographic rows
pub fn format_dynamic_contextual_chunk(
    aspect: ChunkAspect,
    display_name: Option<&str>,
    demographics: &[(String, String)],
    raw_content: &str,
    tags: &[String],
) -> String {
    let mut header_parts = vec![format!("Aspect: {}", aspect.display_name())];
    if let Some(name) = display_name.filter(|s| !s.trim().is_empty()) {
        header_parts.push(format!("Profile: {}", name.trim()));
    }
    for (k, v) in demographics {
        if !v.trim().is_empty() {
            header_parts.push(format!("{}: {}", k.trim(), v.trim()));
        }
    }

    let tag_str = if tags.is_empty() {
        String::new()
    } else {
        let formatted = tags
            .iter()
            .map(|t| {
                let clean = t.trim();
                if clean.starts_with('#') {
                    clean.to_string()
                } else {
                    format!("#{clean}")
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        format!(" | Tags: {formatted}")
    };

    format!(
        "[{}] Content: {}{}",
        header_parts.join(" | "),
        raw_content.trim(),
        tag_str
    )
}

/// Converts ontology path into normalized hashtags (e.g. "lifestyle/pets/cats" -> ["#cats", "#pets"])
pub fn ontology_path_to_hashtags(path: &str) -> Vec<String> {
    let mut tags = Vec::new();
    let parts: Vec<&str> = path
        .split(|c: char| c == '/' || c == '>' || c == ',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    for part in parts.into_iter().rev() {
        let clean = part.replace(' ', "").to_lowercase();
        if !clean.is_empty() {
            let tag = if clean.starts_with('#') {
                clean
            } else {
                format!("#{clean}")
            };
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
    }
    tags
}

/// Builds deterministic contextual prefix to prevent vector dilution.
/// Format:
/// `[Aspect: <AspectName> | Profile: <User>, Age: <Age>, Gender: <Gender>, Location: <Loc>] Content: <RawText> | Tags: <#tag1 #tag2>`
pub fn format_contextual_chunk(
    aspect: ChunkAspect,
    display_name: &str,
    age: u8,
    gender: Gender,
    location: &str,
    raw_content: &str,
    tags: &[String],
) -> String {
    let tag_str = if tags.is_empty() {
        String::new()
    } else {
        let formatted_tags = tags
            .iter()
            .map(|t| {
                let clean = t.trim();
                if clean.starts_with('#') {
                    clean.to_string()
                } else {
                    format!("#{clean}")
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        format!(" | Tags: {formatted_tags}")
    };

    format!(
        "[Aspect: {} | Profile: {}, Age: {}, Gender: {}, Location: {}] Content: {}{}",
        aspect.display_name(),
        display_name.trim(),
        age,
        gender.as_str(),
        location.trim(),
        raw_content.trim(),
        tag_str
    )
}

/// Normalizes and extracts hashtags from raw text and explicit tags list
pub fn extract_and_normalize_hashtags(text: &str, explicit_tags: &[String]) -> Vec<String> {
    let mut tags = Vec::new();

    // Add explicit tags
    for tag in explicit_tags {
        let clean = tag.trim().to_lowercase();
        let formatted = if clean.starts_with('#') {
            clean
        } else {
            format!("#{clean}")
        };
        if !tags.contains(&formatted) {
            tags.push(formatted);
        }
    }

    // Extract #words from text
    for word in text.split_whitespace() {
        if word.starts_with('#') && word.len() > 1 {
            let clean = word
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '#')
                .to_lowercase();
            if clean.len() > 1 && !tags.contains(&clean) {
                tags.push(clean);
            }
        }
    }

    tags
}

/// Decomposes 1 user profile into exactly 4 multi-aspect chunks
pub fn decompose_user_profile(input: &UserProfileInput) -> Vec<ProfileChunk> {
    let mut chunks = Vec::with_capacity(4);

    // 1. Lifestyle & Hobbies
    let lifestyle_tags = extract_and_normalize_hashtags(&input.lifestyle_hobbies, &[]);
    let lifestyle_ctx = format_contextual_chunk(
        ChunkAspect::LifestyleHobbies,
        &input.display_name,
        input.age,
        input.gender,
        &input.location,
        &input.lifestyle_hobbies,
        &lifestyle_tags,
    );
    chunks.push(ProfileChunk {
        chunk_id: format!("{}_lifestyle", input.user_id),
        user_id: input.user_id.clone(),
        aspect: ChunkAspect::LifestyleHobbies,
        contextual_text: lifestyle_ctx,
        raw_text: input.lifestyle_hobbies.clone(),
        hashtags: lifestyle_tags,
        metadata: input.metadata.clone(),
        embedding: None,
    });

    // 2. Personality & Values
    let personality_tags = extract_and_normalize_hashtags(&input.personality_values, &[]);
    let personality_ctx = format_contextual_chunk(
        ChunkAspect::PersonalityValues,
        &input.display_name,
        input.age,
        input.gender,
        &input.location,
        &input.personality_values,
        &personality_tags,
    );
    chunks.push(ProfileChunk {
        chunk_id: format!("{}_personality", input.user_id),
        user_id: input.user_id.clone(),
        aspect: ChunkAspect::PersonalityValues,
        contextual_text: personality_ctx,
        raw_text: input.personality_values.clone(),
        hashtags: personality_tags,
        metadata: input.metadata.clone(),
        embedding: None,
    });

    // 3. Ideal Partner Criteria
    let criteria_tags = extract_and_normalize_hashtags(&input.ideal_partner_criteria, &[]);
    let criteria_ctx = format_contextual_chunk(
        ChunkAspect::IdealPartnerCriteria,
        &input.display_name,
        input.age,
        input.gender,
        &input.location,
        &input.ideal_partner_criteria,
        &criteria_tags,
    );
    chunks.push(ProfileChunk {
        chunk_id: format!("{}_criteria", input.user_id),
        user_id: input.user_id.clone(),
        aspect: ChunkAspect::IdealPartnerCriteria,
        contextual_text: criteria_ctx,
        raw_text: input.ideal_partner_criteria.clone(),
        hashtags: criteria_tags,
        metadata: input.metadata.clone(),
        embedding: None,
    });

    // 4. Synthesized Persona Tags
    let all_tags = extract_and_normalize_hashtags("", &input.tags);
    let persona_raw = format!(
        "Persona tags: {}. Bio summary: {} with hobbies in {} seeking {}",
        all_tags.join(" "),
        input.personality_values,
        input.lifestyle_hobbies,
        input.ideal_partner_criteria
    );
    let persona_ctx = format_contextual_chunk(
        ChunkAspect::SynthesizedPersonaTags,
        &input.display_name,
        input.age,
        input.gender,
        &input.location,
        &persona_raw,
        &all_tags,
    );
    chunks.push(ProfileChunk {
        chunk_id: format!("{}_persona", input.user_id),
        user_id: input.user_id.clone(),
        aspect: ChunkAspect::SynthesizedPersonaTags,
        contextual_text: persona_ctx,
        raw_text: persona_raw,
        hashtags: all_tags,
        metadata: input.metadata.clone(),
        embedding: None,
    });

    chunks
}

/// Parses gender string (English & Thai) into domain Gender enum
pub fn parse_gender(s: Option<&str>) -> Gender {
    match s.map(|v| v.trim().to_lowercase()).as_deref() {
        Some("male" | "man" | "men" | "ผู้ชาย" | "ชาย" | "ผช") => {
            Gender::Male
        }
        Some("female" | "woman" | "women" | "ผู้หญิง" | "หญิง" | "ผญ") => {
            Gender::Female
        }
        Some("non-binary" | "nonbinary" | "นอนไบนารี") => Gender::NonBinary,
        Some("any" | "anyone" | "all" | "ใครก็ได้") => Gender::Any,
        _ => Gender::Any,
    }
}

/// Parses habit status from string (English & Thai)
pub fn parse_habit_status(s: Option<&str>) -> Option<HabitStatus> {
    match s.map(|v| v.trim().to_lowercase()).as_deref() {
        Some(
            "never"
            | "no"
            | "non-smoker"
            | "non_smoker"
            | "non-drinker"
            | "non_drinker"
            | "ไม่สูบ"
            | "ไม่ดื่ม",
        ) => Some(HabitStatus::Never),
        Some("socially" | "social" | "เข้าสังคม" | "สังสรรค์") => {
            Some(HabitStatus::Socially)
        }
        Some("regularly" | "daily" | "smoker" | "drinker" | "สูบประจำ" | "ดื่มประจำ") => {
            Some(HabitStatus::Regularly)
        }
        Some("does_not_matter" | "any" | "ได้หมด" | "ไม่ซีเรียส") => {
            Some(HabitStatus::DoesNotMatter)
        }
        _ => None,
    }
}

/// Extracts HardFilterMetadata from a 6-layer Persona
pub fn extract_hard_filter_metadata(persona: &Persona) -> HardFilterMetadata {
    let mut meta = persona
        .partner_preferences
        .hard_filters
        .clone()
        .unwrap_or_default();

    // 0. Extract from dynamic discovered_attributes
    for attr in &persona.partner_preferences.discovered_attributes {
        let dim_lower = attr.dimension.to_lowercase();
        let val_lower = attr.value.to_lowercase();
        let label_lower = attr.label.to_lowercase();

        if attr.filter_type == AttributeFilterType::Dealbreaker {
            meta.dynamic_dealbreakers.push(DynamicDealbreaker {
                dimension: attr.dimension.clone(),
                label: attr.label.clone(),
                forbidden_value: attr.value.clone(),
                ontology_path: attr.ontology_path.clone(),
                tolerance: 0.0,
            });
        }

        // Target gender
        if meta.target_gender.is_none()
            && (dim_lower.contains("gender")
                || label_lower.contains("เพศ")
                || dim_lower.contains("เพศ"))
        {
            meta.target_gender = Some(parse_gender(Some(&attr.value)));
        }

        // Age bounds
        if meta.min_age.is_none()
            && meta.max_age.is_none()
            && (dim_lower.contains("age")
                || label_lower.contains("อายุ")
                || dim_lower.contains("อายุ"))
        {
            let digits: Vec<u8> = attr
                .value
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|s| s.parse::<u8>().ok())
                .collect();
            if digits.len() >= 2 {
                meta.min_age = Some(digits[0].min(digits[1]));
                meta.max_age = Some(digits[0].max(digits[1]));
            } else if digits.len() == 1 {
                if val_lower.contains("ไม่เกิน")
                    || val_lower.contains("under")
                    || val_lower.contains("max")
                {
                    meta.max_age = Some(digits[0]);
                } else {
                    meta.min_age = Some(digits[0]);
                }
            }
        }

        // Smoking habit
        if meta.smoking.is_none()
            && (dim_lower.contains("smok")
                || label_lower.contains("บุหรี่")
                || val_lower.contains("บุหรี่"))
        {
            if attr.filter_type == AttributeFilterType::Dealbreaker
                || val_lower.contains("never")
                || val_lower.contains("ไม่")
            {
                meta.smoking = Some(HabitStatus::Never);
            }
        }

        // Drinking habit
        if meta.drinking.is_none()
            && (dim_lower.contains("drink")
                || label_lower.contains("ดื่ม")
                || val_lower.contains("ดื่ม")
                || val_lower.contains("เหล้า")
                || val_lower.contains("แอลกอฮอล์"))
        {
            if attr.filter_type == AttributeFilterType::Dealbreaker
                || val_lower.contains("never")
                || val_lower.contains("ไม่")
            {
                meta.drinking = Some(HabitStatus::Never);
            }
        }
    }

    // 1. Target gender from partner criteria or dealmakers
    if meta.target_gender.is_none() {
        for c in &persona.partner_preferences.criteria {
            if c.attribute == "gender" {
                meta.target_gender = Some(parse_gender(Some(&c.value)));
                break;
            }
        }
    }
    if meta.target_gender.is_none() {
        for dm in &persona.partner_preferences.dealmakers {
            if dm.attribute_name == "gender" {
                meta.target_gender = Some(parse_gender(Some(&dm.desired_value)));
                break;
            }
        }
    }

    // 2. Age bounds from partner criteria or dealmakers
    if meta.min_age.is_none() && meta.max_age.is_none() {
        for c in &persona.partner_preferences.criteria {
            if c.attribute == "age" {
                if let Some(min) = c.min {
                    meta.min_age = Some(min as u8);
                }
                if let Some(max) = c.max {
                    meta.max_age = Some(max as u8);
                }
            }
        }
        for dm in &persona.partner_preferences.dealmakers {
            if dm.attribute_name == "age" {
                if let Some(min) = dm.min_numeric {
                    meta.min_age = Some(min as u8);
                }
                if let Some(max) = dm.max_numeric {
                    meta.max_age = Some(max as u8);
                }
            }
        }
    }

    // 3. Location from candidate's self profile
    if meta.location.is_none() {
        meta.location = persona.self_profile.country.clone();
    }

    // 4. Intent from relationship readiness or traits
    if meta.intent.is_none() {
        if let Some(psych) = &persona.self_profile.psychometrics {
            if let Some(readiness) = &psych.relationship_readiness {
                if let Some(ctx) = &readiness.mating_context {
                    meta.intent = Some(match ctx.as_str() {
                        "LONG_TERM_COMMITTED" => Intent::SeriousRelationship,
                        "SHORT_TERM_CASUAL" => Intent::Casual,
                        "OPEN_EXPLORING" => Intent::Dating,
                        _ => Intent::SeriousRelationship,
                    });
                }
            }
        }
    }
    if meta.intent.is_none() {
        for t in &persona.self_profile.traits {
            if t.attribute == "relationship_goal" {
                meta.intent = Some(match t.value.to_lowercase().as_str() {
                    "serious" | "serious_relationship" | "marriage" | "long term" => {
                        Intent::SeriousRelationship
                    }
                    "dating" | "dating_partner" => Intent::Dating,
                    "casual" | "hangout" => Intent::Casual,
                    "friendship" | "friends" => Intent::Friendship,
                    "networking" => Intent::Networking,
                    _ => Intent::Dating,
                });
                break;
            }
        }
    }

    // 5. Smoking habit from self GUMO triples, self traits, or partner criteria
    if meta.smoking.is_none() {
        for t in &persona.self_profile.gumo_triples {
            let is_smoking = t
                .predicate_path
                .iter()
                .any(|p| p.to_lowercase().contains("smok"))
                || t.leaf_detail
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("smok");
            if is_smoking {
                if t.auxiliary == GumoAuxiliary::HasAvoidance {
                    meta.smoking = Some(HabitStatus::Never);
                    break;
                } else if t.auxiliary == GumoAuxiliary::HasHabit {
                    meta.smoking = Some(HabitStatus::Regularly);
                    break;
                }
            }
        }
    }
    if meta.smoking.is_none() {
        for t in &persona.self_profile.traits {
            if t.attribute == "smoking" {
                meta.smoking = parse_habit_status(Some(&t.value));
                break;
            }
        }
    }
    if meta.smoking.is_none() {
        for c in &persona.partner_preferences.criteria {
            if c.attribute == "smoking" && (c.value == "never" || c.value.contains("ไม่สูบ"))
            {
                meta.smoking = Some(HabitStatus::Never);
                break;
            }
        }
    }

    // 6. Drinking habit from self GUMO triples, self traits, or partner criteria
    if meta.drinking.is_none() {
        for t in &persona.self_profile.gumo_triples {
            let is_drinking = t.predicate_path.iter().any(|p| {
                p.to_lowercase().contains("alcohol") || p.to_lowercase().contains("drink")
            }) || t
                .leaf_detail
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains("alcohol")
                || t.leaf_detail
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("drink");
            if is_drinking {
                if t.auxiliary == GumoAuxiliary::HasAvoidance {
                    meta.drinking = Some(HabitStatus::Never);
                    break;
                } else if t.auxiliary == GumoAuxiliary::HasHabit {
                    meta.drinking = Some(HabitStatus::Regularly);
                    break;
                }
            }
        }
    }
    if meta.drinking.is_none() {
        for t in &persona.self_profile.traits {
            if t.attribute == "drinking" {
                meta.drinking = parse_habit_status(Some(&t.value));
                break;
            }
        }
    }
    if meta.drinking.is_none() {
        for c in &persona.partner_preferences.criteria {
            if c.attribute == "drinking" && (c.value == "never" || c.value.contains("ไม่ดื่ม"))
            {
                meta.drinking = Some(HabitStatus::Never);
                break;
            }
        }
    }

    meta
}

/// Converts a Persona into a UserProfileInput with designated user_id
pub fn persona_to_user_profile_input_with_id(persona: &Persona, user_id: &str) -> UserProfileInput {
    persona.to_user_profile_input_with_id(user_id)
}

/// Converts a Persona into a UserProfileInput with default user_id
pub fn persona_to_user_profile_input(persona: &Persona) -> UserProfileInput {
    persona.to_user_profile_input()
}

/// Decomposes a Persona into exactly 4 multi-aspect ProfileChunks with designated user_id
pub fn decompose_persona_with_id(persona: &Persona, user_id: &str) -> Vec<ProfileChunk> {
    persona.to_profile_chunks_with_id(user_id)
}

/// Decomposes a Persona into exactly 4 multi-aspect ProfileChunks with default user_id
pub fn decompose_persona(persona: &Persona) -> Vec<ProfileChunk> {
    persona.to_profile_chunks()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_decomposition_produces_four_aspects() {
        let input = UserProfileInput {
            user_id: "user_123".into(),
            display_name: "Ploy".into(),
            age: 24,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ชอบไปคาเฟ่ ถ่ายรูป เล่นโยคะ #cafehopping #yoga".into(),
            personality_values: "Introverted ใจเย็น ชอบอ่านหนังสือ มีเป้าหมายชัดเจน".into(),
            ideal_partner_criteria: "ผู้ชายอายุ 24-30 ไม่สูบบุหรี่ รักสัตว์ คุยรู้เรื่อง".into(),
            tags: vec!["#cafe".into(), "introvert".into(), "catlover".into()],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(24),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                max_distance_km: Some(30.0),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        };

        let chunks = decompose_user_profile(&input);
        assert_eq!(chunks.len(), 4);

        assert_eq!(chunks[0].aspect, ChunkAspect::LifestyleHobbies);
        assert!(chunks[0]
            .contextual_text
            .contains("[Aspect: Lifestyle & Hobbies"));
        assert!(chunks[0].contextual_text.contains("Profile: Ploy"));
        assert!(chunks[0].contextual_text.contains("Age: 24"));
        assert!(chunks[0].hashtags.contains(&"#cafehopping".to_string()));

        assert_eq!(chunks[1].aspect, ChunkAspect::PersonalityValues);
        assert!(chunks[1].contextual_text.contains("Introverted"));

        assert_eq!(chunks[2].aspect, ChunkAspect::IdealPartnerCriteria);
        assert!(chunks[2].contextual_text.contains("ไม่สูบบุหรี่"));

        assert_eq!(chunks[3].aspect, ChunkAspect::SynthesizedPersonaTags);
        assert!(chunks[3].hashtags.contains(&"#catlover".to_string()));
    }

    #[test]
    fn test_contextual_prefix_format() {
        let prefix = format_contextual_chunk(
            ChunkAspect::LifestyleHobbies,
            "Alex",
            28,
            Gender::Male,
            "Chiang Mai",
            "Rock climbing, hiking, craft coffee",
            &["#climbing".into(), "#coffee".into()],
        );

        assert_eq!(
            prefix,
            "[Aspect: Lifestyle & Hobbies | Profile: Alex, Age: 28, Gender: Male, Location: Chiang Mai] Content: Rock climbing, hiking, craft coffee | Tags: #climbing #coffee"
        );
    }

    #[test]
    fn test_hashtag_extraction_and_normalization() {
        let tags = extract_and_normalize_hashtags(
            "Loving #cafehopping and #BKK_food! #cafehopping again",
            &["travel".into(), "#foodie".into()],
        );

        assert!(tags.contains(&"#travel".to_string()));
        assert!(tags.contains(&"#foodie".to_string()));
        assert!(tags.contains(&"#cafehopping".to_string()));
        assert!(tags.contains(&"#bkk_food".to_string()));
    }

    #[test]
    fn test_parse_gender_and_habit_status_bilingual() {
        assert_eq!(parse_gender(Some("female")), Gender::Female);
        assert_eq!(parse_gender(Some("ผู้หญิง")), Gender::Female);
        assert_eq!(parse_gender(Some("ผญ")), Gender::Female);
        assert_eq!(parse_gender(Some("male")), Gender::Male);
        assert_eq!(parse_gender(Some("ผู้ชาย")), Gender::Male);
        assert_eq!(parse_gender(Some("non-binary")), Gender::NonBinary);
        assert_eq!(parse_gender(Some("ใครก็ได้")), Gender::Any);
        assert_eq!(parse_gender(None), Gender::Any);

        assert_eq!(parse_habit_status(Some("never")), Some(HabitStatus::Never));
        assert_eq!(parse_habit_status(Some("ไม่สูบ")), Some(HabitStatus::Never));
        assert_eq!(parse_habit_status(Some("ไม่ดื่ม")), Some(HabitStatus::Never));
        assert_eq!(
            parse_habit_status(Some("socially")),
            Some(HabitStatus::Socially)
        );
        assert_eq!(
            parse_habit_status(Some("สังสรรค์")),
            Some(HabitStatus::Socially)
        );
        assert_eq!(
            parse_habit_status(Some("regularly")),
            Some(HabitStatus::Regularly)
        );
        assert_eq!(
            parse_habit_status(Some("สูบประจำ")),
            Some(HabitStatus::Regularly)
        );
        assert_eq!(parse_habit_status(Some("unknown_text")), None);
    }

    #[test]
    fn test_extract_hard_filter_metadata_and_decompose_persona() {
        use crate::domain::persona::{
            Criterion, Durability, EvidenceTrait, GumoAuxiliary, GumoTriple, PartnerPreferences,
            Persona, SelfProfile,
        };

        let persona = Persona {
            schema_version: 2,
            self_profile: SelfProfile {
                display_name: Some("Ken".into()),
                age: Some(29),
                gender: Some("male".into()),
                country: Some("Bangkok".into()),
                traits: vec![
                    EvidenceTrait {
                        attribute: "smoking".into(),
                        value: "never".into(),
                        evidence: "never smoke".into(),
                        confidence: 1.0,
                        ..Default::default()
                    },
                    EvidenceTrait {
                        attribute: "drinking".into(),
                        value: "socially".into(),
                        evidence: "drink with friends".into(),
                        confidence: 1.0,
                        ..Default::default()
                    },
                ],
                gumo_triples: vec![GumoTriple {
                    auxiliary: GumoAuxiliary::HasAvoidance,
                    predicate_path: vec!["Lifestyle".into(), "Habits".into(), "Smoking".into()],
                    leaf_detail: Some("Cigarettes".into()),
                    durability: Durability::Persistent,
                    evidence: "avoid smoking".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            partner_preferences: PartnerPreferences {
                criteria: vec![
                    Criterion {
                        attribute: "gender".into(),
                        value: "ผู้หญิง".into(),
                        kind: "hard".into(),
                        weight: 1.0,
                        evidence: "ชอบผู้หญิง".into(),
                        ..Default::default()
                    },
                    Criterion {
                        attribute: "age".into(),
                        value: "25-32".into(),
                        kind: "hard".into(),
                        weight: 1.0,
                        evidence: "25-32".into(),
                        min: Some(25.0),
                        max: Some(32.0),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            ..Default::default()
        };

        let meta = extract_hard_filter_metadata(&persona);
        assert_eq!(meta.target_gender, Some(Gender::Female));
        assert_eq!(meta.min_age, Some(25));
        assert_eq!(meta.max_age, Some(32));
        assert_eq!(meta.location.as_deref(), Some("Bangkok"));
        assert_eq!(meta.smoking, Some(HabitStatus::Never));
        assert_eq!(meta.drinking, Some(HabitStatus::Socially));

        let chunks = decompose_persona(&persona);
        assert_eq!(chunks.len(), 4);
        assert_eq!(chunks[0].aspect, ChunkAspect::LifestyleHobbies);
        assert_eq!(chunks[1].aspect, ChunkAspect::PersonalityValues);
        assert_eq!(chunks[2].aspect, ChunkAspect::IdealPartnerCriteria);
        assert_eq!(chunks[3].aspect, ChunkAspect::SynthesizedPersonaTags);
        assert_eq!(chunks[0].metadata.target_gender, Some(Gender::Female));
    }
}
