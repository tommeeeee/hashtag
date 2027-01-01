use super::validation::scalar_supported;
use super::*;
use crate::domain::rag_chunks::Gender;
fn criterion(attribute: &str, value: &str, kind: &str) -> Criterion {
    Criterion {
        attribute: attribute.into(),
        value: value.into(),
        kind: kind.into(),
        weight: 1.0,
        evidence: value.into(),
        min: None,
        max: None,
        ..Default::default()
    }
}
fn person(pet: &str, wants: &str) -> Persona {
    Persona {
        self_profile: SelfProfile {
            age: Some(30),
            traits: vec![EvidenceTrait {
                attribute: "pet_affinity".into(),
                value: pet.into(),
                evidence: pet.into(),
                confidence: 1.0,
                ontology_path: vec![],
                ..Default::default()
            }],
            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![criterion("pet_affinity", wants, "soft")],
            ..Default::default()
        },
        ..Default::default()
    }
}
#[test]
fn reciprocal_is_symmetric_and_harmonic() {
    let a = person("cat", "dog");
    let b = person("dog", "pets");
    let x = score_pair(&a, &b).unwrap();
    let y = score_pair(&b, &a).unwrap();
    assert_eq!(x.match_percent, y.match_percent);
    assert_eq!(x.forward_percent, y.reverse_percent);
    assert_eq!(harmonic_mean(1.0, 0.25), 0.4);
    assert!(harmonic_mean(1.0, 0.25) < 0.625);
}
#[test]
fn hard_failure_and_unknown_apply_in_both_directions() {
    let mut a = person("cat", "cat");
    let mut b = person("dog", "cat");
    a.partner_preferences.criteria[0].kind = "hard".into();
    assert!(score_pair(&a, &b).is_none());
    b.self_profile.traits.clear();
    assert!(score_pair(&a, &b).is_none());
    a.partner_preferences.criteria[0].kind = "soft".into();
    b.partner_preferences.criteria = vec![criterion("gender", "female", "hard")];
    assert!(score_pair(&a, &b).is_none());
}
#[test]
fn related_interests_are_explained_and_thresholded() {
    let a = person("cat", "cat");
    let b = person("dog", "dog");
    let s = score_pair(&a, &b).unwrap();
    assert_eq!(s.match_percent, 75.0);
    assert_eq!(s.tier, "primary");
    assert_eq!(s.components[0].status, "related");
    assert!(wu_palmer(&ontology_path("wine"), &ontology_path("beer")) > 0.0);
    assert_eq!(
        wu_palmer(&ontology_path("wine"), &ontology_path("running")),
        0.0
    );
}
#[test]
fn taste_vibe_refines_related_interest_scores() {
    let mut a = person("cat", "dog");
    let mut b = person("dog", "pets");
    let vibe = TasteVibeVector::from_array([0.9, 0.2, 0.8, 0.7]);
    a.partner_preferences.criteria[0].preferred_vibe = Some(vibe.clone());
    b.self_profile.traits[0].taste_vibe = Some(vibe);
    let boosted = score_pair(&a, &b).unwrap();
    // Taxonomy alone gives 75% for cat/dog; a matching 4-D vibe raises that direction.
    assert!(boosted.forward_percent > 75.0);
    assert!(boosted.match_percent > 75.0);
}
#[test]
fn observable_dealbreakers_are_asymmetric_and_hard_filters_exclude() {
    fn smoking_breaker(severity: FilterSeverity) -> MateCriterion {
        MateCriterion {
            attribute_name: "smoking".into(),
            desired_value: "avoid".into(),
            filter_type: severity,
            importance_weight: 1.0,
            asymmetric_penalty_multiplier: 3.0,
            ..Default::default()
        }
    }
    fn smoker() -> Persona {
        let mut p = person("cat", "cat");
        p.self_profile.traits.push(EvidenceTrait {
            attribute: "smoking".into(),
            value: "smoker".into(),
            evidence: "smoker".into(),
            confidence: 1.0,
            ..Default::default()
        });
        p
    }
    let mut viewer = person("cat", "cat");
    viewer.partner_preferences.dealbreakers =
        vec![smoking_breaker(FilterSeverity::SoftDealbreaker)];

    let penalized = score_pair(&viewer, &smoker()).unwrap();
    // 100% forward alignment divided by the 3x asymmetric penalty.
    assert!(penalized.forward_percent < 50.0);
    assert!(penalized
        .components
        .iter()
        .any(|c| c.status == "dealbreaker_violation"));

    viewer.partner_preferences.dealbreakers[0].filter_type = FilterSeverity::HardDisqualifier;
    assert!(score_pair(&viewer, &smoker()).is_none());
    // Unknown hard dealbreaker facts are not assumed to match.
    assert!(score_pair(&viewer, &person("cat", "cat")).is_none());
}
#[test]
fn missing_soft_evidence_lowers_score_and_coverage() {
    let a = person("cat", "cat");
    let mut b = person("cat", "cat");
    b.partner_preferences
        .criteria
        .push(criterion("occupation", "Engineer", "soft"));
    let s = score_pair(&a, &b).unwrap();
    assert_eq!(s.match_percent, 66.67);
    assert_eq!(s.tier, "also_like");
    assert!(s.coverage < 1.0);
    assert!(s.components.iter().any(|c| c.status == "missing"));
    b.partner_preferences.criteria.clear();
    let s = score_pair(&a, &b).unwrap();
    assert_eq!(s.match_percent, 0.0);
    assert_eq!(s.reverse_percent, 0.0);
}
#[test]
fn validation_enforces_source_ownership_and_replaces_graph_paths() {
    let mut a = person("cat", "dog");
    a.self_profile.age = None;
    a.self_profile.traits[0].ontology_path = vec!["Malicious".into()];
    validate_persona(&mut a, "I love my cat", "I would like someone with a dog").unwrap();
    assert_eq!(a.self_profile.traits[0].ontology_path, ontology_path("cat"));
    a.self_profile.traits[0].evidence = "dog".into();
    assert!(validate_persona(&mut a, "I love my cat", "I would like someone with a dog").is_err());
}
#[test]
fn negation_is_not_positive_affinity() {
    let mut vectors = std::collections::HashMap::new();
    vectors.insert(text_key("cat"), vec![1.0, 0.0]);
    vectors.insert(text_key("ไม่ชอบแมว"), vec![0.98, 0.02]);
    let matcher = HybridMatcher::new(vectors, 1.0);
    let mut a = person("cat", "dog");
    a.self_profile.age = None;
    a.self_profile.traits[0].evidence = "ไม่ชอบแมว".into();
    assert!(validate_persona_with_matcher(&mut a, "ฉันไม่ชอบแมว", "dog", &matcher).is_err());
    a.self_profile.traits[0].value = "avoid:cat".into();
    validate_persona_with_matcher(&mut a, "ฉันไม่ชอบแมว", "dog", &matcher).unwrap();
    assert_eq!(
        score_pair(&a, &person("dog", "cat"))
            .unwrap()
            .reverse_percent,
        0.0
    );
}
#[test]
fn sensitive_inference_and_nonfinite_confidence_rejected() {
    let mut a = person("cat", "dog");
    a.self_profile.age = None;
    a.self_profile.traits[0].attribute = "inferred_income".into();
    assert!(validate_persona(&mut a, "cat", "dog").is_err());
    a.self_profile.traits[0].attribute = "pet_affinity".into();
    a.self_profile.traits[0].confidence = f64::NAN;
    assert!(validate_persona(&mut a, "cat", "dog").is_err());
}
#[test]
fn exact_age_and_aliases_need_evidence() {
    let mut a = person("cat", "dog");
    a.self_profile.gender = Some("female".into());
    a.self_profile.country = Some("Thailand".into());
    validate_persona(&mut a, "ผู้หญิง อายุ 30 อยู่ประเทศไทย cat", "dog").unwrap();
    assert_eq!(a.self_profile.gender.as_deref(), Some("female"));
    assert_eq!(a.self_profile.country.as_deref(), Some("thailand"));
    a.self_profile.age = Some(31);
    assert!(validate_persona(&mut a, "ผู้หญิง อายุ 30 อยู่ประเทศไทย cat", "dog").is_err());
}
#[test]
fn values_cannot_be_invented_from_unrelated_evidence() {
    let mut a = person("cat", "dog");
    a.self_profile.age = None;
    a.self_profile.traits[0].evidence = "I like dogs".into();
    assert!(validate_persona(&mut a, "I like dogs", "dog").is_err());
    assert!(!source_has("female", "male"));
    assert!(!scalar_supported("gender", "male", "I am female"));
    assert!(!source_has("cathedral", "cat"));
}
#[test]
fn cross_language_trait_grounding_uses_semantics_not_aliases() {
    use std::collections::HashMap;
    let mut p = Persona::default();
    p.self_profile.age = None;
    p.self_profile.traits = vec![EvidenceTrait {
        attribute: "hobby".into(),
        value: "baking".into(),
        evidence: "ชอบทำขนม".into(),
        confidence: 0.9,
        ontology_path: vec![],
        ..Default::default()
    }];
    let self_prompt = "ฉันชอบทำขนมมาก";
    // Lexical alone cannot ground an English canonical value against Thai evidence,
    // and there is no longer a hardcoded alias table to bridge it.
    assert!(validate_persona(&mut p, self_prompt, "").is_err());
    // A dense multilingual matcher grounds the genuine translation pair.
    let mut vectors = HashMap::new();
    vectors.insert(text_key("baking"), vec![1.0, 0.0, 0.0]);
    vectors.insert(text_key("ชอบทำขนม"), vec![0.98, 0.02, 0.0]);
    vectors.insert(text_key("skydiving"), vec![0.0, 1.0, 0.0]);
    let matcher = HybridMatcher::new(vectors, 1.0);
    validate_persona_with_matcher(&mut p, self_prompt, "", &matcher).unwrap();
    // A fabricated value unrelated to the quoted evidence is still rejected.
    p.self_profile.traits[0].value = "skydiving".into();
    assert!(validate_persona_with_matcher(&mut p, self_prompt, "", &matcher).is_err());
}
#[test]
fn validation_preserves_grounded_literal_across_repeated_passes() {
    // Regression: validation runs twice (demo extractor internal pass, then the extract
    // use case re-check). Rewriting the grounded Thai literal to a canonical English tag
    // in-place left a value the demo oracle could not re-ground against the same quote,
    // so extraction failed with "Trait value needs explicit support in its quoted evidence".
    let mut p = Persona::default();
    p.self_profile.age = None;
    p.self_profile.traits = vec![EvidenceTrait {
        attribute: "pet_affinity".into(),
        value: "แมว".into(),
        evidence: "แมว".into(),
        confidence: 1.0,
        ontology_path: vec![],
        ..Default::default()
    }];
    p.partner_preferences.criteria = vec![Criterion {
        attribute: "pet_affinity".into(),
        value: "แมว".into(),
        evidence: "แมว".into(),
        kind: "soft".into(),
        weight: 1.0,
        ..Default::default()
    }];
    let self_prompt = "ชอบแมว";
    let partner_prompt = "ชอบแมว";
    validate_persona(&mut p, self_prompt, partner_prompt).unwrap();
    assert_eq!(p.self_profile.traits[0].value, "แมว");
    assert_eq!(p.partner_preferences.criteria[0].value, "แมว");
    // Ontology paths stay server-owned even though the literal value is preserved.
    assert_eq!(p.self_profile.traits[0].ontology_path, ontology_path("แมว"));
    // The downstream re-validation must still ground the unchanged literal.
    validate_persona(&mut p, self_prompt, partner_prompt).unwrap();
    assert_eq!(p.self_profile.traits[0].value, "แมว");
    assert_eq!(p.partner_preferences.criteria[0].value, "แมว");
}
#[test]
fn eligibility_alone_does_not_create_compatibility() {
    let mut a = person("cat", "cat");
    let mut b = person("cat", "cat");
    a.partner_preferences.criteria[0].kind = "hard".into();
    b.partner_preferences.criteria[0].kind = "hard".into();
    let score = score_pair(&a, &b).unwrap();
    assert_eq!(score.match_percent, 0.0);
    assert_eq!(score.coverage, 0.0);
    assert!(score
        .components
        .iter()
        .all(|c| c.status == "required_pass" && c.weight == 0.0));
}

