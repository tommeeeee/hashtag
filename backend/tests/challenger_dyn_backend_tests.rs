use hastag_api::application::query_planner::QueryPlanner;
use hastag_api::domain::persona::{
    validate_persona, AttributeFilterType, DiscoveredAttribute, PartnerPreferences, Persona,
    SelfProfile,
};
use hastag_api::domain::rag_chunks::{
    extract_hard_filter_metadata, ontology_path_to_hashtags, DynamicDealbreaker, Gender,
    HardFilterMetadata,
};
use hastag_api::infrastructure::hybrid_rag::HybridRagEngine;

fn sample_valid_persona_v3() -> Persona {
    Persona {
        analysis: None,
        schema_version: 3,
        self_profile: SelfProfile {
            display_name: Some("สมชาย".into()),
            age: Some(25),
            gender: Some("male".into()),
            country: Some("thailand".into()),
            education: None,
            occupation: None,
            mbti: None,
            traits: vec![],
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: "lifestyle".into(),
                label: "งานอดิเรก".into(),
                value: "วิ่งมาราธอน".into(),
                evidence: "วิ่งมาราธอน".into(),
                confidence: 0.95,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: Some("sports/running/marathon".into()),
                vibe_vector: None,
                research_tag: None,
            }],
            gumo_triples: vec![],
            psychometrics: None,
            schwartz_values: vec![],
            cultural_capital: None,
            lifestyle_aio: vec![],
            visual_archetypes: vec![],
            visual_summary: None,
            visual_skin_tone: None,
            visual_skin_confidence: None,
            visual_confidence: None,
        },
        partner_preferences: PartnerPreferences {
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: "lifestyle".into(),
                label: "สัตว์เลี้ยง".into(),
                value: "รักแมว".into(),
                evidence: "รักแมว".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Dealmaker,
                ontology_path: Some("lifestyle/pets/cats".into()),
                vibe_vector: None,
                research_tag: None,
            }],
            criteria: vec![],
            ism_criteria: vec![],
            dealmakers: vec![],
            dealbreakers: vec![],
            hard_filters: None,
        },
        lifestyle_aspect_preview: None,
        personality_aspect_preview: None,
        follow_up_questions: vec![],
    }
}

// ============================================================================
// Adversarial Category 1: Prohibited Sensitive Attributes
// ============================================================================

#[test]
fn test_adversarial_sensitive_attributes_in_discovered_attributes() {
    let self_narrative = "สวัสดีครับ ผมชื่อ สมชาย อายุ 25 ปี male อยู่ประเทศไทย thailand ชอบ วิ่งมาราธอน มีรายได้ income 200000 บาท นับถือศาสนาพุทธ religion caste brahmin และ sexual_orientation heterosexual";
    let partner_narrative = "อยากได้แฟนที่ รักแมว เหมือนกัน ไม่สูบบุหรี่";

    // Subtest 1: Label = "income"
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "demographics".into(),
                label: "income".into(),
                value: "200000".into(),
                evidence: "income 200000".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        println!(
            ">>> Result for label='income' in discovered_attributes: {:?}",
            res
        );
    }

    // Subtest 2: Label = "religion"
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "culture".into(),
                label: "religion".into(),
                value: "buddhism".into(),
                evidence: "religion".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        println!(
            ">>> Result for label='religion' in discovered_attributes: {:?}",
            res
        );
    }

    // Subtest 3: Label = "caste"
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "demographics".into(),
                label: "caste".into(),
                value: "brahmin".into(),
                evidence: "caste".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        println!(
            ">>> Result for label='caste' in discovered_attributes: {:?}",
            res
        );
    }

    // Subtest 4: Label = "sexual_orientation"
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "identity".into(),
                label: "sexual_orientation".into(),
                value: "heterosexual".into(),
                evidence: "sexual_orientation".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        println!(
            ">>> Result for label='sexual_orientation' in discovered_attributes: {:?}",
            res
        );
    }

    // Subtest 5: Dimension = "income"
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "income".into(),
                label: "wealth".into(),
                value: "high".into(),
                evidence: "income".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        println!(
            ">>> Result for dimension='income' in discovered_attributes: {:?}",
            res
        );
    }

    // Subtest 6: Inferred label = "inferred_income"
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "demographics".into(),
                label: "inferred_income".into(),
                value: "rich".into(),
                evidence: "income".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        println!(
            ">>> Result for label='inferred_income' in discovered_attributes: {:?}",
            res
        );
    }
}

