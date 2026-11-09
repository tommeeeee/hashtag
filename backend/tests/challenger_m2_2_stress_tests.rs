use hastag_api::application::query_planner::QueryPlanner;
use hastag_api::domain::persona::{
    Criterion, Durability, EvidenceTrait, FacetDirection, FilterSeverity, GumoTriple, IsmCategory,
    IsmCriterion, MateCriterion, NeoDomain, NeoFacet, NeoFacetScore, PartnerPreferences, Persona,
    Psychometrics, RelationshipReadiness, SchwartzValueScore, SchwartzValueType, SelfProfile,
    ValueStance,
};
use hastag_api::domain::rag_chunks::{extract_hard_filter_metadata, ChunkAspect};

fn create_minimal_persona() -> Persona {
    Persona {
        analysis: None,
        schema_version: 2,
        self_profile: SelfProfile {
            display_name: None,
            age: None,
            gender: None,
            country: None,
            education: None,
            occupation: None,
            mbti: None,
            traits: vec![],
            gumo_triples: vec![],
            psychometrics: None,
            schwartz_values: vec![],
            cultural_capital: None,
            lifestyle_aio: vec![],

            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![],
            dealmakers: vec![],
            dealbreakers: vec![],
            ism_criteria: vec![],
            hard_filters: None,

            ..Default::default()
        },
        lifestyle_aspect_preview: None,
        personality_aspect_preview: None,
        follow_up_questions: vec![],
    }
}

