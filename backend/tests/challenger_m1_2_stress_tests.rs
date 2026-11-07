use hastag_api::domain::persona::*;
use hastag_api::domain::rag_chunks::*;

// ============================================================================
// 1. EMPIRICAL CHALLENGE: CHUNK DECOMPOSITION 4-ASPECT INVARIANT
// ============================================================================

#[test]
fn test_chunk_decomposition_invariant_empty_and_default_persona() {
    let p_default = Persona::default();

    // 1. Zero-parameter conversion
    let chunks = p_default.to_profile_chunks();
    assert_eq!(
        chunks.len(),
        4,
        "Must yield exactly 4 profile chunks for default persona"
    );
    assert_eq!(chunks[0].aspect, ChunkAspect::LifestyleHobbies);
    assert_eq!(chunks[1].aspect, ChunkAspect::PersonalityValues);
    assert_eq!(chunks[2].aspect, ChunkAspect::IdealPartnerCriteria);
    assert_eq!(chunks[3].aspect, ChunkAspect::SynthesizedPersonaTags);

    assert_eq!(chunks[0].chunk_id, "persona_user_lifestyle");
    assert_eq!(chunks[1].chunk_id, "persona_user_personality");
    assert_eq!(chunks[2].chunk_id, "persona_user_criteria");
    assert_eq!(chunks[3].chunk_id, "persona_user_persona");

    for c in &chunks {
        assert_eq!(c.user_id, "persona_user");
        assert!(c.contextual_text.starts_with("[Aspect: "));
        assert!(c.contextual_text.contains("Gender: Any"));
        assert!(c.contextual_text.contains("Location: Thailand"));
    }

    // 2. Parameterized conversion with custom user_id
    let chunks_custom = p_default.to_profile_chunks_with_id("usr_test_999");
    assert_eq!(chunks_custom.len(), 4);
    assert_eq!(chunks_custom[0].chunk_id, "usr_test_999_lifestyle");
    assert_eq!(chunks_custom[1].chunk_id, "usr_test_999_personality");
    assert_eq!(chunks_custom[2].chunk_id, "usr_test_999_criteria");
    assert_eq!(chunks_custom[3].chunk_id, "usr_test_999_persona");
    for c in &chunks_custom {
        assert_eq!(c.user_id, "usr_test_999");
    }

    // 3. Free functions decompose_persona & decompose_persona_with_id
    let chunks_free = decompose_persona(&p_default);
    assert_eq!(chunks_free.len(), 4);
    let chunks_free_id = decompose_persona_with_id(&p_default, "free_usr");
    assert_eq!(chunks_free_id.len(), 4);
    assert_eq!(chunks_free_id[0].chunk_id, "free_usr_lifestyle");
}

#[test]
fn test_chunk_decomposition_invariant_under_extreme_payloads() {
    // Stress-test with 500 GUMO triples, 200 traits, 100 criteria, and massive text
    let massive_evidence = "a".repeat(5000);
    let mut gumo_triples = Vec::with_capacity(500);
    for i in 0..500 {
        gumo_triples.push(GumoTriple {
            auxiliary: GumoAuxiliary::HasInterest,
            predicate_path: vec!["Lifestyle".into(), format!("Topic_{i}")],
            leaf_detail: Some(format!("Detail_{i}")),
            durability: if i % 2 == 0 {
                Durability::Persistent
            } else {
                Durability::Situational
            },
            confidence: 0.9,
            evidence: massive_evidence.clone(),
            ..Default::default()
        });
    }

    let mut traits = Vec::with_capacity(200);
    for i in 0..200 {
        traits.push(EvidenceTrait {
            attribute: "hobby".into(),
            value: format!("hobby_{i}"),
            evidence: massive_evidence.clone(),
            confidence: 0.9,
            ..Default::default()
        });
    }

    let mut criteria = Vec::with_capacity(100);
    for i in 0..100 {
        criteria.push(Criterion {
            attribute: format!("attr_{i}"),
            value: format!("val_{i}"),
            kind: "soft".into(),
            weight: 1.0,
            evidence: massive_evidence.clone(),
            ..Default::default()
        });
    }

    let extreme_persona = Persona {
        schema_version: 2,
        self_profile: SelfProfile {
            display_name: Some("ExtremeUser".into()),
            age: Some(30),
            gender: Some("female".into()),
            country: Some("Thailand".into()),
            gumo_triples,
            traits,
            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria,
            ..Default::default()
        },
        ..Default::default()
    };

    let chunks = extreme_persona.to_profile_chunks();
    assert_eq!(
        chunks.len(),
        4,
        "Must yield exactly 4 profile chunks even under massive payloads"
    );
    assert_eq!(chunks[0].aspect, ChunkAspect::LifestyleHobbies);
    assert_eq!(chunks[1].aspect, ChunkAspect::PersonalityValues);
    assert_eq!(chunks[2].aspect, ChunkAspect::IdealPartnerCriteria);
    assert_eq!(chunks[3].aspect, ChunkAspect::SynthesizedPersonaTags);

    assert!(chunks[0].raw_text.len() > 10_000);
    assert!(chunks[2].raw_text.len() > 1_000);
    assert!(chunks[3].raw_text.len() > 10_000);
}