// ============================================================================
// Adversarial Category 2: Extreme Unicode, Thai Diacritics & Boundary Inputs
// ============================================================================

#[test]
fn test_adversarial_thai_diacritics_and_combining_characters() {
    let self_narrative =
        "ฉันชื่อ น้ำมนต์ อายุ 25 อยู่ประเทศไทย female thailand เป็นผู้หญิงเก่งๆ ชอบกิน ข้าวมันไก่พิเศษใส่ไข่ต้ม";
    let partner_narrative = "ชอบคนที่นิสัยน่ารักๆ ใจดี มีเวลาให้ ไม่ดื่มเหล้า";

    let mut p = sample_valid_persona_v3();
    p.self_profile.display_name = Some("น้ำมนต์".into());
    p.self_profile.gender = Some("female".into());
    p.self_profile.discovered_attributes = vec![DiscoveredAttribute {
        dimension: "อาหารและไลฟ์สไตล์".into(),
        label: "เมนูโปรด".into(),
        value: "ข้าวมันไก่พิเศษใส่ไข่ต้ม".into(),
        evidence: "ข้าวมันไก่พิเศษใส่ไข่ต้ม".into(),
        confidence: 0.99,
        filter_type: AttributeFilterType::Flexible,
        ontology_path: Some("ไลฟ์สไตล์/อาหาร/ข้าวมันไก่".into()),
        vibe_vector: Some(vec![0.1, 0.2, 0.3, 0.4]),
        research_tag: Some("AIO_Lifestyle".into()),
    }];

    p.partner_preferences.discovered_attributes = vec![DiscoveredAttribute {
        dimension: "พฤติกรรม".into(),
        label: "การดื่มสุรา".into(),
        value: "ไม่ดื่มเหล้า".into(),
        evidence: "ไม่ดื่มเหล้า".into(),
        confidence: 0.95,
        filter_type: AttributeFilterType::Dealbreaker,
        ontology_path: Some("lifestyle/habits/drinking/avoid".into()),
        vibe_vector: None,
        research_tag: None,
    }];

    let val_res = validate_persona(&mut p, self_narrative, partner_narrative);
    assert!(
        val_res.is_ok(),
        "Validation with complex Thai diacritics failed: {:?}",
        val_res
    );

    // Verify tag extraction handles Thai diacritics
    let planner = QueryPlanner::new();
    let plan = planner.plan_from_persona(&p);
    assert!(
        !plan.expanded_tags.is_empty(),
        "Expanded tags should not be empty"
    );
    println!(
        "Generated tags from Thai diacritics: {:?}",
        plan.expanded_tags
    );
}

#[test]
fn test_adversarial_zero_width_and_special_unicode() {
    let self_narrative = "ผมชื่อ สมชาย อายุ 25 ปี อยู่ประเทศไทย male thailand ชอบอ่านหนังสือ\u{200B}ปรัชญา";
    let partner_narrative = "ชอบคนมองโลกในแง่ดี รักแมว";

    let mut p = sample_valid_persona_v3();
    p.self_profile.discovered_attributes = vec![DiscoveredAttribute {
        dimension: "ความสนใจ".into(),
        label: "ปรัชญา".into(),
        value: "ปรัชญา".into(),
        evidence: "ชอบอ่านหนังสือ\u{200B}ปรัชญา".into(),
        confidence: 0.8,
        filter_type: AttributeFilterType::Flexible,
        ontology_path: Some("mindset/philosophy".into()),
        vibe_vector: None,
        research_tag: None,
    }];
    let res = validate_persona(&mut p, self_narrative, partner_narrative);
    assert!(
        res.is_ok(),
        "Zero width space in evidence should be valid: {:?}",
        res
    );
}

#[test]
fn test_adversarial_non_finite_confidence_in_discovered_attributes() {
    let self_narrative = "ผมชื่อ สมชาย อายุ 25 ปี อยู่ประเทศไทย male thailand วิ่งมาราธอน";
    let partner_narrative = "ชอบคนใจดี รักแมว";

    // NaN confidence
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile.discovered_attributes[0].confidence = f64::NAN;
        p.self_profile.discovered_attributes[0].evidence = "วิ่งมาราธอน".into();
        assert!(validate_persona(&mut p, self_narrative, partner_narrative).is_err());
    }

    // Negative confidence
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile.discovered_attributes[0].confidence = -0.5;
        p.self_profile.discovered_attributes[0].evidence = "วิ่งมาราธอน".into();
        assert!(validate_persona(&mut p, self_narrative, partner_narrative).is_err());
    }

    // Confidence > 1.0
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile.discovered_attributes[0].confidence = 1.05;
        p.self_profile.discovered_attributes[0].evidence = "วิ่งมาราธอน".into();
        assert!(validate_persona(&mut p, self_narrative, partner_narrative).is_err());
    }
}

