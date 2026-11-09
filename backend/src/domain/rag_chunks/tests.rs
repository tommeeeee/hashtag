use super::*;

#[test]
fn test_profile_decomposition_produces_four_aspects() {
    let input = UserProfileInput {
        user_id: "user_123".into(),
        display_name: "Ploy".into(),
        age: 24,
        gender: Gender::Female,
        location: "Bangkok".into(),
        lifestyle_hobbies: "ชอบไปคาเฟ่ ถ่ายรูป เล่นโยคะ #cafehopping #yoga".into(),
        personality_values: "Introverted ใจเย็น ชอบอ่านหนังสือ มีเป้าหมายชัดเจน".into(),
        ideal_partner_criteria: "ผู้ชายอายุ 24-30 ไม่สูบบุหรี่ รักสัตว์ คุยรู้เรื่อง".into(),
        tags: vec!["#cafe".into(), "introvert".into(), "catlover".into()],
        metadata: HardFilterMetadata {
            target_gender: Some(Gender::Male),
            min_age: Some(24),
            max_age: Some(30),
            location: Some("Bangkok".into()),
            max_distance_km: Some(30.0),
            intent: Some(Intent::SeriousRelationship),
            smoking: Some(HabitStatus::Never),
            drinking: Some(HabitStatus::Socially),
            ..Default::default()
        },
    };

    let chunks = decompose_user_profile(&input);
    assert_eq!(chunks.len(), 4);

    assert_eq!(chunks[0].aspect, ChunkAspect::LifestyleHobbies);
    assert!(chunks[0]
        .contextual_text
        .contains("[Aspect: Lifestyle & Hobbies"));
    assert!(chunks[0].contextual_text.contains("Profile: Ploy"));
    assert!(chunks[0].contextual_text.contains("Age: 24"));
    assert!(chunks[0].hashtags.contains(&"#cafehopping".to_string()));

    assert_eq!(chunks[1].aspect, ChunkAspect::PersonalityValues);
    assert!(chunks[1].contextual_text.contains("Introverted"));

    assert_eq!(chunks[2].aspect, ChunkAspect::IdealPartnerCriteria);
    assert!(chunks[2].contextual_text.contains("ไม่สูบบุหรี่"));

    assert_eq!(chunks[3].aspect, ChunkAspect::SynthesizedPersonaTags);
    assert!(chunks[3].hashtags.contains(&"#catlover".to_string()));
}

#[test]
fn test_contextual_prefix_format() {
    let prefix = format_contextual_chunk(
        ChunkAspect::LifestyleHobbies,
        "Alex",
        28,
        Gender::Male,
        "Chiang Mai",
        "Rock climbing, hiking, craft coffee",
        &["#climbing".into(), "#coffee".into()],
    );

    assert_eq!(
            prefix,
            "[Aspect: Lifestyle & Hobbies | Profile: Alex, Age: 28, Gender: Male, Location: Chiang Mai] Content: Rock climbing, hiking, craft coffee | Tags: #climbing #coffee"
        );
}

#[test]
fn test_hashtag_extraction_and_normalization() {
    let tags = extract_and_normalize_hashtags(
        "Loving #cafehopping and #BKK_food! #cafehopping again",
        &["travel".into(), "#foodie".into()],
    );

    assert!(tags.contains(&"#travel".to_string()));
    assert!(tags.contains(&"#foodie".to_string()));
    assert!(tags.contains(&"#cafehopping".to_string()));
    assert!(tags.contains(&"#bkk_food".to_string()));
}

