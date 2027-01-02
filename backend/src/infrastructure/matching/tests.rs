use super::*;
use crate::domain::entities::{Candidate, Profile};
use crate::domain::rag_chunks::ChunkAspect;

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
fn birth_date_alone_never_adds_astrology_bonus() {
    let user = test_profile("user", "User", "male", "Thailand", vec![], "");
    let mut candidate = test_profile("candidate", "Candidate", "female", "Thailand", vec![], "");
    candidate.birth_date = "1996-04-04".into();

    let (pair_bonus, pair_summary) = evaluate_astrology_and_birth_chart(&candidate, Some(&user));
    let (candidate_bonus, candidate_summary) = evaluate_astrology_and_birth_chart(&candidate, None);

    assert_eq!(pair_bonus, 0.0);
    assert_eq!(candidate_bonus, 0.0);
    assert_eq!(
        pair_summary,
        "No confirmed, mutually consented chart evidence"
    );
    assert_eq!(candidate_summary, pair_summary);
}

#[test]
fn legacy_match_score_is_independent_of_birth_date_zodiac() {
    let user = test_profile("user", "User", "male", "Thailand", vec![], "");
    let same_sign = test_profile("same", "Candidate", "female", "Thailand", vec![], "");
    let mut different_sign = same_sign.clone();
    different_sign.birth_date = "1996-04-04".into();
    let criteria = PromptCriteria::default();
    let query = [1.0, 0.0];
    let candidate = [0.0, 1.0];

    let same_sign_score = score_candidate(&same_sign, Some(&user), &criteria, &query, &candidate)
        .unwrap()
        .vector_similarity;
    let different_sign_score =
        score_candidate(&different_sign, Some(&user), &criteria, &query, &candidate)
            .unwrap()
            .vector_similarity;

    assert_eq!(same_sign_score, different_sign_score);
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
