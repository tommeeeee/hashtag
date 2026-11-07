use crate::application::query_planner::{AspectSubQuery, QueryPlan};
use crate::domain::rag_chunks::{
    ChunkAspect, Gender, HabitStatus, HardFilterMetadata, ProfileChunk,
};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub struct ScoredChunk {
    pub chunk: ProfileChunk,
    pub dense_score: f32,
    pub lexical_score: f32,
    pub hashtag_score: f32,
    pub combined_score: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TwoWayBreakdown {
    pub forward_score: f32,
    pub reverse_score: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchResult {
    pub user_id: String,
    pub total_score: f32,
    pub two_way: TwoWayBreakdown,
    pub aspect_scores: HashMap<ChunkAspect, f32>,
    pub matched_snippets: Vec<String>,
    pub matched_hashtags: Vec<String>,
}

pub struct HybridRagEngine {
    pub rrf_k: f32,
    pub dense_weight: f32,
    pub lexical_weight: f32,
    pub hashtag_weight: f32,
}

impl Default for HybridRagEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl HybridRagEngine {
    pub fn new() -> Self {
        Self {
            rrf_k: 60.0,
            dense_weight: 0.50,
            lexical_weight: 0.30,
            hashtag_weight: 0.20,
        }
    }

    /// Checks if a candidate satisfies all strict hard-filter criteria
    pub fn matches_hard_filters(
        candidate_meta: &HardFilterMetadata,
        candidate_age: u8,
        candidate_gender: Gender,
        candidate_location: &str,
        filter: &HardFilterMetadata,
    ) -> bool {
        // Gender check
        if let Some(target_gender) = filter.target_gender {
            if !candidate_gender.matches(&target_gender) {
                return false;
            }
        }

        // Age check
        if let Some(min_age) = filter.min_age {
            if candidate_age < min_age {
                return false;
            }
        }
        if let Some(max_age) = filter.max_age {
            if candidate_age > max_age {
                return false;
            }
        }

        // Location check (case-insensitive substring)
        if let Some(ref loc) = filter.location {
            let filter_loc = loc.to_lowercase();
            let cand_loc = candidate_location.to_lowercase();
            if !cand_loc.contains(&filter_loc) && !filter_loc.contains(&cand_loc) {
                return false;
            }
        }

        // Smoking habit check
        if let Some(pref_smoke) = filter.smoking {
            if let Some(cand_smoke) = candidate_meta.smoking {
                if !cand_smoke.is_compatible_with(&pref_smoke) {
                    return false;
                }
            }
        }

        // Drinking habit check
        if let Some(pref_drink) = filter.drinking {
            if let Some(cand_drink) = candidate_meta.drinking {
                if !cand_drink.is_compatible_with(&pref_drink) {
                    return false;
                }
            }
        }

        // Dynamic dealbreakers check
        for db in &filter.dynamic_dealbreakers {
            // Strict rejection only applies when tolerance is low (< 0.5)
            if db.tolerance >= 0.5 {
                continue;
            }

            let db_forbidden = db.forbidden_value.trim().to_lowercase();
            let db_dim = db.dimension.trim().to_lowercase();
            let db_label = db.label.trim().to_lowercase();
            let db_path_norm = db
                .ontology_path
                .as_ref()
                .map(|p| p.trim_matches('/').to_lowercase());

            // 1. Cross-check smoking/drinking habit status
            if (db_dim.contains("smok") || db_label.contains("บุหรี่") || db_forbidden.contains("สูบ"))
                && matches!(
                    candidate_meta.smoking,
                    Some(HabitStatus::Regularly | HabitStatus::Socially)
                )
            {
                return false;
            }
            if (db_dim.contains("drink")
                || db_dim.contains("alcohol")
                || db_label.contains("ดื่ม")
                || db_label.contains("เหล้า")
                || db_forbidden.contains("ดื่ม"))
                && matches!(candidate_meta.drinking, Some(HabitStatus::Regularly))
            {
                return false;
            }

            // 2. Evaluate against candidate's dynamic dealbreakers
            for cand_db in &candidate_meta.dynamic_dealbreakers {
                // Ontology path matching
                if let (Some(ref db_path), Some(ref cand_path)) =
                    (&db_path_norm, &cand_db.ontology_path)
                {
                    let cand_path_norm = cand_path.trim_matches('/').to_lowercase();
                    if !db_path.is_empty() && !cand_path_norm.is_empty() {
                        if db_path == &cand_path_norm
                            || db_path.starts_with(&format!("{}/", cand_path_norm))
                            || cand_path_norm.starts_with(&format!("{}/", db_path))
                        {
                            return false;
                        }
                    }
                }

                // Forbidden value / label / dimension matching
                if db_forbidden.chars().count() >= 2 {
                    let c_val = cand_db.forbidden_value.trim().to_lowercase();
                    let c_label = cand_db.label.trim().to_lowercase();
                    let c_dim = cand_db.dimension.trim().to_lowercase();

                    if (!c_val.is_empty()
                        && (c_val.contains(&db_forbidden) || db_forbidden.contains(&c_val)))
                        || (!c_label.is_empty()
                            && (c_label.contains(&db_forbidden) || db_forbidden.contains(&c_label)))
                        || (!c_dim.is_empty()
                            && (c_dim.contains(&db_forbidden) || db_forbidden.contains(&c_dim)))
                    {
                        return false;
                    }
                }
            }
        }

        true
    }

    /// Dense cosine similarity calculation
    pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
        if a.is_empty() || a.len() != b.len() {
            return 0.0;
        }
        let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let norm_b: f32 = b.iter().map(|y| y * y).sum::<f32>().sqrt();

        if norm_a == 0.0 || norm_b == 0.0 {
            0.0
        } else {
            (dot / (norm_a * norm_b)).clamp(0.0, 1.0)
        }
    }

    /// Lexical token-overlap and BM25-style term frequency scorer
    pub fn lexical_score(query: &str, document: &str) -> f32 {
        let q_tokens = Self::tokenize(query);
        let doc_tokens = Self::tokenize(document);

        if q_tokens.is_empty() || doc_tokens.is_empty() {
            return 0.0;
        }

        let mut doc_counts = HashMap::new();
        for token in &doc_tokens {
            *doc_counts.entry(token).or_insert(0) += 1;
        }

        let doc_len = doc_tokens.len() as f32;
        let avg_len = 25.0; // standard reference length
        let k1 = 1.2;
        let b = 0.75;

        let mut score = 0.0;
        for token in &q_tokens {
            if let Some(&tf) = doc_counts.get(token) {
                let tf = tf as f32;
                // BM25 term saturation
                let term_score =
                    (tf * (k1 + 1.0)) / (tf + k1 * (1.0 - b + b * (doc_len / avg_len)));
                score += term_score;
            }
        }

        // Normalize by query length
        (score / (q_tokens.len() as f32 * 1.5)).clamp(0.0, 1.0)
    }

    /// Exact hashtag matching score: ratio of query tags matched in chunk
    pub fn hashtag_score(query_tags: &[String], chunk_tags: &[String]) -> f32 {
        if query_tags.is_empty() || chunk_tags.is_empty() {
            return 0.0;
        }

        let chunk_set: HashSet<String> = chunk_tags
            .iter()
            .map(|t| t.trim_start_matches('#').to_lowercase())
            .collect();

        let mut matched = 0;
        for q_tag in query_tags {
            let clean_q = q_tag.trim_start_matches('#').to_lowercase();
            if chunk_set.contains(&clean_q) {
                matched += 1;
            }
        }

        (matched as f32 / query_tags.len() as f32).clamp(0.0, 1.0)
    }

    /// Tokenize text into words / n-grams (handles English & simple Thai sub-tokens)
    fn tokenize(text: &str) -> HashSet<String> {
        let lower = text.to_lowercase();
        let mut tokens = HashSet::new();

        for word in lower.split(|c: char| !c.is_alphanumeric() && c != '#') {
            if word.len() >= 2 {
                tokens.insert(word.to_string());
                // Simple 3-gram character shingles for Thai text to catch substring matches
                if word.chars().any(|c| c >= '\u{0e00}' && c <= '\u{0e7f}') {
                    let chars: Vec<char> = word.chars().collect();
                    for window in chars.windows(3) {
                        tokens.insert(window.iter().collect::<String>());
                    }
                }
            }
        }

        tokens
    }

    /// Score a single aspect chunk against a sub-query
    pub fn score_chunk(
        &self,
        chunk: &ProfileChunk,
        sub_query: &AspectSubQuery,
        query_embedding: Option<&[f32]>,
        query_tags: &[String],
    ) -> ScoredChunk {
        let dense_score = match (query_embedding, &chunk.embedding) {
            (Some(q_emb), Some(c_emb)) => Self::cosine_similarity(q_emb, c_emb),
            _ => 0.0,
        };

        let lexical = Self::lexical_score(&sub_query.query_text, &chunk.contextual_text);
        let tag_score = Self::hashtag_score(query_tags, &chunk.hashtags);

        let combined = if chunk.embedding.is_some() && query_embedding.is_some() {
            self.dense_weight * dense_score
                + self.lexical_weight * lexical
                + self.hashtag_weight * tag_score
        } else {
            // If no dense embedding is provided, rely on lexical + hashtag
            0.60 * lexical + 0.40 * tag_score
        };

        ScoredChunk {
            chunk: chunk.clone(),
            dense_score,
            lexical_score: lexical,
            hashtag_score: tag_score,
            combined_score: combined,
        }
    }

    /// High-Recall Hybrid Retrieval with Reciprocal Rank Fusion & Two-Way Reranking
    pub fn retrieve_and_rerank(
        &self,
        plan: &QueryPlan,
        all_chunks: &[ProfileChunk],
        query_embeddings: &HashMap<ChunkAspect, Vec<f32>>,
        candidate_demographics: &HashMap<String, (u8, Gender, String)>,
        top_k: usize,
    ) -> Vec<MatchResult> {
        // Step 1: Pre-filter chunks by hard filters
        let mut eligible_chunks_by_aspect: HashMap<ChunkAspect, Vec<ScoredChunk>> = HashMap::new();

        for chunk in all_chunks {
            if let Some((age, gender, loc)) = candidate_demographics.get(&chunk.user_id) {
                if !Self::matches_hard_filters(
                    &chunk.metadata,
                    *age,
                    *gender,
                    loc,
                    &plan.hard_filters,
                ) {
                    continue; // Skip chunks from candidates violating hard filters
                }
            }

            // Find matching aspect sub-query
            if let Some(sub_query) = plan
                .aspect_queries
                .iter()
                .find(|q| q.aspect == chunk.aspect)
            {
                let q_emb = query_embeddings.get(&chunk.aspect).map(|v| v.as_slice());
                let scored = self.score_chunk(chunk, sub_query, q_emb, &plan.expanded_tags);
                eligible_chunks_by_aspect
                    .entry(chunk.aspect)
                    .or_default()
                    .push(scored);
            }
        }

        // Step 2: Sort each aspect ranking and compute RRF
        let mut user_rrf_scores: HashMap<String, f32> = HashMap::new();
        let mut user_aspect_scores: HashMap<String, HashMap<ChunkAspect, f32>> = HashMap::new();
        let mut user_snippets: HashMap<String, Vec<String>> = HashMap::new();
        let mut user_matched_tags: HashMap<String, HashSet<String>> = HashMap::new();

        let aspect_weights: HashMap<ChunkAspect, f32> = plan
            .aspect_queries
            .iter()
            .map(|q| (q.aspect, q.weight))
            .collect();

        for (aspect, mut scored_list) in eligible_chunks_by_aspect {
            scored_list.sort_by(|a, b| {
                b.combined_score
                    .partial_cmp(&a.combined_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            let aspect_w = *aspect_weights.get(&aspect).unwrap_or(&0.25);

            for (rank, item) in scored_list.iter().enumerate() {
                let rank_val = (rank + 1) as f32;
                let rrf_point = aspect_w * (1.0 / (self.rrf_k + rank_val));

                *user_rrf_scores
                    .entry(item.chunk.user_id.clone())
                    .or_insert(0.0) += rrf_point;

                user_aspect_scores
                    .entry(item.chunk.user_id.clone())
                    .or_default()
                    .insert(aspect, item.combined_score);

                // Collect snippets if score is notable
                if item.combined_score > 0.05 {
                    user_snippets
                        .entry(item.chunk.user_id.clone())
                        .or_default()
                        .push(format!(
                            "{}: {}",
                            aspect.display_name(),
                            item.chunk.raw_text
                        ));
                }

                // Collect matched tags
                for q_tag in &plan.expanded_tags {
                    let clean_q = q_tag.trim_start_matches('#').to_lowercase();
                    for c_tag in &item.chunk.hashtags {
                        if c_tag.trim_start_matches('#').to_lowercase() == clean_q {
                            user_matched_tags
                                .entry(item.chunk.user_id.clone())
                                .or_default()
                                .insert(c_tag.clone());
                        }
                    }
                }
            }
        }

        // Step 3: Two-Way Reranking with Max-Aspect Boosting
        let mut results = Vec::new();

        for (user_id, rrf_score) in user_rrf_scores {
            let aspect_map = user_aspect_scores.remove(&user_id).unwrap_or_default();

            // Forward score: Lifestyle + Personality
            let lifestyle = *aspect_map
                .get(&ChunkAspect::LifestyleHobbies)
                .unwrap_or(&0.0);
            let personality = *aspect_map
                .get(&ChunkAspect::PersonalityValues)
                .unwrap_or(&0.0);
            let persona = *aspect_map
                .get(&ChunkAspect::SynthesizedPersonaTags)
                .unwrap_or(&0.0);
            let forward_raw = 0.50 * lifestyle + 0.30 * personality + 0.20 * persona;

            // Reverse score: Candidate Ideal Partner Criteria matched with seeker persona
            let criteria_score = *aspect_map
                .get(&ChunkAspect::IdealPartnerCriteria)
                .unwrap_or(&0.0);
            let reverse_raw = criteria_score;

            // Max-aspect boost: prevent dilution if one facet is an extraordinary match
            let max_aspect_score = aspect_map.values().cloned().fold(0.0f32, f32::max);
            let boost = if max_aspect_score > 0.6 {
                (max_aspect_score - 0.6) * 0.25
            } else {
                0.0
            };

            let two_way_score =
                plan.forward_weight * forward_raw + plan.reverse_weight * reverse_raw + boost;

            // Blend with RRF rank score for high recall
            let final_score = (two_way_score * 0.70 + (rrf_score * 50.0) * 0.30).clamp(0.0, 1.0);

            let snippets = user_snippets.remove(&user_id).unwrap_or_default();
            let mut tags: Vec<String> = user_matched_tags
                .remove(&user_id)
                .unwrap_or_default()
                .into_iter()
                .collect();
            tags.sort();

            results.push(MatchResult {
                user_id,
                total_score: final_score,
                two_way: TwoWayBreakdown {
                    forward_score: forward_raw,
                    reverse_score: reverse_raw,
                },
                aspect_scores: aspect_map,
                matched_snippets: snippets,
                matched_hashtags: tags,
            });
        }

        // Sort descending by total score
        results.sort_by(|a, b| {
            b.total_score
                .partial_cmp(&a.total_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        results.truncate(top_k);
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::query_planner::QueryPlanner;
    use crate::domain::rag_chunks::HabitStatus;

    #[test]
    fn test_hard_filter_exclusion() {
        let filter = HardFilterMetadata {
            target_gender: Some(Gender::Female),
            min_age: Some(20),
            max_age: Some(25),
            location: Some("Bangkok".into()),
            smoking: Some(HabitStatus::Never),
            ..Default::default()
        };

        let candidate_cand = HardFilterMetadata {
            smoking: Some(HabitStatus::Regularly),
            ..Default::default()
        };

        // Candidate smokes -> rejected
        assert!(!HybridRagEngine::matches_hard_filters(
            &candidate_cand,
            23,
            Gender::Female,
            "Bangkok",
            &filter
        ));

        // Candidate age 28 -> rejected
        let candidate_cand2 = HardFilterMetadata {
            smoking: Some(HabitStatus::Never),
            ..Default::default()
        };
        assert!(!HybridRagEngine::matches_hard_filters(
            &candidate_cand2,
            28,
            Gender::Female,
            "Bangkok",
            &filter
        ));

        // Candidate matches everything -> accepted
        assert!(HybridRagEngine::matches_hard_filters(
            &candidate_cand2,
            24,
            Gender::Female,
            "Bangkok",
            &filter
        ));
    }

    #[test]
    fn test_cosine_similarity() {
        let v1 = vec![1.0, 0.0, 0.0];
        let v2 = vec![1.0, 0.0, 0.0];
        let v3 = vec![0.0, 1.0, 0.0];

        assert!((HybridRagEngine::cosine_similarity(&v1, &v2) - 1.0).abs() < 1e-5);
        assert!((HybridRagEngine::cosine_similarity(&v1, &v3) - 0.0).abs() < 1e-5);
    }

    #[test]
    fn test_lexical_and_hashtag_scoring() {
        let query = "cafe hopping and cats";
        let doc = "I love cafe hopping around town and spending time with my cats #cafe #cats";

        let lex = HybridRagEngine::lexical_score(query, doc);
        assert!(lex > 0.3);

        let q_tags = vec!["#cafe".into(), "#cats".into()];
        let c_tags = vec!["#cafe".into(), "#coffee".into(), "#cats".into()];
        let tag_score = HybridRagEngine::hashtag_score(&q_tags, &c_tags);
        assert!((tag_score - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_hybrid_retrieval_and_rrf() {
        let planner = QueryPlanner::new();
        let plan = planner.plan_match_query("ชอบไปคาเฟ่ เล่นโยคะ ทาสแมว", Some("หนุ่มโปรแกรมเมอร์"));

        let chunk1 = ProfileChunk {
            chunk_id: "u1_lifestyle".into(),
            user_id: "user_1".into(),
            aspect: ChunkAspect::LifestyleHobbies,
            contextual_text: "ชอบไปคาเฟ่ ถ่ายรูป เล่นโยคะ #cafehopping #yoga".into(),
            raw_text: "ชอบไปคาเฟ่ ถ่ายรูป เล่นโยคะ".into(),
            hashtags: vec!["#cafehopping".into(), "#yoga".into(), "#ทาสแมว".into()],
            metadata: HardFilterMetadata::default(),
            embedding: None,
        };

        let chunk2 = ProfileChunk {
            chunk_id: "u2_lifestyle".into(),
            user_id: "user_2".into(),
            aspect: ChunkAspect::LifestyleHobbies,
            contextual_text: "เล่นเกม ขับรถซิ่ง #gaming #cars".into(),
            raw_text: "เล่นเกม ขับรถซิ่ง".into(),
            hashtags: vec!["#gaming".into(), "#cars".into()],
            metadata: HardFilterMetadata::default(),
            embedding: None,
        };

        let mut demographics = HashMap::new();
        demographics.insert("user_1".into(), (24, Gender::Female, "Bangkok".into()));
        demographics.insert("user_2".into(), (25, Gender::Female, "Bangkok".into()));

        let engine = HybridRagEngine::new();
        let results = engine.retrieve_and_rerank(
            &plan,
            &[chunk1, chunk2],
            &HashMap::new(),
            &demographics,
            10,
        );

        assert!(!results.is_empty());
        assert_eq!(results[0].user_id, "user_1");
        assert!(results[0].total_score > 0.0);
        assert!(
            results[0].matched_hashtags.contains(&"#ทาสแมว".to_string())
                || results[0]
                    .matched_hashtags
                    .contains(&"#cafehopping".to_string())
        );
    }
}