#[test]
fn match_explanation_uses_only_scored_evidence() {
    let a = person("cat", "cat");
    let b = person("dog", "dog");
    let score = score_pair(&a, &b).unwrap();
    let explanation = build_match_explanation(&score, true, &[]);
    // Reciprocal directions exist and are summarized without leaking the other side's
    // private preference values.
    assert!(explanation.you_to_them.len() >= 1);
    assert!(explanation.them_to_you.len() >= 1);
    assert!(!explanation
        .them_to_you
        .iter()
        .any(|e| e.text.contains("dog") || e.text.contains("cat")));
    assert!(explanation.birth_chart.is_none());
    assert!(!explanation.summary.is_empty());
    assert!(explanation.score_note.contains("not a probability"));
}

#[test]
fn match_explanation_flags_unknowns_without_fabrication() {
    let a = person("cat", "cat");
    let mut b = person("cat", "cat");
    b.partner_preferences
        .criteria
        .push(criterion("occupation", "Engineer", "soft"));
    let score = score_pair(&a, &b).unwrap();
    let explanation = build_match_explanation(&score, true, &[]);
    assert!(explanation
        .unknowns
        .iter()
        .any(|e| e.label == "Work" && e.text.contains("No information yet")));
    // One-sided assessment must say reciprocal fit is unknown.
    let one_sided = build_match_explanation(&score, false, &[]);
    assert!(one_sided
        .unknowns
        .iter()
        .any(|e| e.text.contains("reciprocal fit is unknown")));
}