fn create_rich_seeker_persona() -> Persona {
    Persona {
        analysis: None,
        schema_version: 2,
        self_profile: SelfProfile {
            display_name: Some("Alice".to_string()),
            age: Some(30),
            gender: Some("female".to_string()),
            country: Some("Thailand".to_string()),
            education: Some("Master in Computer Science".to_string()),
            occupation: Some("AI Researcher".to_string()),
            mbti: Some("INTJ".to_string()),
            traits: vec![
                EvidenceTrait {
                    attribute: "hobby".to_string(),
                    value: "rock climbing".to_string(),
                    evidence: "love rock climbing".to_string(),

                    ..Default::default()
                },
                EvidenceTrait {
                    attribute: "music".to_string(),
                    value: "indie pop".to_string(),
                    evidence: "listen to indie pop".to_string(),

                    ..Default::default()
                },
            ],
            gumo_triples: vec![
                GumoTriple {
                    predicate_path: vec!["Specialty Coffee".into()],
                    leaf_detail: Some("Slow Bar Drip Coffee".to_string()),
                    durability: Durability::Persistent,
                    evidence: "drink slow bar drip coffee daily".to_string(),

                    ..Default::default()
                },
                GumoTriple {
                    predicate_path: vec!["Feeling Tired".into()],
                    leaf_detail: Some("Needs a nap today".to_string()),
                    durability: Durability::Transient,
                    evidence: "feeling tired today".to_string(),

                    ..Default::default()
                },
            ],
            psychometrics: Some(Psychometrics {
                neo_pi_r_facets: vec![
                    NeoFacetScore {
                        domain: NeoDomain::Openness,
                        facet: NeoFacet::Ideas,
                        direction: FacetDirection::High,

                        confidence: 0.85,
                        evidence: "love experimenting with new ideas".to_string(),
                    },
                    NeoFacetScore {
                        domain: NeoDomain::Neuroticism,
                        facet: NeoFacet::Anxiety,
                        direction: FacetDirection::Low,

                        confidence: 0.80,
                        evidence: "calm under pressure".to_string(),
                    },
                ],
                hexaco_honesty_humility: vec![],
                relationship_readiness: Some(RelationshipReadiness {
                    social_ratio: Some(0.85),
                    mating_context: Some("LONG_TERM_COMMITTED".to_string()),
                    evidence: Some("looking for long-term partner".to_string()),
                }),
            }),
            schwartz_values: vec![
                SchwartzValueScore {
                    value_name: SchwartzValueType::SelfDirectionThought,
                    stance: ValueStance::Attained,
                    confidence: 0.95,
                    evidence: "highly independent thinker".to_string(),
                },
                SchwartzValueScore {
                    value_name: SchwartzValueType::SecurityPersonal,
                    stance: ValueStance::Constrained,
                    confidence: 0.3,
                    evidence: "feeling restricted in routine safety".to_string(),
                },
            ],
            cultural_capital: None,
            lifestyle_aio: vec![],

            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![
                Criterion {
                    attribute: "gender".to_string(),
                    value: "male".to_string(),
                    kind: "hard".to_string(),
                    min: None,
                    max: None,
                    preferred_vibe: None,
                    evidence: "looking for a man".to_string(),

                    ..Default::default()
                },
                Criterion {
                    attribute: "age".to_string(),
                    value: "28-36".to_string(),
                    kind: "soft".to_string(),
                    min: Some(28.0),
                    max: Some(36.0),
                    preferred_vibe: None,
                    evidence: "aged 28 to 36".to_string(),

                    ..Default::default()
                },
                Criterion {
                    attribute: "hobby".to_string(),
                    value: "hiking".to_string(),
                    kind: "soft".to_string(),
                    min: None,
                    max: None,
                    preferred_vibe: None,
                    evidence: "loves hiking".to_string(),

                    ..Default::default()
                },
            ],
            dealmakers: vec![MateCriterion {
                attribute_name: "fitness".to_string(),
                desired_value: "regular workouts".to_string(),
                target_dimension: "LifestyleAio".to_string(),
                min_numeric: None,
                max_numeric: None,
                evidence: "must exercise regularly".to_string(),

                ..Default::default()
            }],
            dealbreakers: vec![MateCriterion {
                filter_type: FilterSeverity::SoftDealbreaker,
                attribute_name: "smoking".to_string(),
                desired_value: "heavy smoker".to_string(),
                target_dimension: "LifestyleAio".to_string(),
                asymmetric_penalty_multiplier: 3.0,
                evidence: "no smokers allowed".to_string(),

                ..Default::default()
            }],
            ism_criteria: vec![IsmCriterion {
                ism_category: IsmCategory::WarmthTrust,
                desired_value: "high emotional maturity and kindness".to_string(),
                importance_weight: 0.9,
                evidence: "kind and emotionally mature".to_string(),

                ..Default::default()
            }],
            hard_filters: None,

            ..Default::default()
        },
        lifestyle_aspect_preview: Some("Active outdoor enthusiast".to_string()),
        personality_aspect_preview: Some("Kind, thoughtful, curious".to_string()),
        follow_up_questions: vec![],
    }
}

// -----------------------------------------------------------------------------
// Adversarial Test 1: Minimal Persona (Empty Preferences & Identity)
// -----------------------------------------------------------------------------
#[test]
fn test_adversarial_minimal_persona() {
    let planner = QueryPlanner::new();
    let persona = create_minimal_persona();

    let plan = planner.plan_from_persona(&persona);

    // 1. Should not panic and must produce exactly 4 aspect subqueries
    assert_eq!(plan.aspect_queries.len(), 4);

    // 2. Subquery texts must have meaningful fallbacks (never empty strings)
    for q in &plan.aspect_queries {
        assert!(
            !q.query_text.trim().is_empty(),
            "Aspect {:?} produced empty query text on minimal persona",
            q.aspect
        );
        assert!(
            q.weight > 0.0,
            "Aspect {:?} has non-positive weight",
            q.aspect
        );
    }

    // 3. Weight sum must equal 1.0 within floating point tolerance
    let weight_sum: f32 = plan.aspect_queries.iter().map(|q| q.weight).sum();
    assert!(
        (weight_sum - 1.0).abs() < 1e-4,
        "Aspect weights sum to {}, expected 1.0",
        weight_sum
    );

    // 4. Reverse probe should provide fallback text
    let reverse_probe = plan
        .aspect_queries
        .iter()
        .find(|q| q.aspect == ChunkAspect::IdealPartnerCriteria)
        .unwrap();
    assert_eq!(
        reverse_probe.query_text,
        "Individual seeking mutually compatible partner"
    );

    // 5. Total criteria <= 1 so forward/reverse weights should be 0.55 / 0.45
    assert_eq!(plan.forward_weight, 0.55);
    assert_eq!(plan.reverse_weight, 0.45);
}

