use crate::domain::persona::{
    AttributeFilterType, DiscoveredAttribute, Durability, FacetDirection, Persona, ValueStance,
};
use crate::domain::rag_chunks::{
    extract_hard_filter_metadata, ontology_path_to_hashtags, ChunkAspect, Gender, HabitStatus,
    HardFilterMetadata, Intent,
};

#[derive(Debug, Clone, PartialEq)]
pub struct AspectSubQuery {
    pub aspect: ChunkAspect,
    pub query_text: String,
    pub weight: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueryPlan {
    pub raw_prompt: String,
    pub hard_filters: HardFilterMetadata,
    pub aspect_queries: Vec<AspectSubQuery>,
    pub expanded_tags: Vec<String>,
    pub seeker_persona: Option<String>,
    pub forward_weight: f32,
    pub reverse_weight: f32,
}

/// Zero-Hardcode Query Planner
/// Eliminates static hashtag clusters & dictionary-based expansion.
/// Driven directly by LLM dynamic attributes, ontology paths, and reciprocal probe synthesis.
#[derive(Debug, Clone, Default)]
pub struct QueryPlanner;

impl QueryPlanner {
    pub fn new() -> Self {
        Self
    }

    /// Extract explicit inline hashtags or fallback freeform keyword tokens from queries
    pub fn expand_hashtags(&self, query: &str) -> Vec<String> {
        let mut explicit_tags = Vec::new();
        for word in query.split_whitespace() {
            if word.starts_with('#') && word.len() > 1 {
                let clean = word
                    .trim_matches(|c: char| !c.is_alphanumeric() && c != '_')
                    .to_lowercase();
                if clean.len() > 1 {
                    let tag = format!("#{clean}");
                    if !explicit_tags.contains(&tag) {
                        explicit_tags.push(tag);
                    }
                }
            }
        }
        if !explicit_tags.is_empty() {
            return explicit_tags;
        }

        // When no explicit # hashtags are present, convert query words into candidate hashtags
        let mut freeform_tags = Vec::new();
        for word in query.split_whitespace() {
            let clean = word
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '_')
                .to_lowercase();
            if clean.len() >= 2 {
                let tag = format!("#{clean}");
                if !freeform_tags.contains(&tag) {
                    freeform_tags.push(tag);
                }
            }
        }
        freeform_tags
    }

