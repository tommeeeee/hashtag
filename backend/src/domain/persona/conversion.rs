//! Conversion for evidence-backed personas.
use super::{Durability, FacetDirection, Persona};
use crate::domain::rag_chunks::{decompose_user_profile, Gender, ProfileChunk, UserProfileInput};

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