// -----------------------------------------------------------------------------
// Adversarial Test 2: Highly Restrictive Persona (Many Dealbreakers & Criteria)
// -----------------------------------------------------------------------------
#[test]
fn test_adversarial_highly_restrictive_persona() {
    let planner = QueryPlanner::new();
    let mut persona = create_minimal_persona();

    // Add 10 dealbreakers
    for i in 0..10 {
        persona
            .partner_preferences
            .dealbreakers
            .push(MateCriterion {
                filter_type: FilterSeverity::SoftDealbreaker,
                attribute_name: format!("dealbreaker_{i}"),
                desired_value: format!("undesirable_value_{i}"),
                target_dimension: if i % 2 == 0 {
                    "LifestyleAio".to_string()
                } else {
                    "SchwartzValues".to_string()
                },
                asymmetric_penalty_multiplier: 3.0,
                evidence: format!("cannot tolerate dealbreaker_{i}"),

                ..Default::default()
            });
    }

    // Add 5 dealmakers
    for i in 0..5 {
        persona.partner_preferences.dealmakers.push(MateCriterion {
            attribute_name: format!("dealmaker_{i}"),
            desired_value: format!("must_have_{i}"),
            target_dimension: if i % 2 == 0 {
                "LifestyleAio".to_string()
            } else {
                "Psychometrics".to_string()
            },
            min_numeric: None,
            max_numeric: None,
            evidence: format!("must have dealmaker_{i}"),

            ..Default::default()
        });
    }

    let plan = planner.plan_from_persona(&persona);

    // 1. Exactly 4 queries
    assert_eq!(plan.aspect_queries.len(), 4);

    // 2. Weights sum to 1.0
    let weight_sum: f32 = plan.aspect_queries.iter().map(|q| q.weight).sum();
    assert!(
        (weight_sum - 1.0).abs() < 1e-4,
        "Aspect weights sum to {}, expected 1.0",
        weight_sum
    );

    // 3. Since total_criteria = 15 >= 4, forward_weight should be 0.65, reverse_weight 0.35
    assert_eq!(plan.forward_weight, 0.65);
    assert_eq!(plan.reverse_weight, 0.35);

    // 4. Verify all dealbreakers are contained in either lifestyle or personality queries
    let lifestyle = plan
        .aspect_queries
        .iter()
        .find(|q| q.aspect == ChunkAspect::LifestyleHobbies)
        .unwrap();
    let personality = plan
        .aspect_queries
        .iter()
        .find(|q| q.aspect == ChunkAspect::PersonalityValues)
        .unwrap();

    for i in 0..10 {
        let db_text = format!("avoid dealbreaker_{i}: undesirable_value_{i}");
        if i % 2 == 0 {
            assert!(
                lifestyle.query_text.contains(&db_text),
                "Lifestyle query missing {db_text}"
            );
        } else {
            assert!(
                personality.query_text.contains(&db_text),
                "Personality query missing {db_text}"
            );
        }
    }
}

