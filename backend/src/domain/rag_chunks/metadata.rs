//! Hard-filter metadata extraction and Persona-to-RAG conversion helpers.
use super::types::*;
use crate::domain::persona::{AttributeFilterType, GumoAuxiliary, Persona};

/// Parses gender string (English & Thai) into domain Gender enum
pub fn parse_gender(s: Option<&str>) -> Gender {
    match s.map(|v| v.trim().to_lowercase()).as_deref() {
        Some("male" | "man" | "men" | "ผู้ชาย" | "ชาย" | "ผช" | "หนุ่ม") => {
            Gender::Male
        }
        Some("female" | "woman" | "women" | "ผู้หญิง" | "หญิง" | "ผญ" | "สาว") => {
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