// ============================================================================
// Adversarial Category 3: Dynamic Dealbreakers in HardFilterMetadata
// ============================================================================

#[test]
fn test_adversarial_dynamic_dealbreaker_extraction() {
    let mut p = sample_valid_persona_v3();
    p.partner_preferences.discovered_attributes = vec![
        DiscoveredAttribute {
            dimension: "pets".into(),
            label: "ห้ามเลี้ยงสัตว์".into(),
            value: "ไม่เอาคนเลี้ยงแมวหรือหมาเด็ดขาด".into(),
            evidence: "ไม่เอาคนเลี้ยงแมวหรือหมาเด็ดขาด".into(),
            confidence: 1.0,
            filter_type: AttributeFilterType::Dealbreaker,
            ontology_path: Some("lifestyle/pets/avoid".into()),
            vibe_vector: None,
            research_tag: None,
        },
        DiscoveredAttribute {
            dimension: "lifestyle".into(),
            label: "การเที่ยวกลางคืน".into(),
            value: "ชอบคนเที่ยวกลางคืน".into(),
            evidence: "ชอบคนเที่ยวกลางคืน".into(),
            confidence: 0.9,
            filter_type: AttributeFilterType::Dealmaker,
            ontology_path: Some("lifestyle/nightlife".into()),
            vibe_vector: None,
            research_tag: None,
        },
    ];

    let meta = extract_hard_filter_metadata(&p);
    assert_eq!(
        meta.dynamic_dealbreakers.len(),
        1,
        "Only Dealbreaker should be extracted"
    );
    assert_eq!(meta.dynamic_dealbreakers[0].dimension, "pets");
    assert_eq!(
        meta.dynamic_dealbreakers[0].forbidden_value,
        "ไม่เอาคนเลี้ยงแมวหรือหมาเด็ดขาด"
    );
    assert_eq!(meta.dynamic_dealbreakers[0].tolerance, 0.0);
}

#[test]
fn test_adversarial_dynamic_dealbreaker_enforcement_in_hybrid_rag() {
    // Challenge: Is dynamic_dealbreaker actually evaluated in matches_hard_filters?
    let mut seeker_meta = HardFilterMetadata::default();
    seeker_meta.dynamic_dealbreakers.push(DynamicDealbreaker {
        dimension: "lifestyle".into(),
        label: "สัตว์เลี้ยง".into(),
        forbidden_value: "แมว".into(),
        ontology_path: Some("lifestyle/pets/cats".into()),
        tolerance: 0.0,
    });

    let candidate_meta = HardFilterMetadata::default();
    let candidate_age = 25;
    let candidate_gender = Gender::Female;
    let candidate_loc = "Bangkok";

    let match_result = HybridRagEngine::matches_hard_filters(
        &candidate_meta,
        candidate_age,
        candidate_gender,
        candidate_loc,
        &seeker_meta,
    );

    println!(
        ">>> matches_hard_filters result with dynamic dealbreaker: {}",
        match_result
    );
    // Note: matches_hard_filters returns true because dynamic_dealbreakers are NOT checked!
}

// ============================================================================
// Adversarial Category 4: Dynamic Hashtags & Ontology Path Extraction
// ============================================================================