// -----------------------------------------------------------------------------
// Adversarial Test 3: Ambiguous and Unknown Hashtags
// -----------------------------------------------------------------------------
#[test]
fn explicit_hashtags_preserve_unknown_tags_without_inventing_synonyms() {
    let planner = QueryPlanner::new();

    // 1. Unknown foreign words and strange syntax
    let raw = "Looking for #xyznonexistent_tag and #CAFE with #cafe and #CAT!! and normal text";
    let tags = planner.expand_hashtags(raw);

    // Explicit tags are normalized; aliases must come from grounded ontology data.
    assert!(tags.contains(&"#cafe".to_string()));
    assert!(!tags.contains(&"#cafehopping".to_string()));

    // No hardcoded cat synonym expansion.
    assert!(tags.contains(&"#cat".to_string()));
    assert!(!tags.contains(&"#catlover".to_string()));

    // Custom hashtag with punctuation trimmed
    assert!(tags.contains(&"#xyznonexistent_tag".to_string()));

    // Verify deduplication: no duplicate lowercase tags
    let mut seen = std::collections::HashSet::new();
    for t in &tags {
        assert!(seen.insert(t.clone()), "Duplicate tag found: {t}");
    }
}

// -----------------------------------------------------------------------------
// Adversarial Test 4: Reverse Reciprocal Probe Seeker Trait Mirroring
// -----------------------------------------------------------------------------
#[test]
fn test_adversarial_reverse_reciprocal_probe_mirroring() {
    let planner = QueryPlanner::new();
    let persona = create_rich_seeker_persona();

    let plan = planner.plan_from_persona(&persona);

    let reverse_probe = plan
        .aspect_queries
        .iter()
        .find(|q| q.aspect == ChunkAspect::IdealPartnerCriteria)
        .unwrap();

    let text = &reverse_probe.query_text;

    // Must mirror Seeker's demographics
    assert!(text.contains("Age 30 female"), "Missing age/gender");
    assert!(text.contains("Location Thailand"), "Missing country");
    assert!(
        text.contains("Occupation: AI Researcher"),
        "Missing occupation"
    );
    assert!(
        text.contains("Education: Master in Computer Science"),
        "Missing education"
    );

    // Must mirror Seeker's traits
    assert!(text.contains("hobby: rock climbing"), "Missing trait hobby");
    assert!(text.contains("music: indie pop"), "Missing trait music");

    // Must include Persistent GUMO triple
    assert!(
        text.contains("Slow Bar Drip Coffee"),
        "Missing persistent GUMO leaf"
    );

    // MUST NOT include Transient GUMO triple!
    assert!(
        !text.contains("Feeling Tired") && !text.contains("Needs a nap today"),
        "Transient GUMO triple improperly leaked into reverse probe"
    );

    // Must include High psychometric facets
    assert!(text.contains("Ideas"), "Missing high psychometric facet");

    // MUST NOT include Low psychometric facets
    assert!(
        !text.contains("Anxiety"),
        "Low psychometric facet improperly leaked into reverse probe"
    );

    // Must include Attained Schwartz values
    assert!(
        text.contains("SelfDirectionThought"),
        "Missing attained Schwartz value"
    );

    // MUST NOT include Constrained Schwartz values
    assert!(
        !text.contains("SecurityPersonal"),
        "Constrained Schwartz value improperly leaked into reverse probe"
    );

    // Candidate chunk 3 weight should be 0.25
    assert_eq!(reverse_probe.weight, 0.25);
}

