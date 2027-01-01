use super::*;
use crate::application::query_planner::QueryPlanner;
use crate::domain::entities::{Candidate, Profile};
use crate::domain::rag_chunks::ChunkAspect;
use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::process::Command;
use std::time::{Duration, Instant};

fn test_profile(
    id: &str,
    name: &str,
    gender: &str,
    country: &str,
    hobbies: Vec<&str>,
    pref: &str,
) -> Profile {
    Profile {
        id: id.into(),
        display_name: name.into(),
        status: "Active".into(),
        education: "University".into(),
        birth_date: "1996-05-15".into(),
        gender: gender.into(),
        occupation: "Engineer".into(),
        hobbies: hobbies.into_iter().map(String::from).collect(),
        preferences: pref.into(),
        country: country.into(),
        birth_chart: None,
        visual_archetypes: vec![],
        visual_summary: None,
    }
}

#[test]
#[ignore = "local performance benchmark; run as documented in backend/RANKING_BENCHMARK.md"]
fn benchmark_ranking_path_10k_profiles() {
    const PROFILE_COUNT: usize = 10_000;
    const DEFAULT_WARMUPS: usize = 3;
    const DEFAULT_ITERATIONS: usize = 30;

    fn env_count(name: &str, default: usize) -> usize {
        let value = std::env::var(name)
            .ok()
            .map(|value| {
                value
                    .parse::<usize>()
                    .unwrap_or_else(|_| panic!("{name} must be a positive integer"))
            })
            .unwrap_or(default);
        assert!(value > 0, "{name} must be a positive integer");
        value
    }

    fn rss_kib() -> Option<u64> {
        #[cfg(target_os = "linux")]
        {
            let status = std::fs::read_to_string("/proc/self/status").ok()?;
            return status.lines().find_map(|line| {
                line.strip_prefix("VmRSS:")?
                    .split_whitespace()
                    .next()?
                    .parse()
                    .ok()
            });
        }
        #[cfg(target_os = "macos")]
        {
            let output = Command::new("ps")
                .args(["-o", "rss=", "-p", &std::process::id().to_string()])
                .output()
                .ok()?;
            return String::from_utf8(output.stdout).ok()?.trim().parse().ok();
        }
        #[allow(unreachable_code)]
        None
    }

    let user = test_profile(
        "benchmark-seeker",
        "Benchmark Seeker",
        "male",
        "Thailand",
        vec!["hiking", "coffee"],
        "Looking for a female partner",
    );
    let prompt = "female in Thailand who likes hiking and coffee";
    let criteria = parse_prompt_criteria(prompt);
    let query_vector = demo_embedding(prompt);
    let plan = QueryPlanner::new().plan_match_query(prompt, Some("hiking coffee"));
    let profiles: Vec<Profile> = (0..PROFILE_COUNT)
        .map(|index| Profile {
            id: format!("synthetic-{index:05}"),
            display_name: format!("Synthetic Profile {index}"),
            status: "Active".into(),
            education: "University".into(),
            birth_date: format!("{}-05-15", 1980 + index % 20),
            gender: "female".into(),
            occupation: "Engineer".into(),
            hobbies: match index % 4 {
                0 => vec!["hiking".into(), "coffee".into(), "reading".into()],
                1 => vec!["hiking".into(), "coffee".into(), "music".into()],
                2 => vec!["hiking".into(), "coffee".into(), "art".into()],
                _ => vec!["hiking".into(), "coffee".into(), "travel".into()],
            },
            preferences: "Looking for a man; serious relationship".into(),
            country: "Thailand".into(),
            birth_chart: None,
            visual_archetypes: vec![],
            visual_summary: None,
        })
        .collect();
    let vectors: HashMap<String, Vec<f32>> = profiles
        .iter()
        .map(|profile| {
            (
                profile.id.clone(),
                demo_embedding(&profile.searchable_content()),
            )
        })
        .collect();

    assert_eq!(profiles.len(), PROFILE_COUNT);
    assert!(profiles
        .iter()
        .all(|profile| evaluate_candidate_hard_filters(profile, Some(&user), &criteria).is_ok()));

    let warmups = env_count("RANKING_BENCH_WARMUPS", DEFAULT_WARMUPS);
    let iterations = env_count("RANKING_BENCH_ITERATIONS", DEFAULT_ITERATIONS);
    let mut durations = Vec::with_capacity(iterations);
    let mut peak_rss = rss_kib();
    for iteration in 0..(warmups + iterations) {
        let iteration_profiles = profiles.clone();
        let started = Instant::now();
        let ranked = super::search::rank_qualified_profiles(
            iteration_profiles,
            Some(&user),
            &criteria,
            &query_vector,
            &vectors,
            &plan,
        );
        let elapsed = started.elapsed();
        assert_eq!(ranked.len(), MAX_RESULTS);
        if iteration >= warmups {
            durations.push(elapsed);
        }
        peak_rss = match (peak_rss, rss_kib()) {
            (Some(before), Some(after)) => Some(before.max(after)),
            _ => None,
        };
    }

    durations.sort_unstable();
    let percentile =
        |p: usize| -> Duration { durations[((durations.len() - 1) * p).div_ceil(100)] };
    let mean = durations.iter().map(Duration::as_nanos).sum::<u128>() / durations.len() as u128;

    println!(
        "Ranking benchmark: candidates={PROFILE_COUNT}, warmups={warmups}, iterations={iterations}"
    );
    println!(
        "latency: p50={:.2}ms p95={:.2}ms p99={:.2}ms mean={:.2}ms",
        percentile(50).as_secs_f64() * 1000.0,
        percentile(95).as_secs_f64() * 1000.0,
        percentile(99).as_secs_f64() * 1000.0,
        mean as f64 / 1_000_000.0
    );
    match (peak_rss, rss_kib()) {
        (Some(peak), Some(current)) => println!(
            "process RSS: current={current}KiB peak-sampled={peak}KiB (sampled between iterations)"
        ),
        _ => println!("process RSS: unavailable on this platform"),
    }
}