#[test]
fn match_explanation_shared_entries_are_deterministic() {
    let a = person("cat", "cat");
    let b = person("cat", "cat");
    let score = score_pair(&a, &b).unwrap();
    let shared = serde_json::json!([
        {"kind": "trait", "attribute": "pet_affinity", "value": "cat"},
        {"kind": "trait", "attribute": "pet_affinity", "value": "cat"}
    ]);
    let explanation = build_match_explanation(&score, true, shared.as_array().unwrap());
    assert_eq!(explanation.shared.len(), 2);
    assert!(explanation
        .shared
        .iter()
        .all(|e| e.text.contains("You both mention cat")));
}

#[test]
fn private_reverse_preferences_are_redacted_from_serialized_score() {
    // The viewer's OWN spec and the candidate's PRIVATE reverse spec each carry a unique
    // canary in a preference VALUE (not just raw prompt/phone). Only the candidate's
    // reverse preference must be stripped before the score leaves the service as a search
    // result, an agent reply, or a stored history snapshot.
    let viewer = person("cat", "CANARY_OWN_SPEC_Y7");
    let candidate = person("cat", "CANARY_REVERSE_PREF_X9");
    let score = score_pair(&viewer, &candidate).unwrap();
    let mut value = serde_json::to_value(&score).unwrap();

    // Prove the leak exists in the raw serialized PairScore: the candidate's private
    // preference value is exposed in a them_to_you component's `desired`.
    let raw = value.to_string();
    assert!(raw.contains("CANARY_REVERSE_PREF_X9"));
    assert!(raw.contains("CANARY_OWN_SPEC_Y7"));
    assert!(score
        .components
        .iter()
        .any(|c| c.direction == "them_to_you" && c.desired == "CANARY_REVERSE_PREF_X9"));

    redact_private_preferences(&mut value);
    let redacted = value.to_string();
    // The private reverse-preference canary is gone from the ENTIRE payload...
    assert!(!redacted.contains("CANARY_REVERSE_PREF_X9"));
    // ...while the viewer's own spec canary survives (no over-redaction).
    assert!(redacted.contains("CANARY_OWN_SPEC_Y7"));

    value["match_explanation"]["birth_chart"] = serde_json::json!({"text":"PRIVATE_CHART_CANARY"});
    value["privacy_version"] = serde_json::json!(1);
    redact_private_chart(&mut value);
    assert!(
        !value.to_string().contains("PRIVATE_CHART_CANARY"),
        "private chart evidence must not survive outward-result redaction"
    );

    for c in value["components"].as_array().unwrap() {
        match c["direction"].as_str() {
            Some("them_to_you") => {
                assert!(c["desired"].is_null());
                assert!(c["evidence"].is_null());
            }
            Some("you_to_them") => {
                assert_eq!(c["desired"].as_str(), Some("CANARY_OWN_SPEC_Y7"));
            }
            _ => {}
        }
    }
}

#[test]
fn scoring_policy_two_sided_harmonic_one_sided_forward_and_zero_stays_zero() {
    fn score_with(forward: f64, reverse: f64, match_percent: f64) -> PairScore {
        PairScore {
            match_percent,
            forward_percent: forward,
            reverse_percent: reverse,
            coverage: 1.0,
            reason: String::new(),
            components: vec![],
            thresholds: ScoreThresholds::default(),
            tier: "primary".into(),
        }
    }
    // Two-sided 100/10: the domain harmonic mean (~18.18), never the old 75/25 average (77.5).
    let harmonic = (100.0 * harmonic_mean(1.0, 0.1) * 100.0).round() / 100.0;
    assert_eq!(harmonic, 18.18);
    let two_sided = score_with(100.0, 10.0, harmonic);
    assert_eq!(policy_match_percent(&two_sided, true), 18.18);
    assert!(policy_match_percent(&two_sided, true) < two_sided.thresholds.primary);

    // Two-sided 100/0: reverse evidence exists but scores zero -> the pair stays zero.
    let zero_reverse = score_with(100.0, 0.0, 0.0);
    assert_eq!(policy_match_percent(&zero_reverse, true), 0.0);

    // One-sided (candidate stated no scored preferences): forward alignment only.
    let one_sided = score_with(100.0, 0.0, 0.0);
    assert_eq!(policy_match_percent(&one_sided, false), 100.0);

    // Hard-requirements-only eligibility creates no scored compatibility in either direction.
    let mut a = person("cat", "cat");
    let mut b = person("cat", "cat");
    a.partner_preferences.criteria[0].kind = "hard".into();
    b.partner_preferences.criteria[0].kind = "hard".into();
    let eligibility = score_pair(&a, &b).unwrap();
    let has_reverse = eligibility
        .components
        .iter()
        .any(|c| c.direction == "them_to_you" && c.weight > 0.0);
    assert_eq!(policy_match_percent(&eligibility, has_reverse), 0.0);
}

#[test]
fn test_gumo_triples_durability_and_serde() {
    assert!(Durability::Transient < Durability::Situational);
    assert!(Durability::Situational < Durability::Persistent);

    let json_str = r#"{
            "auxiliary": "hasInterest",
            "predicate_path": ["Lifestyle", "Beverage", "Wine", "NaturalWine"],
            "leaf_detail": "Pet Nat",
            "intensity": "HIGH",
            "durability": "PERSISTENT",
            "inference_type": "EXPLICIT",
            "confidence": 0.95,
            "evidence": "I love drinking natural wine"
        }"#;
    let triple: GumoTriple = serde_json::from_str(json_str).unwrap();
    assert_eq!(triple.auxiliary, GumoAuxiliary::HasInterest);
    assert_eq!(triple.durability, Durability::Persistent);
    assert_eq!(triple.intensity, RangeIntensity::High);
    assert_eq!(triple.leaf_detail.as_deref(), Some("Pet Nat"));
}