#[test]
fn test_parse_gender_and_habit_status_bilingual() {
    assert_eq!(parse_gender(Some("female")), Gender::Female);
    assert_eq!(parse_gender(Some("ผู้หญิง")), Gender::Female);
    assert_eq!(parse_gender(Some("ผญ")), Gender::Female);
    assert_eq!(parse_gender(Some("male")), Gender::Male);
    assert_eq!(parse_gender(Some("ผู้ชาย")), Gender::Male);
    assert_eq!(parse_gender(Some("non-binary")), Gender::NonBinary);
    assert_eq!(parse_gender(Some("ใครก็ได้")), Gender::Any);
    assert_eq!(parse_gender(None), Gender::Any);

    assert_eq!(parse_habit_status(Some("never")), Some(HabitStatus::Never));
    assert_eq!(parse_habit_status(Some("ไม่สูบ")), Some(HabitStatus::Never));
    assert_eq!(parse_habit_status(Some("ไม่ดื่ม")), Some(HabitStatus::Never));
    assert_eq!(
        parse_habit_status(Some("socially")),
        Some(HabitStatus::Socially)
    );
    assert_eq!(
        parse_habit_status(Some("สังสรรค์")),
        Some(HabitStatus::Socially)
    );
    assert_eq!(
        parse_habit_status(Some("regularly")),
        Some(HabitStatus::Regularly)
    );
    assert_eq!(
        parse_habit_status(Some("สูบประจำ")),
        Some(HabitStatus::Regularly)
    );
    assert_eq!(parse_habit_status(Some("unknown_text")), None);
}

#[test]
fn test_extract_hard_filter_metadata_and_decompose_persona() {
    use crate::domain::persona::{
        Criterion, Durability, EvidenceTrait, GumoAuxiliary, GumoTriple, PartnerPreferences,
        Persona, SelfProfile,
    };

    let persona = Persona {
        schema_version: 2,
        self_profile: SelfProfile {
            display_name: Some("Ken".into()),
            age: Some(29),
            gender: Some("male".into()),
            country: Some("Bangkok".into()),
            traits: vec![
                EvidenceTrait {
                    attribute: "smoking".into(),
                    value: "never".into(),
                    evidence: "never smoke".into(),
                    confidence: 1.0,
                    ..Default::default()
                },
                EvidenceTrait {
                    attribute: "drinking".into(),
                    value: "socially".into(),
                    evidence: "drink with friends".into(),
                    confidence: 1.0,
                    ..Default::default()
                },
            ],
            gumo_triples: vec![GumoTriple {
                auxiliary: GumoAuxiliary::HasAvoidance,
                predicate_path: vec!["Lifestyle".into(), "Habits".into(), "Smoking".into()],
                leaf_detail: Some("Cigarettes".into()),
                durability: Durability::Persistent,
                evidence: "avoid smoking".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        partner_preferences: PartnerPreferences {
            criteria: vec![
                Criterion {
                    attribute: "gender".into(),
                    value: "ผู้หญิง".into(),
                    kind: "hard".into(),
                    weight: 1.0,
                    evidence: "ชอบผู้หญิง".into(),
                    ..Default::default()
                },
                Criterion {
                    attribute: "age".into(),
                    value: "25-32".into(),
                    kind: "hard".into(),
                    weight: 1.0,
                    evidence: "25-32".into(),
                    min: Some(25.0),
                    max: Some(32.0),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        ..Default::default()
    };

    let meta = extract_hard_filter_metadata(&persona);
    assert_eq!(meta.target_gender, Some(Gender::Female));
    assert_eq!(meta.min_age, Some(25));
    assert_eq!(meta.max_age, Some(32));
    assert_eq!(meta.location.as_deref(), Some("Bangkok"));
    assert_eq!(meta.smoking, Some(HabitStatus::Never));
    assert_eq!(meta.drinking, Some(HabitStatus::Socially));

    let chunks = decompose_persona(&persona);
    assert_eq!(chunks.len(), 4);
    assert_eq!(chunks[0].aspect, ChunkAspect::LifestyleHobbies);
    assert_eq!(chunks[1].aspect, ChunkAspect::PersonalityValues);
    assert_eq!(chunks[2].aspect, ChunkAspect::IdealPartnerCriteria);
    assert_eq!(chunks[3].aspect, ChunkAspect::SynthesizedPersonaTags);
    assert_eq!(chunks[0].metadata.target_gender, Some(Gender::Female));
}
