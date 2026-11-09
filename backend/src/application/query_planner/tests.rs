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
    let query = "Looking for female 25-30 in Chiang Mai, non-smoker, loves #workout and #climbing";

    let plan = planner.plan_match_query(query, Some("28M software engineer into outdoor sports"));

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
    let plan = planner.plan_match_query("ชอบเล่นบอร์ดเกม ดูอนิเมะ", Some("หนุ่มโปรแกรมเมอร์ ชอบอ่านหนังสือ"));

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