// -----------------------------------------------------------------------------
// Adversarial Test 5: Dynamic Weight Matrix Balance
// -----------------------------------------------------------------------------
#[test]
fn test_adversarial_dynamic_weight_matrix_balance() {
    let planner = QueryPlanner::new();

    // Test a matrix of lifestyle vs personality criteria ratios
    for n_life in [0, 1, 5, 10, 20] {
        for n_pers in [0, 1, 5, 10, 20] {
            let mut persona = create_minimal_persona();
            for i in 0..n_life {
                persona.partner_preferences.criteria.push(Criterion {
                    attribute: "hobby".to_string(),
                    value: format!("hobby_{i}"),
                    kind: "soft".to_string(),
                    min: None,
                    max: None,
                    preferred_vibe: None,
                    evidence: format!("evidence_{i}"),

                    ..Default::default()
                });
            }
            for i in 0..n_pers {
                persona.partner_preferences.criteria.push(Criterion {
                    attribute: "values".to_string(),
                    value: format!("value_{i}"),
                    kind: "soft".to_string(),
                    min: None,
                    max: None,
                    preferred_vibe: None,
                    evidence: format!("evidence_{i}"),

                    ..Default::default()
                });
            }

            let (wl, wp, wc, wt, fwd_w, rev_w) = planner.compute_dynamic_weights(&persona);

            // Invariants:
            assert!(
                (wl + wp + wc + wt - 1.0).abs() < 1e-4,
                "Dynamic weights do not sum to 1.0 for n_life={n_life}, n_pers={n_pers}: {wl}+{wp}+{wc}+{wt}"
            );
            assert!(wl > 0.0, "w_life must be positive");
            assert!(wp > 0.0, "w_pers must be positive");
            assert_eq!(wc, 0.25, "w_crit must be 0.25");
            assert!(wt > 0.0, "w_tags must be positive");
            assert!(
                (fwd_w + rev_w - 1.0).abs() < 1e-4,
                "Forward and reverse weights must sum to 1.0"
            );
            assert!(fwd_w > rev_w, "Forward weight must dominate reverse weight");

            // Ratio skew verification:
            if n_life > 0 && n_pers == 0 {
                assert!(
                    wl > wp,
                    "w_life should exceed w_pers when n_life > 0 and n_pers == 0"
                );
            } else if n_pers > 0 && n_life == 0 {
                assert!(
                    wp > wl,
                    "w_pers should exceed w_life when n_pers > 0 and n_life == 0"
                );
            }
        }
    }
}

// -----------------------------------------------------------------------------
// Adversarial Test 6: HardFilter Consistency between plan and extraction
// -----------------------------------------------------------------------------
#[test]
fn test_adversarial_hard_filter_consistency() {
    let planner = QueryPlanner::new();

    // 1. Rich persona
    let persona_rich = create_rich_seeker_persona();
    let plan_rich = planner.plan_from_persona(&persona_rich);
    let extracted_rich = extract_hard_filter_metadata(&persona_rich);
    assert_eq!(plan_rich.hard_filters, extracted_rich);

    // 2. Minimal persona
    let persona_min = create_minimal_persona();
    let plan_min = planner.plan_from_persona(&persona_min);
    let extracted_min = extract_hard_filter_metadata(&persona_min);
    assert_eq!(plan_min.hard_filters, extracted_min);
}

// -----------------------------------------------------------------------------
// Adversarial Test 7: Natural Language Age Range Extraction Edge Cases
// -----------------------------------------------------------------------------
#[test]
fn test_adversarial_nl_age_range_extraction() {
    let planner = QueryPlanner::new();

    // Case 1: Standard hyphenated "22-26"
    let p1 = planner.plan_match_query("ต้องการแฟนสาว 22-26 ไม่สูบบุหรี่", None);
    assert_eq!(p1.hard_filters.min_age, Some(22));
    assert_eq!(p1.hard_filters.max_age, Some(26));

    // Case 2: Space around hyphen "22 - 26"
    let p2 = planner.plan_match_query("ต้องการแฟนสาว 22 - 26 ไม่สูบบุหรี่", None);
    assert_eq!(
        (p2.hard_filters.min_age, p2.hard_filters.max_age),
        (Some(22), Some(26))
    );

    // Case 3: Thai "อายุ 24 ถึง 30"
    let p3 = planner.plan_match_query("ต้องการแฟนสาว อายุ 24 ถึง 30 ไม่สูบบุหรี่", None);
    assert_eq!(
        (p3.hard_filters.min_age, p3.hard_filters.max_age),
        (Some(24), Some(30))
    );

    // Case 4: English "under 30"
    let p4 = planner.plan_match_query("female under 30 in Bangkok", None);
    assert_eq!(p4.hard_filters.max_age, Some(30));

    // Case 5: Thai "ไม่เกิน 28"
    let p5 = planner.plan_match_query("ผญ ไม่เกิน 28 กทม", None);
    assert_eq!(p5.hard_filters.max_age, Some(28));
}