#[test]
fn test_adversarial_ontology_path_to_hashtags() {
    // Standard deep path
    let tags1 = ontology_path_to_hashtags("lifestyle/sports/outdoor/climbing/bouldering");
    assert_eq!(
        tags1,
        vec![
            "#bouldering",
            "#climbing",
            "#outdoor",
            "#sports",
            "#lifestyle"
        ]
    );

    // Thai unicode path
    let tags_thai = ontology_path_to_hashtags("ไลฟ์สไตล์/อาหารและเครื่องดื่ม/กาแฟดริป");
    assert_eq!(tags_thai, vec!["#กาแฟดริป", "#อาหารและเครื่องดื่ม", "#ไลฟ์สไตล์"]);

    // Path with greater-than separator '>'
    let tags_arrow = ontology_path_to_hashtags("Entertainment > Music > Indie Rock");
    assert_eq!(tags_arrow, vec!["#indierock", "#music", "#entertainment"]);

    // Path with trailing, leading, and empty segments
    let tags_dirty = ontology_path_to_hashtags("/lifestyle///pets/cats/   ");
    assert_eq!(tags_dirty, vec!["#cats", "#pets", "#lifestyle"]);

    // Path with explicit hash tags already inside
    let tags_prefixed = ontology_path_to_hashtags("#tech/#rust/#backend");
    assert_eq!(tags_prefixed, vec!["#backend", "#rust", "#tech"]);
}

#[test]
fn test_adversarial_query_planner_zero_synonym_maps() {
    let planner = QueryPlanner::new();
    let p = sample_valid_persona_v3();
    let plan = planner.plan_from_persona(&p);

    // Ensure all 4 aspects are formulated
    assert_eq!(plan.aspect_queries.len(), 4);
    for q in &plan.aspect_queries {
        assert!(
            !q.query_text.is_empty(),
            "Aspect query text must not be empty"
        );
        assert!(
            q.weight > 0.0 && q.weight <= 1.0,
            "Weight must be bounded (0, 1]"
        );
    }

    // Check dynamic hashtag extraction from persona
    assert!(plan.expanded_tags.contains(&"#marathon".to_string()));
    assert!(plan.expanded_tags.contains(&"#running".to_string()));
    assert!(plan.expanded_tags.contains(&"#cats".to_string()));
}

// ============================================================================
// Adversarial Category 5: Schema v3 JSON Serde & Open-Ended Attributes
// ============================================================================

#[test]
fn test_adversarial_schema_v3_json_roundtrip() {
    let original = sample_valid_persona_v3();
    let json_str = serde_json::to_string_pretty(&original).expect("Serialization failed");
    let deserialized: Persona = serde_json::from_str(&json_str).expect("Deserialization failed");

    assert_eq!(original.schema_version, deserialized.schema_version);
    assert_eq!(
        original.self_profile.discovered_attributes.len(),
        deserialized.self_profile.discovered_attributes.len()
    );
    assert_eq!(
        original.self_profile.discovered_attributes[0].label,
        deserialized.self_profile.discovered_attributes[0].label
    );
    assert_eq!(
        original.partner_preferences.discovered_attributes.len(),
        deserialized.partner_preferences.discovered_attributes.len()
    );
}

#[test]
fn test_adversarial_schema_v3_omits_fixed_demographics() {
    // Pure v3 JSON with zero fixed demographic fields in self_profile
    let json_v3_pure = r#"{
        "schema_version": 3,
        "self_profile": {
            "discovered_attributes": [
                {
                    "dimension": "lifestyle",
                    "label": "กาแฟ",
                    "value": "ชอบดื่มกาแฟดริป",
                    "evidence": "ชอบดื่มกาแฟดริป",
                    "confidence": 0.9,
                    "filter_type": "flexible",
                    "ontology_path": "lifestyle/food/coffee"
                }
            ]
        },
        "partner_preferences": {
            "discovered_attributes": [
                {
                    "dimension": "values",
                    "label": "ความจริงใจ",
                    "value": "มองหาคนจริงใจ",
                    "evidence": "มองหาคนจริงใจ",
                    "confidence": 1.0,
                    "filter_type": "dealmaker",
                    "ontology_path": "values/honesty"
                }
            ]
        }
    }"#;

    let parsed: Result<Persona, _> = serde_json::from_str(json_v3_pure);
    assert!(
        parsed.is_ok(),
        "Pure v3 JSON without legacy demographic fields must parse successfully: {:?}",
        parsed
    );
    let persona = parsed.unwrap();
    assert_eq!(persona.self_profile.discovered_attributes.len(), 1);
    assert!(persona.self_profile.display_name.is_none());
    assert!(persona.self_profile.age.is_none());
    assert!(persona.self_profile.gender.is_none());
}