    /// Decomposes raw query prompt into multi-aspect queries
    pub fn plan_match_query(&self, raw_prompt: &str, seeker_persona: Option<&str>) -> QueryPlan {
        let hard_filters = self.extract_hard_filters(raw_prompt);
        let expanded_tags = self.expand_hashtags(raw_prompt);

        let mut aspect_queries = Vec::with_capacity(4);

        // Aspect 1: Lifestyle & Hobbies
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::LifestyleHobbies,
            query_text: format!("{} {}", raw_prompt, expanded_tags.join(" "))
                .trim()
                .to_string(),
            weight: 0.35,
        });

        // Aspect 2: Personality & Values
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::PersonalityValues,
            query_text: raw_prompt.to_string(),
            weight: 0.25,
        });

        // Aspect 3: Ideal Partner Criteria (Reverse perspective)
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::IdealPartnerCriteria,
            query_text: seeker_persona.unwrap_or(raw_prompt).to_string(),
            weight: 0.25,
        });

        // Aspect 4: Synthesized Persona Tags
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::SynthesizedPersonaTags,
            query_text: expanded_tags.join(" "),
            weight: 0.15,
        });

        QueryPlan {
            raw_prompt: raw_prompt.to_string(),
            hard_filters,
            aspect_queries,
            expanded_tags,
            seeker_persona: seeker_persona.map(ToString::to_string),
            forward_weight: 0.60,
            reverse_weight: 0.40,
        }
    }

    /// Plans multi-aspect search query directly from a Persona powered by dynamic discovered attributes
    pub fn plan_from_persona(&self, persona: &Persona) -> QueryPlan {
        let hard_filters = extract_hard_filter_metadata(persona);

        // 1. Synthesize dynamic hashtags directly from LLM discovered attributes & ontology paths
        let expanded_tags = self.extract_tags_from_persona(persona);

        // 2. Compute dynamic weights based on discovered attribute distribution
        let (w_life, w_pers, w_crit, w_tags, fwd_w, rev_w) = self.compute_dynamic_weights(persona);

        // 3. Formulate the 4 Aspect Sub-Queries
        let mut aspect_queries = Vec::with_capacity(4);

        // Aspect 1: Lifestyle & Hobbies
        let lifestyle_query = self.build_lifestyle_subquery(persona, &expanded_tags);
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::LifestyleHobbies,
            query_text: lifestyle_query,
            weight: w_life,
        });

        // Aspect 2: Personality & Values
        let personality_query = self.build_personality_subquery(persona);
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::PersonalityValues,
            query_text: personality_query,
            weight: w_pers,
        });

        // Aspect 3: Ideal Partner Criteria (Reverse Reciprocal Probe from Seeker's Self Profile)
        let reverse_query = self.build_seeker_reverse_probe(persona);
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::IdealPartnerCriteria,
            query_text: reverse_query.clone(),
            weight: w_crit,
        });

        // Aspect 4: Synthesized Persona Tags
        let tags_query = self.build_tags_subquery(persona, &expanded_tags);
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::SynthesizedPersonaTags,
            query_text: tags_query,
            weight: w_tags,
        });

        let raw_prompt = self.summarize_dynamic_criteria(persona);

        QueryPlan {
            raw_prompt,
            hard_filters,
            aspect_queries,
            expanded_tags,
            seeker_persona: Some(reverse_query),
            forward_weight: fwd_w,
            reverse_weight: rev_w,
        }
    }

    /// Determines if a dimension / ontology path relates to Lifestyle & Hobbies
    fn is_lifestyle_dimension(dim: &str, path: Option<&str>) -> bool {
        let d = dim.to_lowercase();
        let is_dim = matches!(
            d.as_str(),
            "lifestyle"
                | "hobby"
                | "habit"
                | "social"
                | "activity"
                | "sports"
                | "food"
                | "dining"
                | "travel"
                | "entertainment"
                | "pet"
                | "cultural_taste"
                | "arts"
                | "music"
        );
        if is_dim {
            return true;
        }
        if let Some(p) = path {
            let p_lower = p.to_lowercase();
            return p_lower.starts_with("lifestyle")
                || p_lower.starts_with("hobby")
                || p_lower.starts_with("habit")
                || p_lower.starts_with("taste")
                || p_lower.starts_with("social")
                || p_lower.starts_with("pet")
                || p_lower.starts_with("sports");
        }
        false
    }

    /// Determines if a dimension / ontology path relates to Personality & Values
    fn is_personality_dimension(dim: &str, path: Option<&str>) -> bool {
        let d = dim.to_lowercase();
        let is_dim = matches!(
            d.as_str(),
            "personality"
                | "values"
                | "mindset"
                | "intellect"
                | "philosophy"
                | "spirituality"
                | "morals"
                | "communication"
                | "relationship_goal"
                | "emotional"
                | "temperament"
                | "psychometrics"
        );
        if is_dim {
            return true;
        }
        if let Some(p) = path {
            let p_lower = p.to_lowercase();
            return p_lower.starts_with("personality")
                || p_lower.starts_with("values")
                || p_lower.starts_with("mindset")
                || p_lower.starts_with("psychometrics");
        }
        false
    }

    /// Formats an individual discovered attribute into search probe text
    fn format_discovered_clause(attr: &DiscoveredAttribute) -> String {
        let path_suffix = attr
            .ontology_path
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|p| format!(" [path: {p}]"))
            .unwrap_or_default();

        match attr.filter_type {
            AttributeFilterType::Dealbreaker => {
                format!("Must avoid: {} ({}){}", attr.label, attr.value, path_suffix)
            }
            AttributeFilterType::Dealmaker => {
                format!("Must have: {} ({}){}", attr.label, attr.value, path_suffix)
            }
            AttributeFilterType::SoftPreference | AttributeFilterType::Flexible => {
                format!("{}: {}{}", attr.label, attr.value, path_suffix)
            }
        }
    }

    /// Formulates Aspect 1: Lifestyle & Hobbies sub-query
    fn build_lifestyle_subquery(&self, persona: &Persona, expanded_tags: &[String]) -> String {
        let mut parts = Vec::new();

        // 1. LLM-extracted dynamic partner attributes
        for attr in &persona.partner_preferences.discovered_attributes {
            if Self::is_lifestyle_dimension(&attr.dimension, attr.ontology_path.as_deref()) {
                parts.push(Self::format_discovered_clause(attr));
            }
        }

        // 2. Vibe continuous vectors
        for attr in &persona.partner_preferences.discovered_attributes {
            if let Some(ref vibe) = attr.vibe_vector {
                if vibe.get(0).copied().unwrap_or(0.0) > 0.65 {
                    parts.push("artisanal craft specialty aesthetic".into());
                }
                if vibe.get(1).copied().unwrap_or(0.5) < 0.35 {
                    parts.push("quiet intimate relaxed chill atmosphere".into());
                } else if vibe.get(1).copied().unwrap_or(0.5) > 0.70 {
                    parts.push("high-energy vibrant outgoing social scene".into());
                }
                if vibe.get(3).copied().unwrap_or(0.0) > 0.65 {
                    parts.push("culturally eclectic open-minded omnivore".into());
                }
            }
        }

        // 3. Backward compatibility: legacy criteria & dealmakers
        for c in &persona.partner_preferences.criteria {
            if c.attribute != "gender" && c.attribute != "age" {
                parts.push(format!("{}: {}", c.attribute, c.value));
            }
        }
        for dm in &persona.partner_preferences.dealmakers {
            if dm.target_dimension == "LifestyleAio" || dm.target_dimension == "LIFESTYLE_AIO" {
                parts.push(format!("{}: {}", dm.attribute_name, dm.desired_value));
            }
        }
        for db in &persona.partner_preferences.dealbreakers {
            if db.target_dimension == "LifestyleAio" || db.target_dimension == "LIFESTYLE_AIO" {
                parts.push(format!("avoid {}: {}", db.attribute_name, db.desired_value));
            }
        }

        if !expanded_tags.is_empty() {
            parts.push(expanded_tags.join(" "));
        }

        if parts.is_empty() {
            persona
                .lifestyle_aspect_preview
                .clone()
                .unwrap_or_else(|| "Active lifestyle, hobbies, dining and shared activities".into())
        } else {
            parts.join(". ")
        }
    }

    /// Formulates Aspect 2: Personality & Values sub-query
    fn build_personality_subquery(&self, persona: &Persona) -> String {
        let mut parts = Vec::new();

        // 1. LLM-extracted dynamic partner attributes
        for attr in &persona.partner_preferences.discovered_attributes {
            if Self::is_personality_dimension(&attr.dimension, attr.ontology_path.as_deref()) {
                parts.push(Self::format_discovered_clause(attr));
            }
        }

        // 2. Desired psychometric traits and Schwartz values
        if let Some(psych) = &persona.self_profile.psychometrics {
            let high_facets: Vec<String> = psych
                .neo_pi_r_facets
                .iter()
                .filter(|f| f.direction == FacetDirection::High)
                .map(|f| format!("{:?}", f.facet))
                .collect();
            if !high_facets.is_empty() {
                parts.push(format!(
                    "Compatible psychometrics: {}",
                    high_facets.join(", ")
                ));
            }
        }

        let schwartz: Vec<String> = persona
            .self_profile
            .schwartz_values
            .iter()
            .filter(|v| v.stance == ValueStance::Attained)
            .map(|v| format!("{:?}", v.value_name))
            .collect();
        if !schwartz.is_empty() {
            parts.push(format!("Core values: {}", schwartz.join(", ")));
        }

        // 3. Backward compatibility: legacy ISM & dealmakers
        for ism in &persona.partner_preferences.ism_criteria {
            parts.push(format!("{:?}: {}", ism.ism_category, ism.desired_value));
        }
        for dm in &persona.partner_preferences.dealmakers {
            if dm.target_dimension != "LifestyleAio" && dm.target_dimension != "LIFESTYLE_AIO" {
                parts.push(format!("{}: {}", dm.attribute_name, dm.desired_value));
            }
        }
        for db in &persona.partner_preferences.dealbreakers {
            if db.target_dimension != "LifestyleAio" && db.target_dimension != "LIFESTYLE_AIO" {
                parts.push(format!("avoid {}: {}", db.attribute_name, db.desired_value));
            }
        }

        if parts.is_empty() {
            persona
                .personality_aspect_preview
                .clone()
                .unwrap_or_else(|| "Warm, sincere, emotionally mature and compatible values".into())
        } else {
            parts.join(". ")
        }
    }

    /// Formulates Aspect 3: Reverse Reciprocal Probe from Seeker's Self Identity
    fn build_seeker_reverse_probe(&self, persona: &Persona) -> String {
        let p = &persona.self_profile;
        let mut parts = Vec::new();

        // 1. Demographics
        if let (Some(age), Some(gender)) = (p.age, &p.gender) {
            parts.push(format!("Age {} {}", age, gender));
        } else if let Some(age) = p.age {
            parts.push(format!("Age {}", age));
        } else if let Some(gender) = &p.gender {
            parts.push(format!("Gender {}", gender));
        }

        if let Some(loc) = &p.country {
            parts.push(format!("Location {}", loc));
        }
        if let Some(occ) = &p.occupation {
            parts.push(format!("Occupation: {}", occ));
        }
        if let Some(edu) = &p.education {
            parts.push(format!("Education: {}", edu));
        }

        // 2. Dynamic Discovered Attributes of the Seeker
        for attr in &p.discovered_attributes {
            let path_str = attr
                .ontology_path
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| format!(" [path: {s}]"))
                .unwrap_or_default();
            parts.push(format!("{}: {}{}", attr.label, attr.value, path_str));
        }

        // 3. Persistent GUMO Triples (Transient triples strictly excluded)
        let gumo_leaves: Vec<String> = p
            .gumo_triples
            .iter()
            .filter(|g| g.durability != Durability::Transient)
            .filter_map(|g| g.leaf_detail.clone())
            .collect();
        if !gumo_leaves.is_empty() {
            parts.push(format!("Lifestyle: {}", gumo_leaves.join(", ")));
        }

        // 4. Psychometrics & Schwartz Values
        if let Some(psych) = &p.psychometrics {
            let facets: Vec<String> = psych
                .neo_pi_r_facets
                .iter()
                .filter(|f| f.direction == FacetDirection::High)
                .map(|f| format!("{:?}", f.facet))
                .collect();
            if !facets.is_empty() {
                parts.push(format!("Personality: {}", facets.join(", ")));
            }
        }

        let values: Vec<String> = p
            .schwartz_values
            .iter()
            .filter(|v| v.stance == ValueStance::Attained)
            .map(|v| format!("{:?}", v.value_name))
            .collect();
        if !values.is_empty() {
            parts.push(format!("Values: {}", values.join(", ")));
        }

        // 5. Baseline traits
        for t in &p.traits {
            parts.push(format!("{}: {}", t.attribute, t.value));
        }

        if parts.is_empty() {
            "Individual seeking mutually compatible partner".to_string()
        } else {
            parts.join(". ")
        }
    }

    /// Formulates Aspect 4: Synthesized Persona Tags
    fn build_tags_subquery(&self, _persona: &Persona, expanded_tags: &[String]) -> String {
        expanded_tags.join(" ")
    }

    /// Extracts normalized hashtags directly from discovered attributes, ontology paths, and traits
    fn extract_tags_from_persona(&self, persona: &Persona) -> Vec<String> {
        let mut tags = Vec::new();

        // 1. Partner discovered attributes & ontology paths
        for attr in &persona.partner_preferences.discovered_attributes {
            if let Some(ref path) = attr.ontology_path {
                for tag in ontology_path_to_hashtags(path) {
                    if !tags.contains(&tag) {
                        tags.push(tag);
                    }
                }
            }
            let clean_val = attr.value.trim().replace(' ', "");
            if !clean_val.is_empty() && clean_val.chars().count() <= 20 && !clean_val.contains('.')
            {
                let formatted = format!("#{}", clean_val.to_lowercase());
                if !tags.contains(&formatted) {
                    tags.push(formatted);
                }
            }
        }

        // 2. Seeker self discovered attributes & ontology paths
        for attr in &persona.self_profile.discovered_attributes {
            if let Some(ref path) = attr.ontology_path {
                for tag in ontology_path_to_hashtags(path) {
                    if !tags.contains(&tag) {
                        tags.push(tag);
                    }
                }
            }
            let clean_val = attr.value.trim().replace(' ', "");
            if !clean_val.is_empty() && clean_val.chars().count() <= 20 && !clean_val.contains('.')
            {
                let formatted = format!("#{}", clean_val.to_lowercase());
                if !tags.contains(&formatted) {
                    tags.push(formatted);
                }
            }
        }

        // 3. Baseline traits
        for t in &persona.self_profile.traits {
            let clean = t.value.trim().replace(' ', "");
            if !clean.is_empty() && clean.chars().count() <= 20 && !clean.contains('.') {
                let formatted = format!("#{}", clean.to_lowercase());
                if !tags.contains(&formatted) {
                    tags.push(formatted);
                }
            }
        }

        tags
    }

    /// Computes dynamic weights based on discovered attributes and criteria distribution
    pub fn compute_dynamic_weights(&self, persona: &Persona) -> (f32, f32, f32, f32, f32, f32) {
        let mut n_life = 0;
        let mut n_pers = 0;

        for attr in &persona.partner_preferences.discovered_attributes {
            if Self::is_lifestyle_dimension(&attr.dimension, attr.ontology_path.as_deref()) {
                n_life += 1;
            } else if Self::is_personality_dimension(&attr.dimension, attr.ontology_path.as_deref())
            {
                n_pers += 1;
            }
        }

        for c in &persona.partner_preferences.criteria {
            match c.attribute.as_str() {
                "hobby" | "pet_affinity" | "drinking" | "smoking" | "sports" | "food" => {
                    n_life += 1
                }
                "values" | "personality" | "relationship_goal" => n_pers += 1,
                _ => {}
            }
        }
        for dm in &persona.partner_preferences.dealmakers {
            if dm.target_dimension == "LifestyleAio" || dm.target_dimension == "LIFESTYLE_AIO" {
                n_life += 1;
            } else {
                n_pers += 1;
            }
        }
        for db in &persona.partner_preferences.dealbreakers {
            if db.target_dimension == "LifestyleAio" || db.target_dimension == "LIFESTYLE_AIO" {
                n_life += 1;
            } else {
                n_pers += 1;
            }
        }
        n_pers += persona.partner_preferences.ism_criteria.len();

        let total = (n_life + n_pers) as f32;
        let (w_life, w_pers) = if total > 0.0 {
            let ratio_life = n_life as f32 / total;
            let ratio_pers = n_pers as f32 / total;
            let wl = (0.35 + 0.15 * (ratio_life - 0.50)).clamp(0.20, 0.50);
            let wp = (0.25 + 0.15 * (ratio_pers - 0.50)).clamp(0.15, 0.40);
            (wl, wp)
        } else {
            (0.35, 0.25)
        };

        let w_crit = 0.25f32;
        let w_tags = (1.00 - (w_life + w_pers + w_crit)).clamp(0.10, 0.20);
        let sum = w_life + w_pers + w_crit + w_tags;
        let (w_life, w_pers, w_crit, w_tags) =
            (w_life / sum, w_pers / sum, w_crit / sum, w_tags / sum);

        let total_criteria = persona.partner_preferences.discovered_attributes.len()
            + persona.partner_preferences.criteria.len()
            + persona.partner_preferences.dealmakers.len()
            + persona.partner_preferences.dealbreakers.len()
            + persona.partner_preferences.ism_criteria.len();

        let (fwd_w, rev_w) = if total_criteria >= 4 {
            (0.65, 0.35)
        } else if total_criteria <= 1 {
            (0.55, 0.45)
        } else {
            (0.60, 0.40)
        };

        (w_life, w_pers, w_crit, w_tags, fwd_w, rev_w)
    }

    fn summarize_dynamic_criteria(&self, persona: &Persona) -> String {
        let mut parts = Vec::new();
        for attr in &persona.partner_preferences.discovered_attributes {
            parts.push(format!("{}: {}", attr.label, attr.value));
        }
        for c in &persona.partner_preferences.criteria {
            parts.push(format!("{}: {}", c.attribute, c.value));
        }
        if parts.is_empty() {
            "Seeking mutually compatible partner".to_string()
        } else {
            parts.join(". ")
        }
    }

    /// Heuristic filter extraction for natural language query strings
    pub fn extract_hard_filters(&self, query: &str) -> HardFilterMetadata {
        let q_lower = query.to_lowercase();
        let mut filters = HardFilterMetadata::default();

        // 1. Gender extraction
        if q_lower.contains("ผู้หญิง")
            || q_lower.contains("ผญ")
            || q_lower.contains("สาว")
            || q_lower.contains("female")
            || q_lower.contains("woman")
            || q_lower.contains("women")
            || q_lower.split_whitespace().any(|w| w == "f" || w == "w")
        {
            filters.target_gender = Some(Gender::Female);
        } else if q_lower.contains("ผู้ชาย")
            || q_lower.contains("ผช")
            || q_lower.contains("หนุ่ม")
            || q_lower.contains("male")
            || q_lower.contains("man")
            || q_lower.contains("men")
            || q_lower.split_whitespace().any(|w| w == "m")
        {
            filters.target_gender = Some(Gender::Male);
        } else if q_lower.contains("non-binary") || q_lower.contains("lgbt") {
            filters.target_gender = Some(Gender::NonBinary);
        }

        // 2. Age extraction
        self.extract_age_range(&q_lower, &mut filters);

        // 3. Smoking habits
        if q_lower.contains("ไม่สูบบุหรี่")
            || q_lower.contains("ไม่สูบ")
            || q_lower.contains("non-smoker")
            || q_lower.contains("no smoking")
            || q_lower.contains("non smoker")
        {
            filters.smoking = Some(HabitStatus::Never);
        } else if q_lower.contains("สูบบุหรี่") || q_lower.contains("smoker") {
            filters.smoking = Some(HabitStatus::Regularly);
        }

        // 4. Drinking habits
        if q_lower.contains("ไม่ดื่ม")
            || q_lower.contains("ไม่กินเหล้า")
            || q_lower.contains("non-drinker")
            || q_lower.contains("no alcohol")
        {
            filters.drinking = Some(HabitStatus::Never);
        } else if q_lower.contains("ดื่มเข้าสังคม")
            || q_lower.contains("social drinker")
            || q_lower.contains("social drinking")
        {
            filters.drinking = Some(HabitStatus::Socially);
        }

        // 5. Location extraction
        if q_lower.contains("กทม")
            || q_lower.contains("กรุงเทพ")
            || q_lower.contains("bangkok")
            || q_lower.contains("bkk")
        {
            filters.location = Some("Bangkok".to_string());
        } else if q_lower.contains("เชียงใหม่")
            || q_lower.contains("chiang mai")
            || q_lower.contains("chiangmai")
        {
            filters.location = Some("Chiang Mai".to_string());
        } else if q_lower.contains("ภูเก็ต") || q_lower.contains("phuket") {
            filters.location = Some("Phuket".to_string());
        }

        // 6. Intent extraction
        if q_lower.contains("หาแฟน")
            || q_lower.contains("serious")
            || q_lower.contains("ความสัมพันธ์จริงจัง")
            || q_lower.contains("แต่งงาน")
        {
            filters.intent = Some(Intent::SeriousRelationship);
        } else if q_lower.contains("เพื่อน")
            || q_lower.contains("friendship")
            || q_lower.contains("friends")
        {
            filters.intent = Some(Intent::Friendship);
        } else if q_lower.contains("เดท") || q_lower.contains("dating") {
            filters.intent = Some(Intent::Dating);
        }

        filters
    }

    fn extract_age_range(&self, q_lower: &str, filters: &mut HardFilterMetadata) {
        for part in q_lower.split(|c: char| [',', ';', ' '].contains(&c)) {
            if let Some((left, right)) = part.split_once('-') {
                if let (Ok(min), Ok(max)) = (left.trim().parse::<u8>(), right.trim().parse::<u8>())
                {
                    if (18..=99).contains(&min) && (min..=99).contains(&max) {
                        filters.min_age = Some(min);
                        filters.max_age = Some(max);
                        return;
                    }
                }
            }
        }

        if let Some(pos) = q_lower.find("under ") {
            let slice = &q_lower[pos + 6..];
            if let Some(word) = slice.split_whitespace().next() {
                if let Ok(max) = word.parse::<u8>() {
                    filters.max_age = Some(max);
                }
            }
        }
        if let Some(pos) = q_lower.find("ไม่เกิน ") {
            let slice = &q_lower[pos + 8..];
            if let Some(word) = slice.split_whitespace().next() {
                if let Ok(max) = word.parse::<u8>() {
                    filters.max_age = Some(max);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::persona::{
        AttributeFilterType, DiscoveredAttribute, PartnerPreferences, Persona, SelfProfile,
    };

    #[test]
    fn test_thai_filter_and_tag_extraction() {
        let planner = QueryPlanner::new();
        let query = "หาแฟน ผญ 22-26 ไม่สูบบุหรี่ #cafehopping #introvert #petlover กทม";

        let plan = planner.plan_match_query(query, None);

        assert_eq!(plan.hard_filters.target_gender, Some(Gender::Female));
        assert_eq!(plan.hard_filters.min_age, Some(22));
        assert_eq!(plan.hard_filters.max_age, Some(26));
        assert_eq!(plan.hard_filters.smoking, Some(HabitStatus::Never));
        assert_eq!(plan.hard_filters.location, Some("Bangkok".to_string()));
        assert_eq!(plan.hard_filters.intent, Some(Intent::SeriousRelationship));

        assert!(plan.expanded_tags.contains(&"#cafehopping".to_string()));
        assert!(plan.expanded_tags.contains(&"#introvert".to_string()));
        assert!(plan.expanded_tags.contains(&"#petlover".to_string()));
    }

    #[test]
    fn test_english_filter_and_tag_extraction() {
        let planner = QueryPlanner::new();
        let query =
            "Looking for female 25-30 in Chiang Mai, non-smoker, loves #workout and #climbing";

        let plan =
            planner.plan_match_query(query, Some("28M software engineer into outdoor sports"));

        assert_eq!(plan.hard_filters.target_gender, Some(Gender::Female));
        assert_eq!(plan.hard_filters.min_age, Some(25));
        assert_eq!(plan.hard_filters.max_age, Some(30));
        assert_eq!(plan.hard_filters.smoking, Some(HabitStatus::Never));
        assert_eq!(plan.hard_filters.location, Some("Chiang Mai".to_string()));

        assert!(plan.expanded_tags.contains(&"#workout".to_string()));
        assert!(plan.expanded_tags.contains(&"#climbing".to_string()));
        assert_eq!(
            plan.seeker_persona,
            Some("28M software engineer into outdoor sports".to_string())
        );
    }

    #[test]
    fn test_two_way_aspect_queries() {
        let planner = QueryPlanner::new();
        let plan =
            planner.plan_match_query("ชอบเล่นบอร์ดเกม ดูอนิเมะ", Some("หนุ่มโปรแกรมเมอร์ ชอบอ่านหนังสือ"));

        assert_eq!(plan.aspect_queries.len(), 4);
        let criteria_query = plan
            .aspect_queries
            .iter()
            .find(|q| q.aspect == ChunkAspect::IdealPartnerCriteria)
            .unwrap();
        assert_eq!(criteria_query.query_text, "หนุ่มโปรแกรมเมอร์ ชอบอ่านหนังสือ");
    }

    #[test]
    fn test_dynamic_persona_query_planning_without_hardcoded_maps() {
        let planner = QueryPlanner::new();

        let seeker = Persona {
            self_profile: SelfProfile {
                display_name: Some("Ken".into()),
                discovered_attributes: vec![
                    DiscoveredAttribute {
                        dimension: "education".into(),
                        label: "สถาบันการศึกษา".into(),
                        value: "จุฬาลงกรณ์มหาวิทยาลัย".into(),
                        evidence: "จบจุฬา".into(),
                        confidence: 0.95,
                        filter_type: AttributeFilterType::Flexible,
                        ontology_path: Some("education/tertiary/chulalongkorn".into()),
                        vibe_vector: None,
                        research_tag: None,
                    },
                    DiscoveredAttribute {
                        dimension: "pet".into(),
                        label: "สัตว์เลี้ยง".into(),
                        value: "ทาสแมว".into(),
                        evidence: "เลี้ยงแมว 2 ตัว".into(),
                        confidence: 0.99,
                        filter_type: AttributeFilterType::Flexible,
                        ontology_path: Some("lifestyle/pets/cats".into()),
                        vibe_vector: None,
                        research_tag: None,
                    },
                ],
                ..Default::default()
            },
            partner_preferences: PartnerPreferences {
                discovered_attributes: vec![
                    DiscoveredAttribute {
                        dimension: "lifestyle".into(),
                        label: "ความสนใจ".into(),
                        value: "ปีนหน้าผา".into(),
                        evidence: "ชอบคนชอบปีนผา".into(),
                        confidence: 0.90,
                        filter_type: AttributeFilterType::Dealmaker,
                        ontology_path: Some("sports/outdoor/climbing".into()),
                        vibe_vector: None,
                        research_tag: None,
                    },
                    DiscoveredAttribute {
                        dimension: "habit".into(),
                        label: "การสูบบุหรี่".into(),
                        value: "สูบบุหรี่".into(),
                        evidence: "ไม่ชอบคนสูบบุหรี่เด็ดขาด".into(),
                        confidence: 1.0,
                        filter_type: AttributeFilterType::Dealbreaker,
                        ontology_path: Some("lifestyle/habits/smoking".into()),
                        vibe_vector: None,
                        research_tag: None,
                    },
                ],
                ..Default::default()
            },
            ..Default::default()
        };

        let plan = planner.plan_from_persona(&seeker);

        // Verify hard filter extracted smoking dealbreaker
        assert_eq!(plan.hard_filters.smoking, Some(HabitStatus::Never));
        assert_eq!(plan.hard_filters.dynamic_dealbreakers.len(), 1);
        assert_eq!(
            plan.hard_filters.dynamic_dealbreakers[0].forbidden_value,
            "สูบบุหรี่"
        );

        // Verify Lifestyle sub-query includes climbing dealmaker and smoking dealbreaker
        let life_q = plan
            .aspect_queries
            .iter()
            .find(|q| q.aspect == ChunkAspect::LifestyleHobbies)
            .unwrap();
        assert!(life_q.query_text.contains("Must have: ความสนใจ (ปีนหน้าผา)"));
        assert!(life_q.query_text.contains("Must avoid: การสูบบุหรี่ (สูบบุหรี่)"));

        // Verify Reverse Reciprocal Probe includes seeker's dynamic self attributes
        let rev_q = plan
            .aspect_queries
            .iter()
            .find(|q| q.aspect == ChunkAspect::IdealPartnerCriteria)
            .unwrap();
        assert!(rev_q
            .query_text
            .contains("สถาบันการศึกษา: จุฬาลงกรณ์มหาวิทยาลัย [path: education/tertiary/chulalongkorn]"));
        assert!(rev_q
            .query_text
            .contains("สัตว์เลี้ยง: ทาสแมว [path: lifestyle/pets/cats]"));

        // Verify Synthesized Persona Tags dynamically extracted from ontology paths & values
        assert!(plan.expanded_tags.contains(&"#climbing".to_string()));
        assert!(plan.expanded_tags.contains(&"#smoking".to_string()));
        assert!(plan.expanded_tags.contains(&"#cats".to_string()));
        assert!(plan.expanded_tags.contains(&"#ทาสแมว".to_string()));
    }
}