#[test]
fn test_psychometrics_neo_pi_r_30_facets_and_hexaco() {
    let profile = PsychometricsProfile {
        neo_pi_r_facets: vec![
            NeoFacetScore {
                domain: NeoDomain::Openness,
                facet: NeoFacet::Aesthetics,
                direction: FacetDirection::High,
                confidence: 0.9,
                evidence: "love art galleries".into(),
            },
            NeoFacetScore {
                domain: NeoDomain::Conscientiousness,
                facet: NeoFacet::Order,
                direction: FacetDirection::Moderate,
                confidence: 0.8,
                evidence: "keep things tidy".into(),
            },
        ],
        hexaco_honesty_humility: vec![
            HexacoFacetScore {
                facet: HexacoFacet::Sincerity,
                direction: FacetDirection::High,
                confidence: 0.95,
                evidence: "always honest".into(),
            },
            HexacoFacetScore {
                facet: HexacoFacet::GreedAvoidance,
                direction: FacetDirection::High,
                confidence: 0.85,
                evidence: "don't care for luxury cars".into(),
            },
        ],
        relationship_readiness: Some(RelationshipReadiness {
            mating_context: Some("LONG_TERM_COMMITTED".into()),
            social_ratio: Some(0.4),
            evidence: Some("seeking serious life partner".into()),
        }),
    };

    let serialized = serde_json::to_string(&profile).unwrap();
    let deserialized: PsychometricsProfile = serde_json::from_str(&serialized).unwrap();
    assert_eq!(deserialized.neo_pi_r_facets.len(), 2);
    assert_eq!(deserialized.hexaco_honesty_humility.len(), 2);
    assert_eq!(deserialized.neo_pi_r_facets[0].facet, NeoFacet::Aesthetics);
    assert_eq!(
        deserialized.hexaco_honesty_humility[0].facet,
        HexacoFacet::Sincerity
    );
}

#[test]
fn test_schwartz_19_values_angles_distance_and_stance() {
    let v_act = SchwartzValueType::SelfDirectionAction;
    let v_conf = SchwartzValueType::ConformityRules;
    let v_tht = SchwartzValueType::SelfDirectionThought;

    assert_eq!(v_act.angle_degrees(), 0.0);
    assert_eq!(v_conf.angle_degrees(), 180.0);
    assert_eq!(v_tht.angle_degrees(), 340.0);

    // Circular distance between 0 and 180 is 180
    assert_eq!(v_act.circular_distance(&v_conf), 180.0);
    // Cosine compatibility is -1.0 (diametrically opposed)
    assert!((v_act.circular_compatibility(&v_conf) - (-1.0)).abs() < 1e-6);

    // Circular distance between 0 and 340 is 20
    assert_eq!(v_act.circular_distance(&v_tht), 20.0);
    // Cosine compatibility is positive (~0.9397)
    assert!(v_act.circular_compatibility(&v_tht) > 0.93);

    // Quadrants
    assert_eq!(
        v_act.higher_order_quadrant(),
        HigherOrderValueQuadrant::OpennessToChange
    );
    assert_eq!(
        v_conf.higher_order_quadrant(),
        HigherOrderValueQuadrant::Conservation
    );
    assert_eq!(
        SchwartzValueType::Achievement.higher_order_quadrant(),
        HigherOrderValueQuadrant::SelfEnhancement
    );
    assert_eq!(
        SchwartzValueType::UniversalismConcern.higher_order_quadrant(),
        HigherOrderValueQuadrant::SelfTranscendence
    );

    // Stance
    let score = SchwartzValueScore {
        value_name: SchwartzValueType::SelfDirectionAction,
        stance: ValueStance::Constrained,
        confidence: 0.88,
        evidence: "feeling restricted at my current job".into(),
    };
    assert_eq!(score.stance, ValueStance::Constrained);
}

#[test]
fn test_taste_vibe_vector_and_dual_layer_relatedness() {
    // Test array deserialization (from project spec)
    let array_json = r#"[0.85, 0.25, 0.40, 0.85]"#;
    let vibe_arr: TasteVibeVector = serde_json::from_str(array_json).unwrap();
    assert_eq!(vibe_arr.aesthetic_craft, 0.85);
    assert_eq!(vibe_arr.social_energy, 0.25);
    assert_eq!(vibe_arr.status_luxury, 0.40);
    assert_eq!(vibe_arr.omnivore_openness, 0.85);

    // Test object deserialization
    let obj_json = r#"{"aesthetic_craft": 0.80, "social_energy": 0.30, "status_luxury": 0.35, "omnivore_openness": 0.90}"#;
    let vibe_obj: TasteVibeVector = serde_json::from_str(obj_json).unwrap();
    assert_eq!(vibe_obj.aesthetic_craft, 0.80);

    // Cosine similarity
    let sim = vibe_arr.cosine_similarity(&vibe_obj);
    assert!(
        sim > 0.98,
        "Highbrow/Omnivore craft taste vectors must have near-1.0 cosine similarity: {}",
        sim
    );

    // Dual-layer relatedness (Natural Wine vs Craft Beer)
    let wine_path = ontology_path("wine");
    let beer_path = ontology_path("beer");
    let wp = wu_palmer(&wine_path, &beer_path);
    assert!(wp > 0.0);

    let rel = TasteVibeVector::dual_layer_relatedness(wp, &vibe_arr, &vibe_obj, Some(0.60));
    assert!(
        rel > 0.70,
        "Wine vs Beer vibe bridge should exceed 0.70 relatedness, got {}",
        rel
    );
}

#[test]
fn test_mate_selection_criteria_and_asymmetric_penalty() {
    let ism = IsmCriterion {
        ism_category: IsmCategory::WarmthTrust,
        attribute_name: "emotional_stability".into(),
        desired_value: "calm and supportive".into(),
        importance_weight: 1.0,
        evidence: "want someone warm and supportive".into(),
    };
    assert_eq!(ism.ism_category, IsmCategory::WarmthTrust);

    let factor_warmth = CsajbokFactor::Warmth;
    assert!(factor_warmth.is_dealmaker());
    assert!(!factor_warmth.is_dealbreaker());
    assert!(!factor_warmth.is_red_flag());

    let factor_abusive = CsajbokFactor::Abusive;
    assert!(!factor_abusive.is_dealmaker());
    assert!(factor_abusive.is_dealbreaker());
    assert!(!factor_abusive.is_red_flag());

    let factor_clingy = CsajbokFactor::Clingy;
    assert!(!factor_clingy.is_dealmaker());
    assert!(!factor_clingy.is_dealbreaker());
    assert!(factor_clingy.is_red_flag());

    // Asymmetric penalty multiplier
    let db = MateCriterion {
        target_dimension: "IsmMateCriteria".into(),
        attribute_name: "temper".into(),
        desired_value: "non-hostile".into(),
        filter_type: FilterSeverity::SoftDealbreaker,
        ism_category: Some(IsmCategory::WarmthTrust),
        csajbok_factor: Some(CsajbokFactor::Hostile),
        importance_weight: 1.0,
        asymmetric_penalty_multiplier: 3.0,
        evidence: "no angry or hostile people".into(),
        ..Default::default()
    };
    assert_eq!(db.asymmetric_penalty_multiplier, 3.0);
}