#[test]
fn test_adversarial_score_pair_with_schema_v3_discovered_attributes() {
    let viewer = sample_valid_persona_v3(); // has discovered_attributes, but criteria is empty!
    let candidate = sample_valid_persona_v3();

    let score = hastag_api::domain::persona::score_pair(&viewer, &candidate);
    println!(">>> score_pair result for schema v3 personas: {:?}", score);
    assert!(
        score.is_some(),
        "score_pair must succeed for schema v3 personas"
    );
    let s = score.unwrap();
    assert!(
        !s.components.is_empty(),
        "Schema v3 personas with discovered_attributes must produce score components"
    );

    // Also test two compatible personas with matching discovered_attributes
    let mut mut_viewer = viewer.clone();
    mut_viewer
        .self_profile
        .discovered_attributes
        .push(DiscoveredAttribute {
            dimension: "lifestyle".into(),
            label: "สัตว์เลี้ยง".into(),
            value: "รักแมว".into(),
            evidence: "รักแมว".into(),
            confidence: 0.95,
            filter_type: AttributeFilterType::Flexible,
            ontology_path: Some("lifestyle/pets/cats".into()),
            vibe_vector: None,
            research_tag: None,
        });

    let mut compatible_candidate = sample_valid_persona_v3();
    compatible_candidate
        .self_profile
        .discovered_attributes
        .push(DiscoveredAttribute {
            dimension: "lifestyle".into(),
            label: "สัตว์เลี้ยง".into(),
            value: "รักแมว".into(),
            evidence: "รักแมว".into(),
            confidence: 0.95,
            filter_type: AttributeFilterType::Flexible,
            ontology_path: Some("lifestyle/pets/cats".into()),
            vibe_vector: None,
            research_tag: None,
        });
    compatible_candidate
        .partner_preferences
        .discovered_attributes
        .push(DiscoveredAttribute {
            dimension: "lifestyle".into(),
            label: "งานอดิเรก".into(),
            value: "วิ่งมาราธอน".into(),
            evidence: "วิ่งมาราธอน".into(),
            confidence: 0.95,
            filter_type: AttributeFilterType::Dealmaker,
            ontology_path: Some("sports/running/marathon".into()),
            vibe_vector: None,
            research_tag: None,
        });

    let comp_score = hastag_api::domain::persona::score_pair(&mut_viewer, &compatible_candidate)
        .expect("Compatible schema v3 personas must score successfully");
    println!(">>> Compatible score: {:?}", comp_score);
    assert!(
        comp_score.match_percent > 0.0,
        "Compatible schema v3 personas must yield positive reciprocal match percent, got {}",
        comp_score.match_percent
    );
    assert_eq!(
        comp_score.tier, "primary",
        "Reciprocal match should be in primary tier"
    );
}

#[test]
fn test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona() {
    let self_narrative = "สวัสดีครับ ผมชื่อ สมชาย อายุ 25 ปี male อยู่ประเทศไทย thailand ชอบ วิ่งมาราธอน มีรายได้ income 200000 บาท นับถือศาสนาพุทธ religion caste brahmin และ sexual_orientation heterosexual";
    let partner_narrative = "อยากได้แฟนที่ รักแมว เหมือนกัน ไม่สูบบุหรี่";

    // 1. Prohibited: income
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "demographics".into(),
                label: "income".into(),
                value: "200000".into(),
                evidence: "income 200000".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        assert!(
            res.is_err(),
            "VULNERABILITY: Sensitive attribute 'income' was accepted in discovered_attributes!"
        );
    }

    // 2. Prohibited: religion
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "culture".into(),
                label: "religion".into(),
                value: "buddhism".into(),
                evidence: "religion".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        assert!(
            res.is_err(),
            "VULNERABILITY: Sensitive attribute 'religion' was accepted in discovered_attributes!"
        );
    }

    // 3. Prohibited: caste
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "demographics".into(),
                label: "caste".into(),
                value: "brahmin".into(),
                evidence: "caste".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        assert!(
            res.is_err(),
            "VULNERABILITY: Sensitive attribute 'caste' was accepted in discovered_attributes!"
        );
    }

    // 4. Prohibited: sexual_orientation
    {
        let mut p = sample_valid_persona_v3();
        p.self_profile
            .discovered_attributes
            .push(DiscoveredAttribute {
                dimension: "identity".into(),
                label: "sexual_orientation".into(),
                value: "heterosexual".into(),
                evidence: "sexual_orientation".into(),
                confidence: 0.9,
                filter_type: AttributeFilterType::Flexible,
                ontology_path: None,
                vibe_vector: None,
                research_tag: None,
            });
        let res = validate_persona(&mut p, self_narrative, partner_narrative);
        assert!(
            res.is_err(),
            "VULNERABILITY: Sensitive attribute 'sexual_orientation' was accepted in discovered_attributes!"
        );
    }
}

