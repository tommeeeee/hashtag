//! Contextual chunk formatting, hashtag normalization, and profile decomposition.
use super::types::*;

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
