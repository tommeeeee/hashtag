//! Hybrid RAG retrieval, reciprocal filter evaluation, and grounded match explanation.
use super::*;
use crate::application::query_planner::QueryPlanner;
use crate::domain::entities::{Candidate, Profile};
use crate::domain::rag_chunks::ChunkAspect;
use crate::infrastructure::hybrid_rag::HybridRagEngine;
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

struct RankedProfile {
    profile: Profile,
    similarity: f64,
    index: usize,
}

impl PartialEq for RankedProfile {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for RankedProfile {}

impl PartialOrd for RankedProfile {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RankedProfile {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .similarity
            .total_cmp(&self.similarity)
            .then_with(|| self.profile.id.cmp(&other.profile.id))
            .then_with(|| self.index.cmp(&other.index))
    }
}

pub async fn find_matches(
    prompt: &str,
    profiles: Vec<Profile>,
    store: &crate::infrastructure::store::Store,
) -> Result<Vec<MatchResult>, String> {
    find_matches_with_user(prompt, None, profiles, store).await
}

pub async fn find_matches_with_user(
    prompt: &str,
    user: Option<&Profile>,
    profiles: Vec<Profile>,
    store: &crate::infrastructure::store::Store,
) -> Result<Vec<MatchResult>, String> {
    if profiles.len() > MAX_CANDIDATES {
        return Err(
            "Candidate pool exceeds bounded local retrieval limit; use paginated vector retrieval"
                .into(),
        );
    }
    let profile_ids: HashSet<&str> = profiles.iter().map(|p| p.id.as_str()).collect();
    let mut cached = Vec::with_capacity(profiles.len());
    if let Ok(all_cached) = store.list("embedding", None).await {
        for value in all_cached {
            if let Ok(record) = serde_json::from_value::<EmbeddingRecord>(value) {
                if profile_ids.contains(record.profile_id.as_str()) {
                    cached.push(record);
                }
            }
        }
    } else {
        for profile in &profiles {
            if let Some(value) = store
                .get("embedding", &profile.id)
                .await
                .map_err(|_| "Cannot read embedding cache")?
            {
                if let Ok(record) = serde_json::from_value::<EmbeddingRecord>(value) {
                    cached.push(record);
                }
            }
        }
    }
    let embeddings = build_embeddings(&profiles, &cached).await?;
    for record in &embeddings {
        if !cached.iter().any(|r| {
            r.profile_id == record.profile_id
                && r.model == record.model
                && r.source == record.source
                && r.vector == record.vector
        }) {
            store
                .put(
                    "embedding",
                    &record.profile_id,
                    &record.profile_id,
                    "",
                    serde_json::to_value(record).map_err(|_| "Cannot serialize embedding")?,
                )
                .await
                .map_err(|_| "Cannot persist embedding cache")?;
        }
    }
    find_matches_cached_with_user(prompt, user, profiles, &embeddings).await
}

pub async fn find_matches_cached(
    prompt: &str,
    profiles: Vec<Profile>,
    cached: &[EmbeddingRecord],
) -> Result<Vec<MatchResult>, String> {
    find_matches_cached_with_user(prompt, None, profiles, cached).await
}

/// Decomposes a stored Profile into 4 multi-aspect chunks (Lifestyle & Hobbies,
/// Personality & Values, Ideal Partner Criteria, Synthesized Persona Tags) for Hybrid RAG.

pub async fn find_matches_cached_with_user(
    prompt: &str,
    user: Option<&Profile>,
    profiles: Vec<Profile>,
    cached: &[EmbeddingRecord],
) -> Result<Vec<MatchResult>, String> {
    if prompt.trim().is_empty() || prompt.chars().count() > 2000 {
        return Err("Prompt must contain 1..2000 characters".into());
    }
    if profiles.len() > MAX_CANDIDATES {
        return Err(
            "Candidate pool exceeds bounded local retrieval limit; use paginated vector retrieval"
                .into(),
        );
    }
    if profiles.is_empty() {
        return Ok(vec![]);
    }
    let provider = Provider::from_env()?;
    let criteria = extract_prompt_criteria(&provider, prompt).await?;

    // HARD FILTER STAGE 1: Candidate evaluation enforces strict criteria rules FIRST.
    // Candidates failing ANY hard constraint or mutual requirement are strictly excluded.
    let qualifying_profiles: Vec<Profile> = profiles
        .into_iter()
        .filter(|p| evaluate_candidate_hard_filters(p, user, &criteria).is_ok())
        .collect();

    if qualifying_profiles.is_empty() {
        return Ok(vec![]);
    }

    let records = build_embeddings(&qualifying_profiles, cached).await?;
    let vectors: HashMap<_, _> = records
        .into_iter()
        .map(|r| (r.profile_id, r.vector))
        .collect();
    let query_vector = provider.embeddings(&[prompt.to_owned()]).await?.remove(0);

    // RANKING STAGE 2: Multi-Aspect Hybrid RAG retrieval & scoring
    // Only candidates that satisfy 100% of hard constraints are scored and ranked.
    let planner = QueryPlanner::new();
    let seeker_persona = user.map(|u| {
        format!(
            "{} {} {}",
            u.display_name,
            u.hobbies.join(" "),
            u.preferences
        )
    });
    let plan = planner.plan_match_query(prompt, seeker_persona.as_deref());
    let evaluated = rank_qualified_profiles(
        qualifying_profiles,
        user,
        &criteria,
        &query_vector,
        &vectors,
        &plan,
    );

    let matches: Vec<MatchResult> = evaluated
        .into_iter()
        .map(|(p, eval)| MatchResult {
            profile: Candidate::from(&p),
            score: eval.vector_similarity,
            reason: eval.reason,
        })
        .collect();

    explain_matches(&provider, prompt, matches).await
}

pub(super) fn rank_qualified_profiles(
    profiles: Vec<Profile>,
    user: Option<&Profile>,
    criteria: &PromptCriteria,
    query_vector: &[f32],
    vectors: &HashMap<String, Vec<f32>>,
    plan: &crate::application::query_planner::QueryPlan,
) -> Vec<(Profile, CandidateEvaluation)> {
    let engine = HybridRagEngine::new();
    let mut top_profiles = BinaryHeap::with_capacity(MAX_RESULTS + 1);
    for (index, p) in profiles.into_iter().enumerate() {
        let Some(vec) = vectors.get(&p.id) else {
            continue;
        };
        let Some(base_similarity) = ranking_base_similarity(&p, user, criteria, query_vector, vec)
        else {
            continue;
        };

        let chunks = profile_to_chunks(&p);
        let mut lifestyle = 0.0;
        let mut personality = 0.0;
        let mut persona = 0.0;
        let mut reverse = 0.0;
        let mut max_aspect = 0.0f32;
        for chunk in &chunks {
            if let Some(sub_q) = plan
                .aspect_queries
                .iter()
                .find(|q| q.aspect == chunk.aspect)
            {
                let scored =
                    engine.score_chunk(chunk, sub_q, Some(query_vector), &plan.expanded_tags);
                max_aspect = max_aspect.max(scored.combined_score);
                match chunk.aspect {
                    ChunkAspect::LifestyleHobbies => lifestyle = scored.combined_score,
                    ChunkAspect::PersonalityValues => personality = scored.combined_score,
                    ChunkAspect::SynthesizedPersonaTags => persona = scored.combined_score,
                    ChunkAspect::IdealPartnerCriteria => reverse = scored.combined_score,
                }
            }
        }

        let forward_raw = 0.50 * lifestyle + 0.30 * personality + 0.20 * persona;
        let boost = if max_aspect > 0.6 {
            (max_aspect - 0.6) * 0.25
        } else {
            0.0
        };
        let two_way = plan.forward_weight * forward_raw + plan.reverse_weight * reverse + boost;

        let ranked = RankedProfile {
            profile: p,
            similarity: (base_similarity * 0.50 + two_way as f64 * 0.50).clamp(0.0, 1.0),
            index,
        };
        if top_profiles.len() < MAX_RESULTS {
            top_profiles.push(ranked);
        } else if ranked < *top_profiles.peek().expect("non-empty bounded heap") {
            top_profiles.pop();
            top_profiles.push(ranked);
        }
    }

    let mut top_profiles = top_profiles.into_vec();
    top_profiles.sort_by(|a, b| {
        b.similarity
            .total_cmp(&a.similarity)
            .then(a.profile.id.cmp(&b.profile.id))
            .then(a.index.cmp(&b.index))
    });

    top_profiles
        .into_iter()
        .filter_map(|ranked| {
            let mut evaluation = score_candidate(
                &ranked.profile,
                user,
                criteria,
                query_vector,
                vectors.get(&ranked.profile.id)?,
            )?;
            evaluation.vector_similarity = ranked.similarity;
            Some((ranked.profile, evaluation))
        })
        .collect()
}

fn ranking_base_similarity(
    profile: &Profile,
    user: Option<&Profile>,
    criteria: &PromptCriteria,
    query_vector: &[f32],
    profile_vector: &[f32],
) -> Option<f64> {
    evaluate_candidate_hard_filters(profile, user, criteria).ok()?;
    let raw_similarity = cosine(query_vector, profile_vector).clamp(0.0, 1.0);
    let (astrology_bonus, _) = evaluate_astrology_and_birth_chart(profile, user);
    let visual_match = criteria.tags.iter().any(|tag| {
        let tag_lower = tag.to_lowercase();
        profile.visual_archetypes.iter().any(|archetype| {
            let archetype_lower = archetype.to_lowercase();
            archetype_lower.contains(&tag_lower) || tag_lower.contains(&archetype_lower)
        }) || profile
            .visual_summary
            .as_ref()
            .is_some_and(|summary| summary.to_lowercase().contains(&tag_lower))
    });
    let visual_bonus = if visual_match { 0.08 } else { 0.0 };
    Some((raw_similarity + astrology_bonus + visual_bonus).clamp(0.0, 1.0))
}

pub(super) async fn explain_matches(
    _provider: &Provider,
    prompt: &str,
    mut matches: Vec<MatchResult>,
) -> Result<Vec<MatchResult>, String> {
    if matches.is_empty() {
        return Ok(matches);
    }

    let planner = QueryPlanner::new();
    let plan = planner.plan_match_query(prompt, None);
    let engine = HybridRagEngine::new();

    for m in &mut matches {
        let chunks = candidate_to_chunks(&m.profile);
        let mut aspect_scores = HashMap::new();
        let mut snippets = Vec::new();
        let mut matched_tags = HashSet::new();

        for chunk in &chunks {
            if let Some(sub_q) = plan
                .aspect_queries
                .iter()
                .find(|q| q.aspect == chunk.aspect)
            {
                let scored = engine.score_chunk(chunk, sub_q, None, &plan.expanded_tags);
                aspect_scores.insert(chunk.aspect, scored.combined_score);
                if scored.combined_score > 0.05 {
                    snippets.push(format!(
                        "{}: {}",
                        chunk.aspect.display_name(),
                        chunk.raw_text
                    ));
                }
                for q_tag in &plan.expanded_tags {
                    let clean_q = q_tag.trim_start_matches('#').to_lowercase();
                    for c_tag in &chunk.hashtags {
                        if c_tag.trim_start_matches('#').to_lowercase() == clean_q {
                            matched_tags.insert(c_tag.clone());
                        }
                    }
                }
            }
        }

        let mut matched_aspect_names: Vec<&'static str> = Vec::new();
        for aspect in &[
            ChunkAspect::LifestyleHobbies,
            ChunkAspect::PersonalityValues,
            ChunkAspect::IdealPartnerCriteria,
            ChunkAspect::SynthesizedPersonaTags,
        ] {
            if let Some(&s) = aspect_scores.get(aspect) {
                if s > 0.05 {
                    matched_aspect_names.push(aspect.display_name());
                }
            }
        }

        let aspect_desc = if matched_aspect_names.is_empty() {
            "Shared lifestyle & persona".to_string()
        } else {
            matched_aspect_names.join(", ")
        };

        let mut tags_sorted: Vec<String> = matched_tags.into_iter().collect();
        tags_sorted.sort();
        let tags_desc = if tags_sorted.is_empty() {
            if m.profile.hobbies.is_empty() {
                "lifestyle compatibility".to_string()
            } else {
                m.profile
                    .hobbies
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        } else {
            tags_sorted.join(" ")
        };

        let snippet_desc = if snippets.is_empty() {
            format!("{}: {}", m.profile.display_name, m.profile.occupation)
        } else {
            snippets
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ")
        };

        let explanation = format!(
            "Grounded in {} with tags [{}]. Highlights: {}.",
            aspect_desc, tags_desc, snippet_desc
        );

        // Preserve the criteria breakdown prefix and augment with grounded explanation
        m.reason = format!("{} Explanation: {}", m.reason, explanation);
    }

    Ok(matches)
}

/// Production retrieval runs hybrid search in PostgreSQL (relational filters + HNSW vector cosine distance),
/// followed by strict criteria and mutual constraints verification.
pub async fn search_store(
    prompt: &str,
    user_id: &str,
    store: &crate::infrastructure::store::Store,
) -> Result<Vec<MatchResult>, String> {
    if prompt.trim().is_empty() || prompt.chars().count() > 2000 {
        return Err("Prompt must contain 1..2000 characters".into());
    }

    let user_profile: Option<Profile> = match store.get("profile", user_id).await {
        Ok(Some(val)) => serde_json::from_value(val).ok(),
        _ => None,
    };

    if store.db.get_database_backend() != DatabaseBackend::Postgres {
        let mut blocked_peers = HashSet::new();
        for b in store
            .participant_records("block", user_id)
            .await
            .map_err(|_| "Cannot check blocks")?
        {
            if let Some(u) = b["user_id"].as_str() {
                if u != user_id {
                    blocked_peers.insert(u.to_owned());
                }
            }
            if let Some(bl) = b["blocked_id"].as_str() {
                if bl != user_id {
                    blocked_peers.insert(bl.to_owned());
                }
            }
        }

        let mut profiles = Vec::new();
        for value in store
            .list("profile", None)
            .await
            .map_err(|_| "Cannot read profiles")?
        {
            let p: Profile = serde_json::from_value(value).map_err(|_| "Invalid stored profile")?;
            if p.id == user_id || blocked_peers.contains(&p.id) {
                continue;
            }
            profiles.push(p);
        }
        return find_matches_with_user(prompt, user_profile.as_ref(), profiles, store).await;
    }

    let provider = Provider::from_env()?;
    if provider.dimensions != 1536 {
        return Err("PostgreSQL schema requires 1536 embedding dimensions".into());
    }
    let criteria = extract_prompt_criteria(&provider, prompt).await?;

    let query_vector = provider.embeddings(&[prompt.to_owned()]).await?.remove(0);
    let literal = serde_json::to_string(&query_vector).map_err(|_| "Invalid query embedding")?;
    let country = criteria.country.clone().unwrap_or_default().to_lowercase();
    let gender = criteria
        .gender
        .clone()
        .map(|s| normalize_gender(&s))
        .unwrap_or_default();

    // SQL hybrid query: relational hard filters + HNSW vector cosine distance ordering
    let sql = r#"SELECT p.data, (v.embedding <=> $1::vector) AS distance
        FROM profile_vectors v JOIN records p ON p.kind='profile' AND p.id=v.profile_id
        WHERE p.id<>$2 AND v.model=$3
        AND NOT EXISTS (SELECT 1 FROM records b WHERE b.kind='block' AND ((b.owner=$2 AND b.peer=p.id) OR (b.owner=p.id AND b.peer=$2)))
        AND ($4='' OR lower(p.data::jsonb->>'country')=$4)
        AND ($5='' OR CASE lower(p.data::jsonb->>'gender') WHEN 'woman' THEN 'female' WHEN 'women' THEN 'female' WHEN 'ผู้หญิง' THEN 'female' WHEN 'man' THEN 'male' WHEN 'men' THEN 'male' WHEN 'ผู้ชาย' THEN 'male' ELSE lower(p.data::jsonb->>'gender') END=$5)
        AND (p.data::jsonb->>'birth_date') ~ '^\d{4}-\d{2}-\d{2}$'
        AND EXTRACT(YEAR FROM age(CURRENT_DATE,(p.data::jsonb->>'birth_date')::date)) BETWEEN $6 AND $7
        ORDER BY v.embedding <=> $1::vector LIMIT 50"#;

    let rows = store
        .db
        .query_all(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            sql,
            vec![
                literal.into(),
                user_id.to_owned().into(),
                provider.embedding_model.clone().into(),
                country.into(),
                gender.into(),
                (criteria.min_age.unwrap_or(18) as i32).into(),
                (criteria.max_age.unwrap_or(120) as i32).into(),
            ],
        ))
        .await
        .map_err(|_| "PostgreSQL vector retrieval failed")?;

    let mut evaluated: Vec<(Profile, CandidateEvaluation)> = Vec::new();
    for row in rows {
        let data: String = row
            .try_get("", "data")
            .map_err(|_| "Invalid vector search row")?;
        let p: Profile = serde_json::from_str(&data).map_err(|_| "Invalid stored profile")?;
        let distance: f64 = row
            .try_get("", "distance")
            .map_err(|_| "Invalid vector distance")?;

        // Run full strict hard filters and mutual constraints check
        if let Ok(mut breakdown) =
            evaluate_candidate_hard_filters(&p, user_profile.as_ref(), &criteria)
        {
            let raw_similarity = (1.0 - distance).clamp(0.0, 1.0);
            let (astro_bonus, astro_summary) =
                evaluate_astrology_and_birth_chart(&p, user_profile.as_ref());
            let (shared_with_user, matched_prompt_hobbies) =
                compute_shared_interests_detail(&p, user_profile.as_ref(), &criteria);
            let similarity = (raw_similarity + astro_bonus).clamp(0.0, 1.0);
            breakdown.vector_similarity = similarity;

            let matched_tags_desc = if breakdown.matched_tags.is_empty() {
                "none specified".into()
            } else {
                breakdown.matched_tags.join(", ")
            };
            let intent_desc = breakdown
                .matched_intent
                .clone()
                .unwrap_or_else(|| "unspecified".into());
            let shared_user_desc = if shared_with_user.is_empty() {
                if matched_prompt_hobbies.is_empty() {
                    p.hobbies.join(", ")
                } else {
                    matched_prompt_hobbies.join(", ")
                }
            } else {
                shared_with_user.join(", ")
            };

            let reason = format!(
                "Vector similarity: {:.2}. Criteria breakdown: [Matched tags: {}; Shared hobbies: {}; All interests: {}; Intent: {}; Location: {}; Occupation/Education: {} / {}; Hard filters: 100% satisfied; Mutual constraints: satisfied]. Astrology & Birth Chart: [{}]. Retrieved from interests: {}.",
                similarity,
                matched_tags_desc,
                shared_user_desc,
                p.hobbies.join(", "),
                intent_desc,
                p.country,
                p.occupation,
                p.education,
                astro_summary,
                p.hobbies.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
            );

            evaluated.push((
                p,
                CandidateEvaluation {
                    passed_hard_filters: true,
                    passed_mutual_constraints: true,
                    matched_tags: breakdown.matched_tags.clone(),
                    matched_intent: breakdown.matched_intent.clone(),
                    vector_similarity: similarity,
                    breakdown,
                    reason,
                },
            ));
        }
    }

    let planner = QueryPlanner::new();
    let seeker_persona = user_profile.as_ref().map(|u| {
        format!(
            "{} {} {}",
            u.display_name,
            u.hobbies.join(" "),
            u.preferences
        )
    });
    let plan = planner.plan_match_query(prompt, seeker_persona.as_deref());
    let engine = HybridRagEngine::new();

    for (p, eval) in &mut evaluated {
        let chunks = profile_to_chunks(p);
        let mut aspect_scores = HashMap::new();
        for chunk in &chunks {
            if let Some(sub_q) = plan
                .aspect_queries
                .iter()
                .find(|q| q.aspect == chunk.aspect)
            {
                let scored =
                    engine.score_chunk(chunk, sub_q, Some(&query_vector), &plan.expanded_tags);
                aspect_scores.insert(chunk.aspect, scored.combined_score);
            }
        }
        let lifestyle = *aspect_scores
            .get(&ChunkAspect::LifestyleHobbies)
            .unwrap_or(&0.0);
        let personality = *aspect_scores
            .get(&ChunkAspect::PersonalityValues)
            .unwrap_or(&0.0);
        let persona = *aspect_scores
            .get(&ChunkAspect::SynthesizedPersonaTags)
            .unwrap_or(&0.0);
        let forward_raw = 0.50 * lifestyle + 0.30 * personality + 0.20 * persona;
        let reverse_raw = *aspect_scores
            .get(&ChunkAspect::IdealPartnerCriteria)
            .unwrap_or(&0.0);
        let max_aspect = aspect_scores.values().cloned().fold(0.0f32, f32::max);
        let boost = if max_aspect > 0.6 {
            (max_aspect - 0.6) * 0.25
        } else {
            0.0
        };
        let two_way = plan.forward_weight * forward_raw + plan.reverse_weight * reverse_raw + boost;

        eval.vector_similarity =
            (eval.vector_similarity * 0.50 + two_way as f64 * 0.50).clamp(0.0, 1.0);
    }

    evaluated.sort_by(|a, b| {
        b.1.vector_similarity
            .total_cmp(&a.1.vector_similarity)
            .then(a.0.id.cmp(&b.0.id))
    });
    evaluated.truncate(MAX_RESULTS);

    let matches: Vec<MatchResult> = evaluated
        .into_iter()
        .map(|(p, eval)| MatchResult {
            profile: Candidate::from(&p),
            score: eval.vector_similarity,
            reason: eval.reason,
        })
        .collect();

    if matches.is_empty() {
        return Ok(matches);
    }
    explain_matches(&provider, prompt, matches).await
}