#[test]
fn test_strict_preference_ownership_isolation() {
    let self_text = "ชื่อแอน ผู้หญิง อายุ 28 อยู่ประเทศไทย ชอบอ่านหนังสือและดื่มชา";
    let partner_text = "อยากเจอผู้ชายอายุ 28 ถึง 35 ปี ที่รักสัตว์และชอบออกกำลังกาย";

    // Case 1: Valid dual-prompt persona
    let mut p = Persona {
        schema_version: 2,
        self_profile: SelfProfile {
            display_name: Some("แอน".into()),
            gender: Some("female".into()),
            age: Some(28),
            country: Some("Thailand".into()),
            traits: vec![EvidenceTrait {
                attribute: "hobby".into(),
                value: "reading".into(),
                evidence: "อ่านหนังสือ".into(),
                confidence: 1.0,
                ontology_path: vec![],
                ..Default::default()
            }],
            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![
                Criterion {
                    attribute: "gender".into(),
                    value: "male".into(),
                    kind: "hard".into(),
                    weight: 1.0,
                    evidence: "ผู้ชาย".into(),
                    ..Default::default()
                },
                Criterion {
                    attribute: "pet_affinity".into(),
                    value: "pets".into(),
                    kind: "soft".into(),
                    weight: 1.0,
                    evidence: "รักสัตว์".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        ..Default::default()
    };
    // Cross-language value/evidence pairs are grounded by the dense matcher, not aliases.
    let mut vectors = std::collections::HashMap::new();
    vectors.insert(text_key("reading"), vec![1.0, 0.0, 0.0, 0.0]);
    vectors.insert(text_key("อ่านหนังสือ"), vec![0.98, 0.02, 0.0, 0.0]);
    vectors.insert(text_key("pets"), vec![0.0, 1.0, 0.0, 0.0]);
    vectors.insert(text_key("รักสัตว์"), vec![0.0, 0.98, 0.02, 0.0]);
    vectors.insert(text_key("exercise"), vec![0.0, 0.0, 1.0, 0.0]);
    vectors.insert(text_key("ออกกำลังกาย"), vec![0.0, 0.0, 0.98, 0.02]);
    let matcher = HybridMatcher::new(vectors, 1.0);
    assert!(validate_persona_with_matcher(&mut p, self_text, partner_text, &matcher).is_ok());

    // Case 2: Self profile has evidence appearing ONLY in partner narrative
    let mut p_leak_partner_to_self = p.clone();
    p_leak_partner_to_self
        .self_profile
        .traits
        .push(EvidenceTrait {
            attribute: "hobby".into(),
            value: "exercise".into(),
            evidence: "ออกกำลังกาย".into(), // Only in partner_text!
            confidence: 1.0,
            ontology_path: vec![],
            ..Default::default()
        });
    let err = validate_persona_with_matcher(
        &mut p_leak_partner_to_self,
        self_text,
        partner_text,
        &matcher,
    )
    .unwrap_err();
    assert!(
        err.contains(
            "Preference ownership violation: partner narrative evidence found in self profile"
        ),
        "Expected partner->self violation, got: {}",
        err
    );

    // Case 3: Partner preference has evidence appearing ONLY in self narrative
    let mut p_leak_self_to_partner = p.clone();
    p_leak_self_to_partner
        .partner_preferences
        .criteria
        .push(Criterion {
            attribute: "hobby".into(),
            value: "reading".into(),
            kind: "soft".into(),
            weight: 1.0,
            evidence: "อ่านหนังสือ".into(), // Only in self_text!
            ..Default::default()
        });
    let err = validate_persona_with_matcher(
        &mut p_leak_self_to_partner,
        self_text,
        partner_text,
        &matcher,
    )
    .unwrap_err();
    assert!(
        err.contains(
            "Preference ownership violation: self narrative evidence found in partner preferences"
        ),
        "Expected self->partner violation, got: {}",
        err
    );
}

#[test]
fn test_backward_compatibility_v1_and_v2_json() {
    // Legacy v1 JSON (no 6-layer fields)
    let v1_json = r#"{
            "schema_version": 1,
            "self_profile": {
                "display_name": "Bob",
                "age": 30,
                "gender": "male",
                "country": "Thailand",
                "traits": [
                    {
                        "attribute": "pet_affinity",
                        "value": "dog",
                        "evidence": "I have a golden retriever",
                        "confidence": 0.95
                    }
                ]
            },
            "partner_preferences": {
                "criteria": [
                    {
                        "attribute": "pet_affinity",
                        "value": "pets",
                        "kind": "soft",
                        "weight": 1.0,
                        "evidence": "likes animals"
                    }
                ]
            },
            "follow_up_questions": []
        }"#;

    let persona_v1: Persona = serde_json::from_str(v1_json).unwrap();
    assert_eq!(persona_v1.schema_version, 1);
    assert_eq!(persona_v1.self_profile.display_name.as_deref(), Some("Bob"));
    assert!(persona_v1.self_profile.gumo_triples.is_empty());
    assert!(persona_v1.partner_preferences.dealbreakers.is_empty());

    // V2 Persona
    let mut persona_v2 = persona_v1.clone();
    persona_v2.schema_version = 2;
    persona_v2.self_profile.gumo_triples.push(GumoTriple {
        auxiliary: GumoAuxiliary::HasInterest,
        predicate_path: vec!["Lifestyle".into(), "Pets".into(), "Dog".into()],
        leaf_detail: Some("Golden Retriever".into()),
        intensity: RangeIntensity::High,
        durability: Durability::Persistent,
        inference_type: InferenceType::Explicit,
        confidence: 0.95,
        evidence: "I have a golden retriever".into(),
    });

    // score_pair succeeds across v1 and v2 personas
    let pair_score = score_pair(&persona_v1, &persona_v2);
    assert!(pair_score.is_some());
}

#[test]
fn test_persona_to_user_profile_input_and_profile_chunks() {
    let persona = Persona {
        schema_version: 2,
        self_profile: SelfProfile {
            display_name: Some("Maya".into()),
            age: Some(27),
            gender: Some("female".into()),
            country: Some("Bangkok, Thailand".into()),
            mbti: Some("ENFP".into()),
            traits: vec![EvidenceTrait {
                attribute: "hobby".into(),
                value: "climbing".into(),
                evidence: "rock climbing".into(),
                confidence: 0.95,
                ontology_path: vec!["Lifestyle".into(), "Sports".into()],
                ..Default::default()
            }],
            gumo_triples: vec![
                GumoTriple {
                    auxiliary: GumoAuxiliary::HasInterest,
                    predicate_path: vec![
                        "Lifestyle".into(),
                        "Coffee".into(),
                        "SpecialtyCoffee".into(),
                    ],
                    leaf_detail: Some("Drip Coffee".into()),
                    intensity: RangeIntensity::High,
                    durability: Durability::Persistent,
                    inference_type: InferenceType::Explicit,
                    confidence: 0.9,
                    evidence: "drip coffee lover".into(),
                },
                GumoTriple {
                    auxiliary: GumoAuxiliary::HasState,
                    predicate_path: vec!["Mood".into(), "TiredToday".into()],
                    leaf_detail: None,
                    intensity: RangeIntensity::Low,
                    durability: Durability::Transient, // Must be omitted from permanent chunks!
                    inference_type: InferenceType::Explicit,
                    confidence: 0.7,
                    evidence: "a bit tired today".into(),
                },
            ],
            schwartz_values: vec![SchwartzValueScore {
                value_name: SchwartzValueType::SelfDirectionAction,
                stance: ValueStance::Attained,
                confidence: 0.9,
                evidence: "freedom to explore".into(),
            }],
            lifestyle_aio: vec![AioItem {
                category: AioCategory::Activity,
                dimension: Some(AioDimension::Hobbies),
                raw_mention: "Bouldering weekends".into(),
                ontology_path: vec!["Sports".into(), "Climbing".into()],
                vibe_vector: None,
                evidence: "Bouldering weekends".into(),
            }],
            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![Criterion {
                attribute: "gender".into(),
                value: "male".into(),
                kind: "hard".into(),
                weight: 1.0,
                evidence: "looking for a man".into(),
                ..Default::default()
            }],
            ism_criteria: vec![IsmCriterion {
                ism_category: IsmCategory::WarmthTrust,
                attribute_name: "kindness".into(),
                desired_value: "gentle and patient".into(),
                importance_weight: 1.0,
                evidence: "gentle and patient".into(),
            }],
            dealmakers: vec![MateCriterion {
                target_dimension: "LifestyleAio".into(),
                attribute_name: "active".into(),
                desired_value: "likes outdoors".into(),
                filter_type: FilterSeverity::SoftDealmaker,
                importance_weight: 1.0,
                evidence: "likes outdoors".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };

    // Conversion to UserProfileInput
    let input = persona.to_user_profile_input();
    assert_eq!(input.display_name, "Maya");
    assert_eq!(input.age, 27);
    assert_eq!(input.gender, Gender::Female);
    assert!(input.lifestyle_hobbies.contains("SpecialtyCoffee"));
    // Transient triple must NOT appear in lifestyle text
    assert!(!input.lifestyle_hobbies.contains("TiredToday"));
    assert!(input.personality_values.contains("ENFP"));
    assert!(input.personality_values.contains("SelfDirectionAction"));
    assert!(input.ideal_partner_criteria.contains("WarmthTrust"));

    // Conversion to exactly 4 ProfileChunk instances
    let chunks = persona.to_profile_chunks();
    assert_eq!(chunks.len(), 4);
    assert_eq!(
        chunks[0].aspect,
        crate::domain::rag_chunks::ChunkAspect::LifestyleHobbies
    );
    assert_eq!(
        chunks[1].aspect,
        crate::domain::rag_chunks::ChunkAspect::PersonalityValues
    );
    assert_eq!(
        chunks[2].aspect,
        crate::domain::rag_chunks::ChunkAspect::IdealPartnerCriteria
    );
    assert_eq!(
        chunks[3].aspect,
        crate::domain::rag_chunks::ChunkAspect::SynthesizedPersonaTags
    );

    // Verify contextual prefix formatting
    assert!(chunks[0]
        .contextual_text
        .starts_with("[Aspect: Lifestyle & Hobbies | Profile: Maya, Age: 27, Gender: Female"));
    assert!(chunks[3]
        .contextual_text
        .starts_with("[Aspect: Synthesized Persona Tags | Profile: Maya, Age: 27, Gender: Female"));
}

#[test]
fn gender_dealbreaker_must_not_pass_opposite_gender() {
    // The extractor sometimes emits a concrete gender requirement as a discovered dealbreaker
    // carrying a demographics/gender ontology path. A candidate's own gender node shares that
    // path, so discovered_attribute_similarity returns 1.0 by path equality and the dealbreaker
    // reports required_pass for ANY gender. With another soft preference present the opposite
    // gender then scores above threshold and leaks into results (the production defect).
    let gender_node = |value: &str, ev: &str| DiscoveredAttribute {
        dimension: "gender".into(),
        label: "Gender".into(),
        value: value.into(),
        evidence: ev.into(),
        confidence: 1.0,
        filter_type: AttributeFilterType::SoftPreference,
        ontology_path: Some("demographics/gender".into()),
        ..Default::default()
    };
    let coffee_node = DiscoveredAttribute {
        dimension: "hobby".into(),
        label: "Hobby".into(),
        value: "coffee".into(),
        evidence: "coffee".into(),
        confidence: 1.0,
        filter_type: AttributeFilterType::SoftPreference,
        ontology_path: Some("hobby/coffee".into()),
        ..Default::default()
    };
    let mut viewer = Persona {
        self_profile: SelfProfile {
            gender: Some("female".into()),
            age: Some(29),
            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![],
            discovered_attributes: vec![
                DiscoveredAttribute {
                    dimension: "gender".into(),
                    label: "Gender".into(),
                    value: "female".into(),
                    evidence: "ต้องเป็นผู้หญิง".into(),
                    confidence: 1.0,
                    filter_type: AttributeFilterType::Dealbreaker,
                    ontology_path: Some("demographics/gender".into()),
                    ..Default::default()
                },
                DiscoveredAttribute {
                    dimension: "hobby".into(),
                    label: "Hobby".into(),
                    value: "coffee".into(),
                    evidence: "ชอบกาแฟ".into(),
                    confidence: 1.0,
                    filter_type: AttributeFilterType::SoftPreference,
                    ontology_path: Some("hobby/coffee".into()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        ..Default::default()
    };
    let male = Persona {
        self_profile: SelfProfile {
            gender: Some("male".into()),
            age: Some(30),
            discovered_attributes: vec![gender_node("male", "ผู้ชาย"), coffee_node.clone()],
            ..Default::default()
        },
        ..Default::default()
    };
    let female = Persona {
        self_profile: SelfProfile {
            gender: Some("female".into()),
            age: Some(30),
            discovered_attributes: vec![gender_node("female", "ผู้หญิง"), coffee_node.clone()],
            ..Default::default()
        },
        ..Default::default()
    };
    // Before the fix the male is not excluded: the gender dealbreaker path-matches his gender
    // node (required_pass) and coffee carries him above threshold.
    assert!(
        score_pair(&viewer, &male).is_some(),
        "test setup: male should leak before promotion"
    );
    promote_gender_requirement(&mut viewer.partner_preferences);
    assert!(viewer
        .partner_preferences
        .criteria
        .iter()
        .any(|c| c.attribute == "gender" && c.kind == "hard" && c.value == "female"));
    assert!(!viewer
        .partner_preferences
        .discovered_attributes
        .iter()
        .any(|a| a.dimension.eq_ignore_ascii_case("gender")));
    // After promotion the exact-equality hard gate excludes the male and keeps the female.
    assert!(
        score_pair(&viewer, &male).is_none(),
        "male must be excluded by the gender hard gate"
    );
    assert!(
        score_pair(&viewer, &female).is_some(),
        "female must remain eligible"
    );
}

#[test]
fn soft_gate_ignores_low_relevance_visual_noise() {
    let viewer = Persona {
        self_profile: SelfProfile {
            gender: Some("female".into()),
            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![criterion("style", "cafe minimal", "soft")],
            ..Default::default()
        },
        ..Default::default()
    };
    let candidate = Persona {
        self_profile: SelfProfile {
            gender: Some("male".into()),
            visual_archetypes: vec!["dark academia".into()],
            visual_confidence: Some(0.8),
            ..Default::default()
        },
        ..Default::default()
    };
    let matcher = |cos: f64| {
        let c = cos.clamp(0.0, 1.0);
        let s = (1.0 - c * c).sqrt();
        let mut v = std::collections::HashMap::new();
        v.insert(text_key("cafe minimal"), vec![1.0f32, 0.0]);
        v.insert(text_key("dark academia"), vec![c as f32, s as f32]);
        HybridMatcher::new(v, 0.9)
    };
    let gated = score_pair_with_matcher(&viewer, &candidate, &matcher(0.58)).unwrap();
    let comp = gated
        .components
        .iter()
        .find(|c| c.attribute == "style")
        .unwrap();
    assert_eq!(comp.score, 0.0, "dense noise must be gated: {comp:?}");
    let kept = score_pair_with_matcher(&viewer, &candidate, &matcher(0.85)).unwrap();
    let comp2 = kept
        .components
        .iter()
        .find(|c| c.attribute == "style")
        .unwrap();
    assert!(
        comp2.score > 0.0,
        "a strong semantic match must still count: {comp2:?}"
    );
}

/// Programmable matcher for axis tests: returns preset similarities, 0.0 otherwise.
struct StubMatcher {
    sims: std::collections::HashMap<(String, String), f64>,
}
impl StubMatcher {
    fn new(rows: &[(&str, &str, f64)]) -> Self {
        Self {
            sims: rows
                .iter()
                .map(|(a, b, s)| ((a.to_string(), b.to_string()), *s))
                .collect(),
        }
    }
}
impl SemanticMatcher for StubMatcher {
    fn similarity(&self, a: &str, b: &str) -> f64 {
        self.sims
            .get(&(a.to_string(), b.to_string()))
            .copied()
            .unwrap_or(0.0)
    }
}

fn tone_viewer(attribute: &str, value: &str) -> Persona {
    Persona {
        self_profile: SelfProfile {
            gender: Some("female".into()),
            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![criterion(attribute, value, "soft")],
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn skin_tone_axis_matches_structurally_and_separates_axes() {
    // ผิวขาว canonicalizes to `fair` by a clear semantic winner; สาวหมวย is roughly
    // equidistant from all tones, so it is NOT a skin-tone value.
    let m = StubMatcher::new(&[
        ("ผิวขาว", "fair", 0.80),
        ("ผิวขาว", "warm_tan", 0.55),
        ("ผิวขาว", "deep_tan", 0.45),
        ("สาวหมวย", "fair", 0.52),
        ("สาวหมวย", "warm_tan", 0.54),
        ("สาวหมวย", "deep_tan", 0.50),
    ]);
    let viewer = tone_viewer("Skin Tone", "ผิวขาว");
    let candidate = |tone: Option<&str>, arche: Option<&str>| Persona {
        self_profile: SelfProfile {
            gender: Some("male".into()),
            visual_skin_tone: tone.map(str::to_owned),
            visual_skin_confidence: tone.map(|_| 0.8),
            visual_archetypes: arche.map(|a| vec![a.to_string()]).unwrap_or_default(),
            visual_confidence: arche.map(|_| 0.8),
            ..Default::default()
        },
        ..Default::default()
    };
    let score = |c: &Persona| {
        let s = score_pair_with_matcher(&viewer, c, &m).unwrap();
        s.components
            .iter()
            .find(|x| x.attribute == "Skin Tone")
            .map(|x| x.score)
            .unwrap_or(-1.0)
    };
    let fair = candidate(Some("fair"), None);
    let tan = candidate(Some("deep_tan"), None);
    let face_only = candidate(None, Some("สาวหมวย"));
    assert!(score(&fair) > 0.0, "fair candidate must match ผิวขาว");
    assert_eq!(score(&tan), 0.0, "deep_tan must not match ผิวขาว");
    assert_eq!(
        score(&face_only),
        0.0,
        "a face archetype is not skin-tone evidence (cross-axis)"
    );
}

#[test]
fn face_archetype_spec_is_not_misread_as_skin_tone() {
    // A face spec (สาวหมวย) must NOT be routed into the skin-tone axis; it still matches
    // its own archetype through the general appearance path.
    let m = StubMatcher::new(&[
        ("สาวหมวย", "fair", 0.52),
        ("สาวหมวย", "warm_tan", 0.54),
        ("สาวหมวย", "deep_tan", 0.50),
    ]);
    let viewer = tone_viewer("Appearance", "สาวหมวย");
    let candidate = Persona {
        self_profile: SelfProfile {
            gender: Some("male".into()),
            visual_archetypes: vec!["สาวหมวย".into()],
            visual_confidence: Some(0.9),
            ..Default::default()
        },
        ..Default::default()
    };
    let s = score_pair_with_matcher(&viewer, &candidate, &m).unwrap();
    let comp = s
        .components
        .iter()
        .find(|x| x.attribute == "Appearance")
        .unwrap();
    assert!(
        comp.score > 0.0,
        "face archetype spec must still match its own archetype: {comp:?}"
    );
}

#[test]
fn typed_face_axis_rejects_skin_tone_evidence() {
    let m = StubMatcher::new(&[("ฝรั่ง", "fair", 0.95)]);
    let viewer = tone_viewer("face_archetype", "ฝรั่ง");
    let mut candidate = Persona {
        self_profile: SelfProfile {
            visual_skin_tone: Some("fair".into()),
            visual_skin_confidence: Some(0.95),
            ..Default::default()
        },
        ..Default::default()
    };
    let component_score = |c: &Persona| {
        score_pair_with_matcher(&viewer, c, &m)
            .unwrap()
            .components
            .iter()
            .find(|x| x.attribute == "face_archetype")
            .map(|x| x.score)
            .unwrap_or(-1.0)
    };
    assert_eq!(component_score(&candidate), 0.0);
    candidate.self_profile.visual_archetypes = vec!["ฝรั่ง".into()];
    candidate.self_profile.visual_confidence = Some(0.9);
    assert!(component_score(&candidate) > 0.0);
}

#[test]
fn typed_body_axis_rejects_face_evidence() {
    let m = StubMatcher::new(&[("ผอม", "สาวหมวย", 0.95)]);
    let viewer = tone_viewer("body_build", "ผอม");
    let mut candidate = Persona {
        self_profile: SelfProfile {
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: "face_archetype".into(),
                label: "face_archetype".into(),
                value: "สาวหมวย".into(),
                evidence: "เป็นสาวหมวย".into(),
                confidence: 0.9,
                ..Default::default()
            }],
            visual_archetypes: vec!["สาวหมวย".into()],
            visual_confidence: Some(0.9),
            ..Default::default()
        },
        ..Default::default()
    };
    let component_score = |c: &Persona| {
        score_pair_with_matcher(&viewer, c, &m)
            .unwrap()
            .components
            .iter()
            .find(|x| x.attribute == "body_build")
            .map(|x| x.score)
            .unwrap_or(-1.0)
    };
    assert_eq!(component_score(&candidate), 0.0);
    candidate
        .self_profile
        .discovered_attributes
        .push(DiscoveredAttribute {
            dimension: "body_build".into(),
            label: "body_build".into(),
            value: "ผอม".into(),
            evidence: "เป็นคนผอม".into(),
            confidence: 0.9,
            ..Default::default()
        });
    assert!(component_score(&candidate) > 0.0);
}

#[test]
fn discovered_face_axis_rejects_typed_skin_node() {
    let m = StubMatcher::new(&[("ฝรั่ง", "fair", 0.95)]);
    let viewer = Persona {
        partner_preferences: PartnerPreferences {
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: "face_archetype".into(),
                label: "face_archetype".into(),
                value: "ฝรั่ง".into(),
                evidence: "ขอคนฝรั่ง".into(),
                confidence: 1.0,
                filter_type: AttributeFilterType::SoftPreference,
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let candidate = |dimension: &str, value: &str| Persona {
        self_profile: SelfProfile {
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: dimension.into(),
                label: dimension.into(),
                value: value.into(),
                evidence: value.into(),
                confidence: 1.0,
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let component_score = |c: &Persona| {
        score_pair_with_matcher(&viewer, c, &m)
            .unwrap()
            .components
            .iter()
            .find(|x| x.attribute == "face_archetype")
            .map(|x| x.score)
            .unwrap_or(-1.0)
    };
    assert_eq!(component_score(&candidate("skin_tone", "fair")), 0.0);
    assert!(component_score(&candidate("face_archetype", "ฝรั่ง")) > 0.0);
}

#[test]
fn discovered_soft_nodes_use_relevance_gate() {
    let viewer = Persona {
        partner_preferences: PartnerPreferences {
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: "face_archetype".into(),
                label: "face_archetype".into(),
                value: "หมวย".into(),
                evidence: "ขอสาวหมวย".into(),
                confidence: 1.0,
                filter_type: AttributeFilterType::SoftPreference,
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let candidate = Persona {
        self_profile: SelfProfile {
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: "face_archetype".into(),
                label: "face_archetype".into(),
                value: "ตี๋".into(),
                evidence: "เป็นหนุ่มตี๋".into(),
                confidence: 1.0,
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let matcher = |cos: f64| {
        let c = cos.clamp(0.0, 1.0);
        let s = (1.0 - c * c).sqrt();
        let mut v = std::collections::HashMap::new();
        v.insert(text_key("หมวย"), vec![1.0f32, 0.0]);
        v.insert(text_key("ตี๋"), vec![c as f32, s as f32]);
        HybridMatcher::new(v, 0.9)
    };
    let component_score = |m: &dyn SemanticMatcher| {
        score_pair_with_matcher(&viewer, &candidate, m)
            .unwrap()
            .components
            .iter()
            .find(|x| x.attribute == "face_archetype")
            .map(|x| x.score)
            .unwrap_or(-1.0)
    };
    assert_eq!(component_score(&matcher(0.58)), 0.0);
    assert!(component_score(&matcher(0.85)) > 0.0);
}

#[test]
fn shared_extractor_ontology_path_cannot_turn_status_into_appearance_evidence() {
    let viewer = Persona {
        partner_preferences: PartnerPreferences {
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: "face_archetype".into(),
                label: "หมวย".into(),
                value: "หมวย".into(),
                evidence: "สาวหมวย".into(),
                ontology_path: Some("appearance/face_archetype".into()),
                filter_type: AttributeFilterType::SoftPreference,
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let candidate = Persona {
        self_profile: SelfProfile {
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: "relationship_status".into(),
                label: "Relationship status".into(),
                value: "single".into(),
                evidence: "โสด".into(),
                ontology_path: Some("appearance/face_archetype".into()),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let matcher = JudgedMatcher(std::collections::HashMap::new());
    let score = score_pair_with_matcher(&viewer, &candidate, &matcher).unwrap();
    assert_eq!(
        score.forward_percent, 0.0,
        "a shared path must not defeat a zero semantic score"
    );
}

#[test]
fn generic_appearance_criteria_use_typed_evidence_without_category_score_shortcuts() {
    for parent in ["appearance", "attraction"] {
        for actual_dimension in ["appearance", "face_archetype", "skin_tone", "body_build"] {
            let viewer = Persona {
                partner_preferences: PartnerPreferences {
                    criteria: vec![Criterion {
                        attribute: parent.into(),
                        value: "requested style".into(),
                        kind: "soft".into(),
                        evidence: "requested style".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                ..Default::default()
            };
            let candidate = Persona {
                self_profile: SelfProfile {
                    discovered_attributes: vec![DiscoveredAttribute {
                        dimension: actual_dimension.into(),
                        label: actual_dimension.into(),
                        value: "observed style".into(),
                        evidence: "observed style".into(),
                        confidence: 1.0,
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                ..Default::default()
            };
            let judged = |similarity| {
                JudgedMatcher(std::collections::HashMap::from([(
                    (text_key("requested style"), text_key("observed style")),
                    similarity,
                )]))
            };
            let yes = score_pair_with_matcher(&viewer, &candidate, &judged(1.0)).unwrap();
            assert_eq!(
                yes.forward_percent, 100.0,
                "{parent} should reach {actual_dimension} evidence"
            );
            let no = score_pair_with_matcher(&viewer, &candidate, &judged(0.0)).unwrap();
            assert_eq!(
                no.forward_percent, 0.0,
                "sharing a physical category must not imply semantic support"
            );
        }
    }
}