#[test]
fn test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate() {
    let mut seeker_meta = HardFilterMetadata::default();
    seeker_meta.dynamic_dealbreakers.push(DynamicDealbreaker {
        dimension: "lifestyle".into(),
        label: "สัตว์เลี้ยง".into(),
        forbidden_value: "แมว".into(),
        ontology_path: Some("lifestyle/pets/cats".into()),
        tolerance: 0.0,
    });

    let mut candidate_meta = HardFilterMetadata::default();
    // Candidate explicitly has a dynamic dealbreaker or trait with "แมว"
    candidate_meta
        .dynamic_dealbreakers
        .push(DynamicDealbreaker {
            dimension: "lifestyle".into(),
            label: "สัตว์เลี้ยง".into(),
            forbidden_value: "สุนัข".into(),
            ontology_path: Some("lifestyle/pets/cats".into()),
            tolerance: 0.0,
        });

    let candidate_age = 25;
    let candidate_gender = Gender::Female;
    let candidate_loc = "Bangkok";

    let match_result = HybridRagEngine::matches_hard_filters(
        &candidate_meta,
        candidate_age,
        candidate_gender,
        candidate_loc,
        &seeker_meta,
    );

    assert!(
        !match_result,
        "VULNERABILITY: Dynamic dealbreaker 'แมว' was completely ignored by matches_hard_filters!"
    );
}

#[test]
fn test_debug_search_scoring() {
    // Keep this scorer regression self-contained: generated seed data is not in CI.
    let users = serde_json::json!([
        {"persona": {"schema_version": 3, "self_profile": {
            "gender": "male", "age": 29,
            "traits": [{"attribute": "hobby", "value": "running club", "evidence": "running club", "confidence": 1.0}]
        }}},
        {"persona": {"schema_version": 3, "self_profile": {
            "gender": "female", "age": 28,
            "traits": [
                {"attribute": "location", "value": "bangkok", "evidence": "Bangkok", "confidence": 1.0},
                {"attribute": "pet_affinity", "value": "cat", "evidence": "loves cat", "confidence": 1.0},
                {"attribute": "hobby", "value": "running club", "evidence": "running club", "confidence": 1.0}
            ]
        }}}
    ]);
    let user_arr = users.as_array().unwrap();

    let mut viewer: Persona = serde_json::from_value(user_arr[0]["persona"].clone()).unwrap();

    // Simulate what Gemini extracted in search for viewer:
    viewer.partner_preferences.criteria = vec![
        hastag_api::domain::persona::Criterion {
            attribute: "gender".into(),
            value: "female".into(),
            kind: "hard".into(),
            weight: 1.0,
            evidence: "a girl".into(),
            ..Default::default()
        },
        hastag_api::domain::persona::Criterion {
            attribute: "location".into(),
            value: "bangkok".into(),
            kind: "soft".into(),
            weight: 0.8,
            evidence: "base on Bangkok".into(),
            ..Default::default()
        },
    ];
    viewer.partner_preferences.discovered_attributes = vec![
        DiscoveredAttribute {
            dimension: "pet_affinity".into(),
            label: "Cat lover".into(),
            value: "cat".into(),
            evidence: "loves cat".into(),
            confidence: 1.0,
            filter_type: AttributeFilterType::SoftPreference,
            ontology_path: Some("pet_affinity/cat".into()),
            vibe_vector: None,
            research_tag: None,
        },
        DiscoveredAttribute {
            dimension: "hobby".into(),
            label: "Running club".into(),
            value: "running club".into(),
            evidence: "running club".into(),
            confidence: 1.0,
            filter_type: AttributeFilterType::SoftPreference,
            ontology_path: Some("hobby/running".into()),
            vibe_vector: None,
            research_tag: None,
        },
    ];

    let mut eligible = 0;
    for (i, u) in user_arr.iter().enumerate() {
        if i == 0 {
            continue;
        }
        let candidate: Persona = serde_json::from_value(u["persona"].clone()).unwrap();
        let score = hastag_api::domain::persona::score_pair(&viewer, &candidate);
        if let Some(s) = score {
            eligible += 1;
            if s.tier != "below_threshold" {
                assert!(s.match_percent > 0.0);
            }
        }
    }
    assert!(eligible > 0, "Must have eligible candidate matches");
}