#[test]
fn optimized_ranking_matches_full_sort_reference() {
    let user = test_profile(
        "ranking-user",
        "Ranking User",
        "male",
        "Thailand",
        vec!["hiking", "coffee"],
        "Looking for a female partner",
    );
    let criteria =
        demo_prompt_criteria("female in Thailand who likes hiking and coffee, no smoking");
    let prompt = "female hiking coffee";
    let query_vector = demo_embedding(prompt);
    let plan = QueryPlanner::new().plan_match_query(prompt, Some("hiking coffee"));
    let mut profiles = Vec::new();
    for index in 0..48 {
        let mut profile = test_profile(
            &format!("rank-{index:02}"),
            &format!("Candidate {index}"),
            if index % 9 == 0 { "male" } else { "female" },
            if index % 11 == 0 { "Japan" } else { "Thailand" },
            match index % 4 {
                0 => vec!["hiking", "coffee", "reading"],
                1 => vec!["hiking", "coffee", "music"],
                2 => vec!["hiking", "coffee", "art"],
                _ => vec!["hiking", "coffee", "travel"],
            },
            if index % 13 == 0 {
                "Looking for a man; smoking"
            } else {
                "Looking for a man; serious relationship"
            },
        );
        profile.birth_date = [
            "1980-05-15",
            "1981-06-25",
            "1982-03-25",
            "1983-09-10",
            "1984-11-25",
            "1985-01-30",
            "not-a-date",
        ][index % 7]
            .into();
        if index % 7 == 0 {
            profile.visual_archetypes.push("hiking".into());
        } else if index % 7 == 1 {
            profile.visual_summary = Some("hiking archetype".into());
        }
        profiles.push(profile);
    }
    profiles.push(profiles[3].clone());

    let vectors: HashMap<String, Vec<f32>> = profiles
        .iter()
        .map(|profile| {
            (
                profile.id.clone(),
                demo_embedding(&profile.searchable_content()),
            )
        })
        .collect();
    let reference = {
        let engine = crate::infrastructure::hybrid_rag::HybridRagEngine::new();
        let mut evaluated = Vec::new();
        for profile in profiles.clone() {
            let Some(vector) = vectors.get(&profile.id) else {
                continue;
            };
            let Some(mut evaluation) =
                score_candidate(&profile, Some(&user), &criteria, &query_vector, vector)
            else {
                continue;
            };
            let chunks = profile_to_chunks(&profile);
            let mut aspect_scores = HashMap::new();
            for chunk in &chunks {
                if let Some(sub_query) = plan
                    .aspect_queries
                    .iter()
                    .find(|query| query.aspect == chunk.aspect)
                {
                    let scored = engine.score_chunk(
                        chunk,
                        sub_query,
                        Some(&query_vector),
                        &plan.expanded_tags,
                    );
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
            let forward = 0.50 * lifestyle + 0.30 * personality + 0.20 * persona;
            let reverse = *aspect_scores
                .get(&ChunkAspect::IdealPartnerCriteria)
                .unwrap_or(&0.0);
            let max_aspect = aspect_scores.values().cloned().fold(0.0f32, f32::max);
            let boost = if max_aspect > 0.6 {
                (max_aspect - 0.6) * 0.25
            } else {
                0.0
            };
            let two_way = plan.forward_weight * forward + plan.reverse_weight * reverse + boost;
            evaluation.vector_similarity =
                (evaluation.vector_similarity * 0.50 + two_way as f64 * 0.50).clamp(0.0, 1.0);
            evaluated.push((profile, evaluation));
        }
        evaluated.sort_by(|a, b| {
            b.1.vector_similarity
                .total_cmp(&a.1.vector_similarity)
                .then(a.0.id.cmp(&b.0.id))
        });
        evaluated.truncate(MAX_RESULTS);
        evaluated
    };
    let optimized = super::search::rank_qualified_profiles(
        profiles,
        Some(&user),
        &criteria,
        &query_vector,
        &vectors,
        &plan,
    );

    let results = |ranked: &[(Profile, CandidateEvaluation)]| {
        ranked
            .iter()
            .map(|(profile, evaluation)| {
                (
                    profile.id.clone(),
                    profile.display_name.clone(),
                    evaluation.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(results(&optimized), results(&reference));
}

#[test]
fn vectors_reject_invalid_provider_data() {
    assert!(validate_vector(&[f32::NAN], 1).is_err());
    assert!(validate_vector(&[0.0], 1).is_err());
    assert!(validate_vector(&[1.0], 2).is_err());
}

#[test]
fn semantic_demo_is_deterministic_and_ranked() {
    let a = demo_embedding("coffee hiking");
    assert_eq!(a, demo_embedding("coffee hiking"));
    assert!(
        cosine(&a, &demo_embedding("coffee hiking books"))
            > cosine(&a, &demo_embedding("jazz painting"))
    );
}

#[test]
fn gender_parser_has_word_boundaries() {
    assert_eq!(
        demo_filters("female in Thailand").gender.as_deref(),
        Some("female")
    );
    assert!(demo_filters("human and mindful").gender.is_none());
}

#[test]
fn invalid_birthdays_are_excluded() {
    assert_eq!(age("2099-01-01"), None);
    assert_eq!(age("not a date"), None);
}

#[test]
fn parse_prompt_criteria_extracts_all_fields() {
    let prompt = "female in Thailand between 20 and 30 who likes hiking and coffee, no smoking, serious relationship";
    let criteria = demo_prompt_criteria(prompt);
    assert_eq!(criteria.country.as_deref(), Some("Thailand"));
    assert_eq!(criteria.gender.as_deref(), Some("female"));
    assert_eq!(criteria.min_age, Some(20));
    assert_eq!(criteria.max_age, Some(30));
    assert!(criteria.tags.contains(&"hiking".to_string()));
    assert!(criteria.tags.contains(&"coffee".to_string()));
    assert!(criteria.exclusions.contains(&"smoking".to_string()));
    assert_eq!(criteria.intent.as_deref(), Some("serious_relationship"));
    assert!(criteria.mutual_constraints);
}

#[test]
fn hard_filter_excludes_candidate_with_excluded_tag() {
    let candidate_smoker = test_profile(
        "cand_1",
        "Alex",
        "female",
        "Thailand",
        vec!["hiking", "smoking"],
        "Looking for someone nice",
    );
    let candidate_clean = test_profile(
        "cand_2",
        "Beth",
        "female",
        "Thailand",
        vec!["hiking", "coffee"],
        "Looking for someone nice",
    );

    let criteria = demo_prompt_criteria("female in Thailand who likes hiking, no smoking");
    assert!(evaluate_candidate_hard_filters(&candidate_smoker, None, &criteria).is_err());
    assert!(evaluate_candidate_hard_filters(&candidate_clean, None, &criteria).is_ok());
}

#[test]
fn hard_filter_excludes_candidate_lacking_mandatory_tags() {
    let candidate_with_tags = test_profile(
        "cand_1",
        "Alex",
        "female",
        "Thailand",
        vec!["hiking", "coffee"],
        "Looking for partner",
    );
    let candidate_lacking_tag = test_profile(
        "cand_2",
        "Beth",
        "female",
        "Thailand",
        vec!["hiking", "art"],
        "Looking for partner",
    );

    let criteria = demo_prompt_criteria("female who loves hiking and coffee");
    assert!(evaluate_candidate_hard_filters(&candidate_with_tags, None, &criteria).is_ok());
    let res = evaluate_candidate_hard_filters(&candidate_lacking_tag, None, &criteria);
    assert!(
        res.is_err(),
        "Expected candidate lacking coffee to be rejected"
    );
}

#[test]
fn hard_filter_mutual_constraints_enforced() {
    let user_male = test_profile(
        "user_1",
        "Bob",
        "male",
        "Thailand",
        vec!["hiking", "coffee"],
        "Looking for a woman",
    );
    let user_female = test_profile(
        "user_2",
        "Alice",
        "female",
        "Thailand",
        vec!["hiking", "coffee"],
        "Looking for a woman",
    );

    // Candidate specifically prefers women only
    let cand_wants_women = test_profile(
        "cand_1",
        "Mali",
        "female",
        "Thailand",
        vec!["hiking", "coffee"],
        "Looking for a woman only",
    );

    let criteria = demo_prompt_criteria("female in Thailand who likes hiking");

    // Bob (male) should be rejected because candidate wants women only
    let bob_eval = evaluate_candidate_hard_filters(&cand_wants_women, Some(&user_male), &criteria);
    assert!(
        bob_eval.is_err(),
        "Male user must be rejected by candidate's gender constraint"
    );

    // Alice (female) satisfies candidate's constraint
    let alice_eval =
        evaluate_candidate_hard_filters(&cand_wants_women, Some(&user_female), &criteria);
    assert!(
        alice_eval.is_ok(),
        "Female user must satisfy candidate's gender constraint"
    );
}

#[test]
fn scoring_breakdown_and_vector_ranking_100_percent_gate() {
    let user = test_profile(
        "user",
        "User",
        "male",
        "Thailand",
        vec!["hiking"],
        "Looking for female",
    );
    let cand_perfect = test_profile(
        "c1",
        "Perfect",
        "female",
        "Thailand",
        vec!["hiking", "coffee"],
        "Looking for a man",
    );
    let cand_smoker = test_profile(
        "c2",
        "Smoker",
        "female",
        "Thailand",
        vec!["hiking", "coffee", "smoking"],
        "Looking for a man",
    );

    let prompt = "female in Thailand who likes hiking, no smoking";
    let criteria = demo_prompt_criteria(prompt);

    let q_vec = demo_embedding("hiking coffee");
    let c1_vec = demo_embedding("hiking coffee books");
    let c2_vec = demo_embedding("hiking coffee smoking");

    let eval_perfect = score_candidate(&cand_perfect, Some(&user), &criteria, &q_vec, &c1_vec);
    let eval_smoker = score_candidate(&cand_smoker, Some(&user), &criteria, &q_vec, &c2_vec);

    assert!(eval_perfect.is_some());
    assert!(
        eval_smoker.is_none(),
        "Smoker must fail 100% hard filter gate and not be scored"
    );

    let eval = eval_perfect.unwrap();
    assert!(eval.passed_hard_filters);
    assert!(eval.passed_mutual_constraints);
    assert!(eval.vector_similarity > 0.0);
    assert!(eval.breakdown.matched_tags.contains(&"hiking".to_string()));
    assert!(eval.reason.contains("Vector similarity:"));
    assert!(eval.reason.contains("100% satisfied"));
}

#[test]
fn thai_language_criteria_extraction() {
    let prompt = "ผู้หญิง ใน ประเทศไทย เดินป่า กาแฟ ไม่สูบบุหรี่ หาคู่";
    let criteria = demo_prompt_criteria(prompt);
    assert_eq!(criteria.country.as_deref(), Some("Thailand"));
    assert_eq!(criteria.gender.as_deref(), Some("female"));
    assert!(criteria.tags.contains(&"hiking".to_string()));
    assert!(criteria.tags.contains(&"coffee".to_string()));
    assert!(criteria.exclusions.contains(&"smoking".to_string()));
    assert_eq!(criteria.intent.as_deref(), Some("dating"));
}

#[test]
fn hyphenated_and_prefixed_exclusions() {
    let criteria = demo_prompt_criteria("man in Japan who likes gaming -smoking -party");
    assert_eq!(criteria.country.as_deref(), Some("Japan"));
    assert_eq!(criteria.gender.as_deref(), Some("male"));
    assert!(criteria.exclusions.contains(&"smoking".to_string()));
    assert!(criteria.exclusions.contains(&"party".to_string()));
    assert!(!criteria.tags.contains(&"smoking".to_string()));
    assert!(!criteria.tags.contains(&"party".to_string()));
}

#[test]
fn candidate_age_preference_mutual_constraint_failure() {
    let mut user_young = test_profile(
        "u_young",
        "YoungUser",
        "male",
        "Thailand",
        vec!["hiking"],
        "Looking for female partner",
    );
    user_young.birth_date = "2005-01-01".into(); // 21 years old

    let cand_mature = test_profile(
        "c_mature",
        "Mature",
        "female",
        "Thailand",
        vec!["hiking"],
        "Looking for a man over 25",
    );

    let criteria = demo_prompt_criteria("female in Thailand who likes hiking");
    let result = evaluate_candidate_hard_filters(&cand_mature, Some(&user_young), &criteria);
    assert!(
        result.is_err(),
        "Young user must be rejected when candidate specifies 'over 25'"
    );
}

#[test]
fn conflicting_intent_hard_rejection() {
    let cand_casual = test_profile(
        "c_cas",
        "CasualUser",
        "female",
        "Thailand",
        vec!["hiking"],
        "casual only, not looking for serious",
    );
    let cand_serious = test_profile(
        "c_ser",
        "SeriousUser",
        "female",
        "Thailand",
        vec!["hiking"],
        "Looking for a serious relationship",
    );

    let criteria =
        demo_prompt_criteria("female in Thailand who likes hiking, serious relationship");
    assert!(evaluate_candidate_hard_filters(&cand_casual, None, &criteria).is_err());
    assert!(evaluate_candidate_hard_filters(&cand_serious, None, &criteria).is_ok());
}

#[tokio::test]
async fn test_query_planner_deterministic_criteria_extraction() {
    // Thai query with complex natural language filters
    let prompt_thai = "หาแฟน ผญ 22-26 ไม่สูบบุหรี่ ชอบไปคาเฟ่ introverted รักสัตว์ กทม";
    let criteria = extract_deterministic_criteria(prompt_thai);
    assert_eq!(criteria.gender.as_deref(), Some("female"));
    assert_eq!(criteria.min_age, Some(22));
    assert_eq!(criteria.max_age, Some(26));
    assert!(criteria.exclusions.contains(&"smoking".to_string()));
    assert_eq!(criteria.country.as_deref(), Some("Thailand"));
    assert_eq!(criteria.intent.as_deref(), Some("serious_relationship"));
    assert!(has_clear_deterministic_criteria(&criteria));

    // Ambiguous natural language prompt with no explicit filters or tags
    let prompt_ambiguous = "someone whose mind drifts in melancholy and contemplates existence";
    let criteria_ambiguous = extract_deterministic_criteria(prompt_ambiguous);
    assert!(!has_clear_deterministic_criteria(&criteria_ambiguous));
}

#[tokio::test]
async fn test_deterministic_explain_matches_hybrid_rag() {
    let provider = Provider::from_env().unwrap_or(Provider {
        embedding_base: "http://localhost".into(),
        embedding_key: "k".into(),
        embedding_model: "text-embedding-3-small".into(),
        dimensions: 1536,
        agent_base: "http://localhost".into(),
        agent_key: "k".into(),
        agent_model: "gpt-4.1-mini".into(),
        demo: false, // Ensure non-demo mode still uses 0ms deterministic explain
        is_gemini: false,
        client: reqwest::Client::new(),
    });

    let cand = test_profile(
        "c_test",
        "Ploy",
        "female",
        "Thailand",
        vec!["cafe", "yoga", "books"],
        "Active and loves animals",
    );
    let matches = vec![MatchResult {
            profile: Candidate::from(&cand),
            score: 0.88,
            reason: "Vector similarity: 0.88. Criteria breakdown: [Hard filters: 100% satisfied; Mutual constraints: satisfied].".into(),
        }];

    let explained = explain_matches(
        &provider,
        "female in Thailand who loves cafe and yoga #cafe",
        matches,
    )
    .await
    .expect("explain_matches must succeed deterministically without LLM calls");

    assert_eq!(explained.len(), 1);
    let reason = &explained[0].reason;
    assert!(reason.contains("Vector similarity: 0.88"));
    assert!(reason.contains("Explanation: Grounded in"));
    assert!(reason.contains("Lifestyle & Hobbies") || reason.contains("Synthesized Persona Tags"));
}

#[tokio::test]
async fn test_multi_aspect_chunking_and_hybrid_scoring() {
    let cand = test_profile(
        "c_rag",
        "May",
        "female",
        "Thailand",
        vec!["hiking", "coffee", "art"],
        "Looking for a gentleman into outdoor activities",
    );
    let chunks = profile_to_chunks(&cand);
    assert_eq!(chunks.len(), 4);
    assert!(chunks
        .iter()
        .any(|c| c.aspect == ChunkAspect::LifestyleHobbies));
    assert!(chunks
        .iter()
        .any(|c| c.aspect == ChunkAspect::PersonalityValues));
    assert!(chunks
        .iter()
        .any(|c| c.aspect == ChunkAspect::IdealPartnerCriteria));
    assert!(chunks
        .iter()
        .any(|c| c.aspect == ChunkAspect::SynthesizedPersonaTags));

    let user = test_profile(
        "u_seeker",
        "Art",
        "male",
        "Thailand",
        vec!["hiking", "outdoor"],
        "Seeking active partner",
    );
    let criteria = demo_prompt_criteria("female in Thailand who likes hiking and coffee");

    let q_vec = demo_embedding("hiking coffee");
    let c_vec = demo_embedding("hiking coffee art");

    let eval = score_candidate(&cand, Some(&user), &criteria, &q_vec, &c_vec);
    assert!(eval.is_some());
    let val = eval.unwrap();
    assert!(val.passed_hard_filters);
    assert!(val.vector_similarity > 0.0);
}