// ============================================================================
// 2. EMPIRICAL CHALLENGE: CONTEXTUAL PREFIX TOKEN RATIO & DILUTION
// ============================================================================

fn count_approx_tokens(s: &str) -> usize {
    // Standard heuristic: whitespace split + punctuation separation
    s.split(|c: char| c.is_whitespace() || c == '|' || c == '[' || c == ']' || c == ',' || c == ':')
        .filter(|t| !t.is_empty())
        .count()
}

#[test]
fn test_contextual_prefix_ratio_on_realistic_6_layer_persona() {
    let persona = Persona {
        schema_version: 2,
        self_profile: SelfProfile {
            display_name: Some("Kanya".into()),
            age: Some(27),
            gender: Some("female".into()),
            country: Some("Bangkok".into()),
            gumo_triples: vec![
                GumoTriple {
                    auxiliary: GumoAuxiliary::HasInterest,
                    predicate_path: vec![
                        "Lifestyle".into(),
                        "SpecialtyCoffee".into(),
                        "Drip".into(),
                    ],
                    leaf_detail: Some("Ethiopian Yirgacheffe".into()),
                    durability: Durability::Persistent,
                    evidence: "loves drip coffee".into(),
                    ..Default::default()
                },
                GumoTriple {
                    auxiliary: GumoAuxiliary::HasHabit,
                    predicate_path: vec!["Fitness".into(), "Yoga".into()],
                    leaf_detail: Some("Vinyasa 3 times a week".into()),
                    durability: Durability::Persistent,
                    evidence: "practices yoga regularly".into(),
                    ..Default::default()
                },
            ],
            lifestyle_aio: vec![AioItem {
                category: AioCategory::Activity,
                dimension: Some(AioDimension::Hobbies),
                raw_mention: "Weekend ceramic pottery and film photography".into(),
                ontology_path: vec!["art".into(), "ceramics".into(), "photography".into()],
                ..Default::default()
            }],
            psychometrics: Some(PsychometricsProfile {
                neo_pi_r_facets: vec![
                    NeoFacetScore {
                        domain: NeoDomain::Openness,
                        facet: NeoFacet::Aesthetics,
                        direction: FacetDirection::High,
                        confidence: 0.9,
                        evidence: "deep appreciation for contemporary art".into(),
                    },
                    NeoFacetScore {
                        domain: NeoDomain::Agreeableness,
                        facet: NeoFacet::Trust,
                        direction: FacetDirection::High,
                        confidence: 0.9,
                        evidence: "values honest communication".into(),
                    },
                ],
                hexaco_honesty_humility: vec![HexacoFacetScore {
                    facet: HexacoFacet::Sincerity,
                    direction: FacetDirection::High,
                    confidence: 0.9,
                    evidence: "direct and sincere".into(),
                }],
                relationship_readiness: Some(RelationshipReadiness {
                    social_ratio: Some(0.85),
                    mating_context: Some("LONG_TERM_COMMITTED".into()),
                    evidence: Some("looking for long term partner".into()),
                }),
            }),
            schwartz_values: vec![
                SchwartzValueScore {
                    value_name: SchwartzValueType::SelfDirectionAction,
                    stance: ValueStance::Attained,
                    confidence: 0.9,
                    evidence: "independent thinker".into(),
                },
                SchwartzValueScore {
                    value_name: SchwartzValueType::BenevolenceCaring,
                    stance: ValueStance::Attained,
                    confidence: 0.9,
                    evidence: "cares deeply for loved ones".into(),
                },
            ],
            cultural_capital: Some(CulturalCapitalProfile {
                taste_vibe: TasteVibeVector::from_array([0.85, 0.40, 0.35, 0.90]),
                habitus: HabitusDisposition::CulturalOmnivore,
                embodied_capital: vec![
                    "Specialty coffee brewing".into(),
                    "Contemporary literature".into(),
                ],
                institutionalized_capital: Some("Master of Arts".into()),
                economic_signal: Some(0.75),
            }),
            traits: vec![
                EvidenceTrait {
                    attribute: "hobby".into(),
                    value: "indie music".into(),
                    evidence: "enjoys listening to indie folk".into(),
                    confidence: 0.9,
                    ..Default::default()
                },
                EvidenceTrait {
                    attribute: "values".into(),
                    value: "authenticity and growth".into(),
                    evidence: "values authentic connections".into(),
                    confidence: 0.9,
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![
                Criterion {
                    attribute: "gender".into(),
                    value: "male".into(),
                    kind: "hard".into(),
                    weight: 1.0,
                    evidence: "seeking a man".into(),
                    ..Default::default()
                },
                Criterion {
                    attribute: "age".into(),
                    value: "26-34".into(),
                    kind: "hard".into(),
                    min: Some(26.0),
                    max: Some(34.0),
                    weight: 1.0,
                    evidence: "aged 26 to 34".into(),
                    ..Default::default()
                },
            ],
            ism_criteria: vec![IsmCriterion {
                ism_category: IsmCategory::WarmthTrust,
                attribute_name: "emotional_stability".into(),
                desired_value: "emotionally mature and supportive".into(),
                importance_weight: 0.9,
                evidence: "wants emotional maturity".into(),
            }],
            dealmakers: vec![MateCriterion {
                target_dimension: "LifestyleAio".into(),
                attribute_name: "coffee".into(),
                desired_value: "appreciates good coffee and slow mornings".into(),
                filter_type: FilterSeverity::SoftDealmaker,
                importance_weight: 0.8,
                evidence: "coffee lover".into(),
                ..Default::default()
            }],
            dealbreakers: vec![MateCriterion {
                target_dimension: "GumoTriple".into(),
                attribute_name: "smoking".into(),
                desired_value: "non-smoker".into(),
                filter_type: FilterSeverity::HardDisqualifier,
                importance_weight: 1.0,
                evidence: "must not smoke".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };

    let chunks = persona.to_profile_chunks();
    assert_eq!(chunks.len(), 4);

    let mut ratios = Vec::new();
    for chunk in &chunks {
        let prefix_end_marker = "] Content: ";
        let split_pos = chunk
            .contextual_text
            .find(prefix_end_marker)
            .expect("Contextual prefix must have '] Content: ' marker");
        let prefix_part = &chunk.contextual_text[..split_pos + 1];
        let body_part = &chunk.contextual_text[split_pos + prefix_end_marker.len()..];

        let prefix_tokens = count_approx_tokens(prefix_part);
        let body_tokens = count_approx_tokens(body_part);
        let total_tokens = prefix_tokens + body_tokens;

        let prefix_ratio = prefix_tokens as f64 / total_tokens as f64;
        let body_ratio = body_tokens as f64 / total_tokens as f64;

        println!(
            "Aspect {:?}: Prefix Tokens = {}, Body Tokens = {}, Prefix Ratio = {:.2}%, Body Ratio = {:.2}%",
            chunk.aspect, prefix_tokens, body_tokens, prefix_ratio * 100.0, body_ratio * 100.0
        );
        ratios.push((
            chunk.aspect,
            prefix_ratio,
            body_ratio,
            prefix_tokens,
            body_tokens,
        ));
    }

    // Now assess against threshold
    for (aspect, p_ratio, b_ratio, p_tok, b_tok) in &ratios {
        println!(
            "EVALUATION: Aspect {:?} -> Prefix {:.1}% ({} tok), Body {:.1}% ({} tok) -> Status: {}",
            aspect,
            p_ratio * 100.0,
            p_tok,
            b_ratio * 100.0,
            b_tok,
            if *p_ratio < 0.15 {
                "PASS (<15%)"
            } else {
                "EXCEEDS 15% (POTENTIAL DILUTION)"
            }
        );
    }
}

#[test]
fn test_contextual_prefix_behavior_on_minimal_stub_profile() {
    // When a persona has zero extracted traits, default fallbacks kick in:
    // "Active and balanced lifestyle", "Warm and genuine personality", etc.
    let p_min = Persona::default();
    let chunks = p_min.to_profile_chunks();

    for chunk in &chunks {
        let prefix_end_marker = "] Content: ";
        let split_pos = chunk.contextual_text.find(prefix_end_marker).unwrap();
        let prefix_part = &chunk.contextual_text[..split_pos + 1];
        let body_part = &chunk.contextual_text[split_pos + prefix_end_marker.len()..];

        let prefix_tokens = count_approx_tokens(prefix_part);
        let body_tokens = count_approx_tokens(body_part);
        let total_tokens = prefix_tokens + body_tokens;
        let prefix_ratio = prefix_tokens as f64 / total_tokens as f64;

        // Document edge-case behavior: on completely empty personas with minimal stub text,
        // prefix ratio naturally rises because body is only ~4-8 words.
        println!(
            "Minimal Stub Aspect {:?}: Prefix = {} tokens, Body = {} tokens, Ratio = {:.2}%",
            chunk.aspect,
            prefix_tokens,
            body_tokens,
            prefix_ratio * 100.0
        );
    }
}

// ============================================================================
// 3. EMPIRICAL CHALLENGE: TRANSIENT DURABILITY FILTERING ACROSS DOMAIN LAYERS
// ============================================================================

#[test]
fn test_transient_triples_strictly_omitted_from_all_four_chunks() {
    let transient_keyword = "TEMPORARY_STRESS_STATE_XYZ";
    let situational_keyword = "WEEKEND_CAMPING_TRIP_ABC";
    let persistent_keyword = "CHRONIC_COFFEE_LOVER_123";

    let persona = Persona {
        schema_version: 2,
        self_profile: SelfProfile {
            display_name: Some("DurabilityCheck".into()),
            gumo_triples: vec![
                GumoTriple {
                    auxiliary: GumoAuxiliary::HasState,
                    predicate_path: vec!["Mental".into(), "State".into()],
                    leaf_detail: Some(transient_keyword.into()),
                    durability: Durability::Transient, // MUST BE FILTERED
                    confidence: 1.0,
                    evidence: "stressing out today".into(),
                    ..Default::default()
                },
                GumoTriple {
                    auxiliary: GumoAuxiliary::HasHabit,
                    predicate_path: vec!["Recreation".into()],
                    leaf_detail: Some(situational_keyword.into()),
                    durability: Durability::Situational, // MUST BE KEPT
                    confidence: 0.9,
                    evidence: "camping on long weekends".into(),
                    ..Default::default()
                },
                GumoTriple {
                    auxiliary: GumoAuxiliary::HasInterest,
                    predicate_path: vec!["Beverage".into()],
                    leaf_detail: Some(persistent_keyword.into()),
                    durability: Durability::Persistent, // MUST BE KEPT
                    confidence: 0.95,
                    evidence: "coffee lover always".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        ..Default::default()
    };

    let user_input = persona.to_user_profile_input();
    assert!(!user_input.lifestyle_hobbies.contains(transient_keyword));
    assert!(user_input.lifestyle_hobbies.contains(situational_keyword));
    assert!(user_input.lifestyle_hobbies.contains(persistent_keyword));

    let chunks = persona.to_profile_chunks();
    assert_eq!(chunks.len(), 4);

    for (i, c) in chunks.iter().enumerate() {
        assert!(
            !c.raw_text.contains(transient_keyword),
            "Chunk {} (aspect {:?}) raw_text MUST NOT contain Transient triple!",
            i,
            c.aspect
        );
        assert!(
            !c.contextual_text.contains(transient_keyword),
            "Chunk {} (aspect {:?}) contextual_text MUST NOT contain Transient triple!",
            i,
            c.aspect
        );
    }
}

#[test]
fn test_transient_triples_leakage_into_hard_filter_metadata_audit() {
    // AUDIT FINDING TEST:
    // If a user has a transient smoking or drinking GUMO triple (e.g. smoking a celebratory cigar tonight),
    // does extract_hard_filter_metadata check triple.durability?
    let persona_with_transient_smoke = Persona {
        schema_version: 2,
        self_profile: SelfProfile {
            display_name: Some("OccasionalCigar".into()),
            gumo_triples: vec![GumoTriple {
                auxiliary: GumoAuxiliary::HasHabit,
                predicate_path: vec!["Social".into(), "Smoking".into()],
                leaf_detail: Some("Cigar tonight".into()),
                durability: Durability::Transient, // Acute / momentary state
                confidence: 0.8,
                evidence: "smoking a cigar tonight at wedding".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };

    let metadata = extract_hard_filter_metadata(&persona_with_transient_smoke);
    println!(
        "AUDIT: extract_hard_filter_metadata result for transient smoking triple: {:?}",
        metadata.smoking
    );
    // Notice: extract_hard_filter_metadata assigns HabitStatus::Regularly even though durability is Transient!
    // We document this observation for our adversarial challenge report.
}

// ============================================================================
// 4. EMPIRICAL CHALLENGE: HARD FILTER METADATA EXTRACTION CORNER CASES
// ============================================================================

#[test]
fn test_hard_filter_metadata_bilingual_gender_and_precedence() {
    // 1. Explicit hard_filters target_gender takes highest precedence
    let p_explicit = Persona {
        schema_version: 2,
        partner_preferences: PartnerPreferences {
            hard_filters: Some(HardFilterMetadata {
                target_gender: Some(Gender::NonBinary),
                ..Default::default()
            }),
            criteria: vec![Criterion {
                attribute: "gender".into(),
                value: "male".into(),
                kind: "hard".into(),
                weight: 1.0,
                evidence: "male".into(),
                ..Default::default()
            }],
            dealmakers: vec![MateCriterion {
                target_dimension: "Demographics".into(),
                attribute_name: "gender".into(),
                desired_value: "female".into(),
                filter_type: FilterSeverity::SoftDealmaker,
                importance_weight: 1.0,
                evidence: "female".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let meta = extract_hard_filter_metadata(&p_explicit);
    assert_eq!(
        meta.target_gender,
        Some(Gender::NonBinary),
        "Explicit hard_filters MUST take top precedence"
    );

    // 2. Criteria gender takes precedence over Dealmaker gender
    let p_crit = Persona {
        schema_version: 2,
        partner_preferences: PartnerPreferences {
            criteria: vec![Criterion {
                attribute: "gender".into(),
                value: "ผู้หญิง".into(),
                kind: "hard".into(),
                weight: 1.0,
                evidence: "ผู้หญิง".into(),
                ..Default::default()
            }],
            dealmakers: vec![MateCriterion {
                target_dimension: "Demographics".into(),
                attribute_name: "gender".into(),
                desired_value: "ชาย".into(),
                filter_type: FilterSeverity::SoftDealmaker,
                importance_weight: 1.0,
                evidence: "ชาย".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let meta_crit = extract_hard_filter_metadata(&p_crit);
    assert_eq!(
        meta_crit.target_gender,
        Some(Gender::Female),
        "Criteria gender MUST take precedence over dealmakers"
    );

    // 3. Fallback to Dealmaker gender when criteria has no gender
    let p_dm = Persona {
        schema_version: 2,
        partner_preferences: PartnerPreferences {
            dealmakers: vec![MateCriterion {
                target_dimension: "Demographics".into(),
                attribute_name: "gender".into(),
                desired_value: "ผช".into(),
                filter_type: FilterSeverity::SoftDealmaker,
                importance_weight: 1.0,
                evidence: "ผช".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let meta_dm = extract_hard_filter_metadata(&p_dm);
    assert_eq!(meta_dm.target_gender, Some(Gender::Male));
}

#[test]
fn test_hard_filter_metadata_age_ranges_and_dealmaker_fallback() {
    // 1. Criteria age min and max
    let p_age_crit = Persona {
        schema_version: 2,
        partner_preferences: PartnerPreferences {
            criteria: vec![Criterion {
                attribute: "age".into(),
                value: "25-32".into(),
                min: Some(25.0),
                max: Some(32.0),
                weight: 1.0,
                evidence: "25-32".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let meta = extract_hard_filter_metadata(&p_age_crit);
    assert_eq!(meta.min_age, Some(25));
    assert_eq!(meta.max_age, Some(32));

    // 2. Dealmaker age fallback when criteria has no age
    let p_age_dm = Persona {
        schema_version: 2,
        partner_preferences: PartnerPreferences {
            dealmakers: vec![MateCriterion {
                target_dimension: "Demographics".into(),
                attribute_name: "age".into(),
                desired_value: "28-40".into(),
                min_numeric: Some(28.0),
                max_numeric: Some(40.0),
                filter_type: FilterSeverity::SoftDealmaker,
                importance_weight: 1.0,
                evidence: "28-40".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let meta_dm = extract_hard_filter_metadata(&p_age_dm);
    assert_eq!(meta_dm.min_age, Some(28));
    assert_eq!(meta_dm.max_age, Some(40));
}

#[test]
fn test_hard_filter_intent_mapping_across_mating_contexts() {
    let contexts = [
        ("LONG_TERM_COMMITTED", Intent::SeriousRelationship),
        ("SHORT_TERM_CASUAL", Intent::Casual),
        ("OPEN_EXPLORING", Intent::Dating),
        ("UNKNOWN_CONTEXT", Intent::SeriousRelationship),
    ];

    for (ctx, expected_intent) in contexts {
        let p = Persona {
            schema_version: 2,
            self_profile: SelfProfile {
                psychometrics: Some(PsychometricsProfile {
                    relationship_readiness: Some(RelationshipReadiness {
                        social_ratio: Some(0.8),
                        mating_context: Some(ctx.into()),
                        evidence: Some(ctx.into()),
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let meta = extract_hard_filter_metadata(&p);
        assert_eq!(
            meta.intent,
            Some(expected_intent),
            "Mating context '{}' must map to {:?}",
            ctx,
            expected_intent
        );
    }

    // Trait relationship_goal fallback
    let goals = [
        ("serious", Intent::SeriousRelationship),
        ("marriage", Intent::SeriousRelationship),
        ("long term", Intent::SeriousRelationship),
        ("dating", Intent::Dating),
        ("casual", Intent::Casual),
        ("hangout", Intent::Casual),
        ("friendship", Intent::Friendship),
        ("networking", Intent::Networking),
    ];

    for (goal, expected_intent) in goals {
        let p = Persona {
            schema_version: 2,
            self_profile: SelfProfile {
                traits: vec![EvidenceTrait {
                    attribute: "relationship_goal".into(),
                    value: goal.into(),
                    evidence: goal.into(),
                    confidence: 1.0,
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        };
        let meta = extract_hard_filter_metadata(&p);
        assert_eq!(
            meta.intent,
            Some(expected_intent),
            "Goal '{}' must map to {:?}",
            goal,
            expected_intent
        );
    }
}
