use super::*;
use crate::application::ports::NotificationStorePort;
use crate::domain::{
    entities::{NotificationItem, OutboxEvent},
    rag_chunks::{ChunkAspect, HardFilterMetadata, ProfileChunk},
};
use sea_orm::{ConnectionTrait, EntityTrait, Statement};
use uuid::Uuid;

use serde_json::json;

#[tokio::test]
async fn ensure_user_preserves_existing_identity_and_rejects_conflicts() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let id = Uuid::new_v4();
    store
        .ensure_user(
            id,
            "+66891234001",
            "Original",
            Some("original@example.test"),
        )
        .await
        .unwrap();
    let note = NotificationItem::new(id, "Preserve", "Existing notification");
    store.create_notification(&note).await.unwrap();
    let before = user::Entity::find_by_id(id)
        .one(&store.db)
        .await
        .unwrap()
        .unwrap();
    store
        .ensure_user(id, "+66891234001", "", None)
        .await
        .unwrap();
    let after = user::Entity::find_by_id(id)
        .one(&store.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(before.display_name, after.display_name);
    assert_eq!(before.email, after.email);
    assert_eq!(before.updated_at, after.updated_at);
    assert!(store
        .ensure_user(Uuid::new_v4(), "+66891234001", "Other", None)
        .await
        .is_err());
    assert!(store
        .ensure_user(id, "+66891234002", "Other", None)
        .await
        .is_err());
    assert!(store.find_user_by_id(id).await.unwrap().is_some());
    assert_eq!(
        store.list_notifications(id, None, 10).await.unwrap().len(),
        1
    );
}

#[tokio::test]
async fn uniqueness_and_compare_swap_are_database_atomic() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let pending = json!({"status":"pending"});
    assert!(store
        .create("interest", "a:b", "a", "b", pending.clone())
        .await
        .unwrap());
    assert!(!store
        .create("interest", "a:b", "a", "b", pending.clone())
        .await
        .unwrap());
    assert!(store
        .replace_if(
            "interest",
            "a:b",
            pending.clone(),
            json!({"status":"accepted"})
        )
        .await
        .unwrap());
    assert!(!store
        .replace_if("interest", "a:b", pending, json!({"status":"rejected"}))
        .await
        .unwrap());
    assert_eq!(
        store.get("interest", "a:b").await.unwrap(),
        Some(json!({"status":"accepted"}))
    );
    assert_eq!(store.list("interest", Some("a")).await.unwrap().len(), 1);
    assert!(store.list("interest", Some("b")).await.unwrap().is_empty());
}

#[tokio::test]
async fn test_user_persistence_by_phone() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let phone = "+66891234567";
    let display_name = "Test User";

    let not_found = store.find_user_by_phone(phone).await.unwrap();
    assert!(not_found.is_none());

    let created = store
        .create_user_with_phone(phone, display_name)
        .await
        .unwrap();
    assert_eq!(created.phone, phone);

    let found = store.find_user_by_phone(phone).await.unwrap();
    assert!(found.is_some());
    let found_user = found.unwrap();
    assert_eq!(found_user.id, created.id);
    assert_eq!(found_user.phone, phone);

    let by_id = store.find_user_by_id(created.id).await.unwrap();
    assert!(by_id.is_some());
    assert_eq!(by_id.unwrap().phone, phone);
}

#[tokio::test]
async fn test_notification_persistence_and_read_tracking() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let user = store
        .create_user_with_phone("+66811112222", "Alice")
        .await
        .unwrap();

    let notif1 = NotificationItem::new(user.id, "Title 1", "Body 1");
    let notif2 = NotificationItem::new(user.id, "Title 2", "Body 2");

    store.create_notification(&notif1).await.unwrap();
    store.create_notification(&notif2).await.unwrap();

    let list = store.get_notifications(user.id, None, 10).await.unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|n| n.user_id == user.id && !n.is_read()));

    // Mark notif1 as read
    store
        .mark_notifications_read(user.id, &[notif1.id])
        .await
        .unwrap();

    let list_after = store.get_notifications(user.id, None, 10).await.unwrap();
    let read_item = list_after.iter().find(|n| n.id == notif1.id).unwrap();
    assert!(read_item.is_read());
    let unread_item = list_after.iter().find(|n| n.id == notif2.id).unwrap();
    assert!(!unread_item.is_read());
}

#[tokio::test]
async fn test_outbox_events_lifecycle() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let agg_id = Uuid::new_v4();
    let event = OutboxEvent::new(
        "interest",
        agg_id,
        "interest.created",
        json!({"sender_id": "u1", "recipient_id": "u2"}),
    );

    store.insert_outbox_event(&event).await.unwrap();

    let pending = store.fetch_unprocessed_outbox_events(10).await.unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id, event.id);
    assert_eq!(pending[0].event_type, "interest.created");
    assert!(!pending[0].is_processed());

    // Mark processed
    store.mark_outbox_event_processed(event.id).await.unwrap();

    let pending_after = store.fetch_unprocessed_outbox_events(10).await.unwrap();
    assert!(pending_after.is_empty());
}

#[tokio::test]
async fn test_save_notification_with_outbox_transactional() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let user = store
        .create_user_with_phone("+66833334444", "Bob")
        .await
        .unwrap();

    let notif = NotificationItem::new(user.id, "Match Accepted", "You matched with Bob!");
    let outbox = OutboxEvent::new(
        "match",
        user.id,
        "match.accepted",
        json!({"user_id": user.id}),
    );

    store
        .save_notification_with_outbox(&notif, &outbox)
        .await
        .unwrap();

    let notifs = store.get_notifications(user.id, None, 10).await.unwrap();
    assert_eq!(notifs.len(), 1);
    assert_eq!(notifs[0].id, notif.id);

    let outbox_events = store.fetch_unprocessed_outbox_events(10).await.unwrap();
    assert_eq!(outbox_events.len(), 1);
    assert_eq!(outbox_events[0].id, outbox.id);
}

#[tokio::test]
async fn test_profile_chunks_crud_lifecycle() {
    use crate::domain::rag_chunks::{
        decompose_user_profile, Gender, HabitStatus, HardFilterMetadata, Intent, UserProfileInput,
    };

    let store = Store::connect("sqlite::memory:").await.unwrap();
    let user_id = "user_test_999";

    let input = UserProfileInput {
        user_id: user_id.into(),
        display_name: "Ploy".into(),
        age: 24,
        gender: Gender::Female,
        location: "Bangkok".into(),
        lifestyle_hobbies: "ชอบไปคาเฟ่ ถ่ายรูปกล้องฟิล์ม เล่นโยคะ #cafehopping #yoga".into(),
        personality_values: "Introverted ใจเย็น รักความสงบ ชอบอ่านหนังสือในห้อง".into(),
        ideal_partner_criteria: "ผู้ชายอายุ 24-30 ไม่สูบบุหรี่ รักสัตว์ คุยรู้เรื่อง".into(),
        tags: vec![
            "#cafehopping".into(),
            "#yoga".into(),
            "#ทาสแมว".into(),
            "#introvert".into(),
        ],
        metadata: HardFilterMetadata {
            target_gender: Some(Gender::Male),
            min_age: Some(24),
            max_age: Some(30),
            location: Some("Bangkok".into()),
            intent: Some(Intent::SeriousRelationship),
            smoking: Some(HabitStatus::Never),
            drinking: Some(HabitStatus::Socially),
            ..Default::default()
        },
    };

    let chunks = decompose_user_profile(&input);
    assert_eq!(chunks.len(), 4);

    // Batch save chunks
    store.save_profile_chunks(&chunks).await.unwrap();

    // Count chunks
    let total = store.count_profile_chunks().await.unwrap();
    assert_eq!(total, 4);

    // Fetch all chunks for user
    let user_chunks = store.get_profile_chunks_by_user(user_id).await.unwrap();
    assert_eq!(user_chunks.len(), 4);

    // Fetch by single chunk_id
    let lifestyle_id = format!("{user_id}_lifestyle");
    let fetched = store.get_profile_chunk(&lifestyle_id).await.unwrap();
    assert!(fetched.is_some());
    let chunk = fetched.unwrap();
    assert_eq!(chunk.aspect, ChunkAspect::LifestyleHobbies);
    assert_eq!(chunk.user_id, user_id);
    assert!(chunk.hashtags.contains(&"#cafehopping".to_string()));
    assert_eq!(chunk.metadata.target_gender, Some(Gender::Male));

    // Fetch by aspect
    let by_aspect = store
        .get_profile_chunk_by_aspect(user_id, ChunkAspect::IdealPartnerCriteria)
        .await
        .unwrap();
    assert!(by_aspect.is_some());
    assert_eq!(by_aspect.unwrap().aspect, ChunkAspect::IdealPartnerCriteria);

    // Fetch chunks by aspect across users
    let aspect_chunks = store
        .get_chunks_by_aspect(ChunkAspect::PersonalityValues, 10)
        .await
        .unwrap();
    assert_eq!(aspect_chunks.len(), 1);
    assert_eq!(aspect_chunks[0].user_id, user_id);

    // Find by hashtags
    let tag_matches = store
        .find_chunks_by_hashtags(&["#cafehopping".into()], 10)
        .await
        .unwrap();
    assert!(!tag_matches.is_empty());
    assert!(tag_matches
        .iter()
        .any(|c| c.hashtags.contains(&"#cafehopping".to_string())));

    // Find with filters
    let filtered = store
        .find_chunks_with_filters(
            Some(ChunkAspect::LifestyleHobbies),
            Some("Male"),
            Some(20),
            Some(35),
            Some("Bangkok"),
            10,
        )
        .await
        .unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].chunk_id, lifestyle_id);

    // Delete chunks for user
    let deleted = store.delete_profile_chunks_by_user(user_id).await.unwrap();
    assert_eq!(deleted, 4);

    // Verify count is 0
    let remaining = store.count_profile_chunks().await.unwrap();
    assert_eq!(remaining, 0);
}

#[tokio::test]
async fn test_profile_chunk_upsert_behavior() {
    let store = Store::connect("sqlite::memory:").await.unwrap();

    let chunk_v1 = ProfileChunk {
        chunk_id: "u1_lifestyle".into(),
        user_id: "u1".into(),
        aspect: ChunkAspect::LifestyleHobbies,
        contextual_text: "Original text".into(),
        raw_text: "Original raw".into(),
        hashtags: vec!["#coffee".into()],
        metadata: HardFilterMetadata::default(),
        embedding: None,
    };

    store.save_profile_chunk(&chunk_v1).await.unwrap();
    assert_eq!(store.count_profile_chunks().await.unwrap(), 1);

    // Save again with same ID and modified content
    let chunk_v2 = ProfileChunk {
        chunk_id: "u1_lifestyle".into(),
        user_id: "u1".into(),
        aspect: ChunkAspect::LifestyleHobbies,
        contextual_text: "Updated text".into(),
        raw_text: "Updated raw".into(),
        hashtags: vec!["#coffee".into(), "#espresso".into()],
        metadata: HardFilterMetadata::default(),
        embedding: None,
    };

    store.save_profile_chunk(&chunk_v2).await.unwrap();
    // Should not duplicate rows
    assert_eq!(store.count_profile_chunks().await.unwrap(), 1);

    let fetched = store
        .get_profile_chunk("u1_lifestyle")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched.raw_text, "Updated raw");
    assert_eq!(fetched.hashtags.len(), 2);
}

#[tokio::test]
async fn test_profile_chunk_embedding_persistence() {
    let store = Store::connect("sqlite::memory:").await.unwrap();

    let embedding = vec![0.123f32, -0.456f32, 0.789f32];
    let chunk = ProfileChunk {
        chunk_id: "u2_personality".into(),
        user_id: "u2".into(),
        aspect: ChunkAspect::PersonalityValues,
        contextual_text: "Text with embedding".into(),
        raw_text: "Raw text".into(),
        hashtags: vec![],
        metadata: HardFilterMetadata::default(),
        embedding: Some(embedding.clone()),
    };

    store.save_profile_chunk(&chunk).await.unwrap();

    let fetched = store
        .get_profile_chunk("u2_personality")
        .await
        .unwrap()
        .unwrap();
    assert!(fetched.embedding.is_some());
    let read_emb = fetched.embedding.unwrap();
    assert_eq!(read_emb.len(), 3);
    assert!((read_emb[0] - 0.123).abs() < 1e-5);
    assert!((read_emb[1] - (-0.456)).abs() < 1e-5);
    assert!((read_emb[2] - 0.789).abs() < 1e-5);

    // Save with None
    let chunk_none = ProfileChunk {
        chunk_id: "u3_criteria".into(),
        user_id: "u3".into(),
        aspect: ChunkAspect::IdealPartnerCriteria,
        contextual_text: "No embedding".into(),
        raw_text: "Raw".into(),
        hashtags: vec![],
        metadata: HardFilterMetadata::default(),
        embedding: None,
    };

    store.save_profile_chunk(&chunk_none).await.unwrap();
    let fetched_none = store
        .get_profile_chunk("u3_criteria")
        .await
        .unwrap()
        .unwrap();
    assert!(fetched_none.embedding.is_none());
}

#[tokio::test]
async fn chart_platform_migration_supports_multiple_charts_and_revisions_per_owner() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let owner = store
        .create_user_with_phone("+66855550123", "Synthetic owner")
        .await
        .unwrap();
    let other_owner = store
        .create_user_with_phone("+66855550124", "Other synthetic owner")
        .await
        .unwrap();
    let backend = store.db.get_database_backend();

    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_source_documents (document_ref, owner_id, kind) VALUES (?, ?, ?)",
            vec!["synthetic-doc".into(), owner.id.into(), "manual".into()],
        ))
        .await
        .unwrap();

    for chart_id in ["synthetic-chart-a", "synthetic-chart-b"] {
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO charts (chart_id, owner_id, system) VALUES (?, ?, ?)",
                vec![
                    chart_id.into(),
                    owner.id.into(),
                    "fixture.synthetic.contract".into(),
                ],
            ))
            .await
            .unwrap();
    }

    for (chart_id, revision, document_ref) in [
        ("synthetic-chart-a", 1, Some("synthetic-doc")),
        ("synthetic-chart-a", 2, None),
        ("synthetic-chart-b", 1, None),
    ] {
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO chart_revisions (chart_id, revision, owner_id, schema_version, source_document_ref) VALUES (?, ?, ?, ?, ?)",
                vec![
                    chart_id.into(),
                    revision.into(),
                    owner.id.into(),
                    "1.0".into(),
                    document_ref.map(Into::into).unwrap_or(sea_orm::Value::String(None)),
                ],
            ))
            .await
            .unwrap();
    }

    let counts = store
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT COUNT(*) AS chart_count FROM charts WHERE owner_id = ?",
            vec![owner.id.into()],
        ))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(counts.try_get::<i64>("", "chart_count").unwrap(), 2);

    let revisions = store
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT COUNT(*) AS revision_count FROM chart_revisions WHERE chart_id = ?",
            vec!["synthetic-chart-a".into()],
        ))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(revisions.try_get::<i64>("", "revision_count").unwrap(), 2);

    let interpretations = store
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT COUNT(*) AS interpretation_count FROM chart_interpretations WHERE chart_id = ?",
            vec!["synthetic-chart-a".into()],
        ))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        interpretations
            .try_get::<i64>("", "interpretation_count")
            .unwrap(),
        0
    );

    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_facts (fact_id, chart_id, revision, owner_id, fact_kind, fact_key, value_type, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            vec![
                "synthetic-fact".into(),
                "synthetic-chart-a".into(),
                1.into(),
                owner.id.into(),
                "observed".into(),
                "fixture.synthetic.fact".into(),
                "text".into(),
                "observed".into(),
            ],
        ))
        .await
        .unwrap();

    assert!(store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_consent_events (consent_event_id, chart_id, revision, owner_id, consent_kind, granted, consent_version) VALUES (?, ?, ?, ?, ?, ?, ?)",
            vec![
                "synthetic-consent".into(),
                "synthetic-chart-a".into(),
                1.into(),
                owner.id.into(),
                "use_for_matching".into(),
                false.into(),
                1.into(),
            ],
        ))
        .await
        .is_ok());

    assert!(store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_consent_events (consent_event_id, chart_id, revision, owner_id, consent_kind, granted, consent_version) VALUES (?, ?, ?, ?, ?, ?, ?)",
            vec![
                "foreign-consent".into(),
                "synthetic-chart-a".into(),
                1.into(),
                other_owner.id.into(),
                "use_for_matching".into(),
                true.into(),
                1.into(),
            ],
        ))
        .await
        .is_err());

    assert!(store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_facts (fact_id, chart_id, revision, owner_id, fact_kind, fact_key, value_type, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            vec![
                "bad-fact".into(),
                "synthetic-chart-a".into(),
                1.into(),
                owner.id.into(),
                "observed".into(),
                "fixture.key".into(),
                "text".into(),
                "invented-status".into(),
            ],
        ))
        .await
        .is_err());
}

async fn chart_count(store: &Store, table: &str) -> i64 {
    let result = store
        .db
        .query_one(Statement::from_string(
            store.db.get_database_backend(),
            format!("SELECT COUNT(*) AS count FROM {table}"),
        ))
        .await
        .unwrap()
        .unwrap();
    result.try_get("", "count").unwrap()
}

#[tokio::test]
async fn chart_expiry_cleanup_is_bounded_and_preserves_unexpired_data() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let owner = store
        .create_user_with_phone("+66891234091", "Chart expiry")
        .await
        .unwrap();
    let backend = store.db.get_database_backend();
    let now = chrono::Utc::now();
    let expired = (now - chrono::Duration::days(1)).to_rfc3339();
    let future = (now + chrono::Duration::days(1)).to_rfc3339();

    for (document_ref, expires_at) in [
        ("expired-source-1", expired.as_str()),
        ("expired-source-2", expired.as_str()),
        ("future-source", future.as_str()),
    ] {
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO chart_source_documents (document_ref, owner_id, kind, expires_at) VALUES (?, ?, 'manual', ?)",
                vec![document_ref.into(), owner.id.into(), expires_at.into()],
            ))
            .await
            .unwrap();
    }

    for chart_id in ["expiry-chart-a", "expiry-chart-b"] {
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO charts (chart_id, owner_id, system) VALUES (?, ?, 'synthetic')",
                vec![chart_id.into(), owner.id.into()],
            ))
            .await
            .unwrap();
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO chart_revisions (chart_id, revision, owner_id, schema_version) VALUES (?, 1, ?, '1.0')",
                vec![chart_id.into(), owner.id.into()],
            ))
            .await
            .unwrap();
    }

    for (evaluation_id, expires_at) in [
        ("expired-evaluation-1", expired.as_str()),
        ("expired-evaluation-2", expired.as_str()),
        ("future-evaluation", future.as_str()),
    ] {
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO chart_pair_evaluations (evaluation_id, owner_id, chart_a_id, chart_a_revision, chart_b_id, chart_b_revision, system, rule_version, direction, evaluation, expires_at) VALUES (?, ?, 'expiry-chart-a', 1, 'expiry-chart-b', 1, 'synthetic', '1', 'mutual', '{}', ?)",
                vec![evaluation_id.into(), owner.id.into(), expires_at.into()],
            ))
            .await
            .unwrap();
    }

    for (interpretation_id, expires_at) in [
        ("expired-interpretation-1", expired.as_str()),
        ("expired-interpretation-2", expired.as_str()),
        ("future-interpretation", future.as_str()),
    ] {
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO chart_interpretations (interpretation_id, chart_id, revision, system, rule_version, interpretation, expires_at) VALUES (?, 'expiry-chart-a', 1, 'synthetic', '1', '{}', ?)",
                vec![interpretation_id.into(), expires_at.into()],
            ))
            .await
            .unwrap();
    }

    assert!(store.cleanup_expired_chart_data(now, 0).await.is_err());
    let first = store.cleanup_expired_chart_data(now, 1).await.unwrap();
    assert_eq!(first.source_documents, 1);
    assert_eq!(first.pair_evaluations, 1);
    assert_eq!(first.interpretations, 1);
    assert_eq!(chart_count(&store, "chart_source_documents").await, 2);
    assert_eq!(chart_count(&store, "chart_pair_evaluations").await, 2);
    assert_eq!(chart_count(&store, "chart_interpretations").await, 2);

    let second = store.cleanup_expired_chart_data(now, 1).await.unwrap();
    assert_eq!(second.source_documents, 1);
    assert_eq!(second.pair_evaluations, 1);
    assert_eq!(second.interpretations, 1);
    assert_eq!(chart_count(&store, "chart_source_documents").await, 1);
    assert_eq!(chart_count(&store, "chart_pair_evaluations").await, 1);
    assert_eq!(chart_count(&store, "chart_interpretations").await, 1);
}

#[tokio::test]
async fn chart_source_soft_delete_redacts_data_and_only_removes_linked_revisions() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let owner = store
        .create_user_with_phone("+66891234092", "Chart owner")
        .await
        .unwrap();
    let other_owner = store
        .create_user_with_phone("+66891234093", "Other owner")
        .await
        .unwrap();
    let backend = store.db.get_database_backend();
    for (document_ref, metadata) in [
        ("soft-delete-source", r#"{"sensitive":"source"}"#),
        ("keep-source", r#"{"retain":"this"}"#),
    ] {
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO chart_source_documents (document_ref, owner_id, kind, media_type, input_hash, retention_policy, metadata) VALUES (?, ?, 'manual', 'image/png', 'private-hash', 'private retention', ?)",
                vec![document_ref.into(), owner.id.into(), metadata.into()],
            ))
            .await
            .unwrap();
    }
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO charts (chart_id, owner_id, system, label) VALUES ('soft-delete-chart', ?, 'synthetic', 'private label'), ('only-deleted-chart', ?, 'synthetic', 'remove label'), ('unrelated-empty-chart', ?, 'synthetic', 'keep label')",
            vec![owner.id.into(), owner.id.into(), owner.id.into()],
        ))
        .await
        .unwrap();
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_revisions (chart_id, revision, owner_id, schema_version, source_document_ref) VALUES ('only-deleted-chart', 1, ?, '1.0', 'soft-delete-source')",
            vec![owner.id.into()],
        ))
        .await
        .unwrap();
    for (revision, document_ref) in [(1, "soft-delete-source"), (2, "keep-source")] {
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO chart_revisions (chart_id, revision, owner_id, schema_version, source_document_ref) VALUES ('soft-delete-chart', ?, ?, '1.0', ?)",
                vec![revision.into(), owner.id.into(), document_ref.into()],
            ))
            .await
            .unwrap();
    }
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_facts (fact_id, chart_id, revision, owner_id, fact_kind, fact_key, value_type, status, value) VALUES ('soft-delete-fact', 'soft-delete-chart', 1, ?, 'observed', 'synthetic.fact', 'text', 'observed', '\"private\"')",
            vec![owner.id.into()],
        ))
        .await
        .unwrap();
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_fact_evidence (evidence_id, fact_id, owner_id, document_ref, raw_redacted) VALUES ('soft-delete-evidence', 'soft-delete-fact', ?, 'soft-delete-source', 'private evidence')",
            vec![owner.id.into()],
        ))
        .await
        .unwrap();
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_reviews (review_id, chart_id, revision, owner_id, status) VALUES ('soft-delete-review', 'soft-delete-chart', 1, ?, 'pending')",
            vec![owner.id.into()],
        ))
        .await
        .unwrap();
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_consent_events (consent_event_id, chart_id, revision, owner_id, consent_kind, granted, consent_version) VALUES ('soft-delete-consent', 'soft-delete-chart', 1, ?, 'use_for_matching', true, 1)",
            vec![owner.id.into()],
        ))
        .await
        .unwrap();
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_pair_evaluations (evaluation_id, owner_id, chart_a_id, chart_a_revision, chart_b_id, chart_b_revision, system, rule_version, direction, evaluation, expires_at) VALUES ('soft-delete-evaluation', ?, 'soft-delete-chart', 1, 'soft-delete-chart', 2, 'synthetic', '1', 'mutual', '{}', '2999-01-01T00:00:00Z')",
            vec![owner.id.into()],
        ))
        .await
        .unwrap();
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO chart_interpretations (interpretation_id, chart_id, revision, system, rule_version, interpretation, expires_at) VALUES ('soft-delete-interpretation', 'soft-delete-chart', 1, 'synthetic', '1', '{}', '2999-01-01T00:00:00Z')",
            vec![],
        ))
        .await
        .unwrap();

    let deleted_at = chrono::Utc::now() + chrono::Duration::days(1);
    assert!(!store
        .soft_delete_chart_source_document(other_owner.id, "soft-delete-source", deleted_at)
        .await
        .unwrap());
    assert!(store
        .soft_delete_chart_source_document(owner.id, "soft-delete-source", deleted_at)
        .await
        .unwrap());
    assert!(!store
        .soft_delete_chart_source_document(owner.id, "soft-delete-source", deleted_at)
        .await
        .unwrap());

    let tombstone = store
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT document_ref, kind, media_type, input_hash, retention_policy, metadata, deleted_at, expires_at FROM chart_source_documents WHERE document_ref LIKE 'deleted:%'",
            vec![],
        ))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        tombstone
            .try_get::<Option<String>>("", "media_type")
            .unwrap(),
        None
    );
    assert_eq!(tombstone.try_get::<String>("", "kind").unwrap(), "manual");
    assert_ne!(
        tombstone.try_get::<String>("", "document_ref").unwrap(),
        "soft-delete-source"
    );
    assert_eq!(
        tombstone
            .try_get::<Option<String>>("", "input_hash")
            .unwrap(),
        None
    );
    assert_eq!(
        tombstone
            .try_get::<Option<String>>("", "retention_policy")
            .unwrap(),
        None
    );
    assert_eq!(tombstone.try_get::<String>("", "metadata").unwrap(), "{}");
    assert!(tombstone
        .try_get::<Option<String>>("", "deleted_at")
        .unwrap()
        .is_some());
    assert!(tombstone
        .try_get::<Option<String>>("", "expires_at")
        .unwrap()
        .is_some());
    assert_eq!(chart_count(&store, "chart_revisions").await, 1);
    assert_eq!(chart_count(&store, "chart_facts").await, 0);
    assert_eq!(chart_count(&store, "chart_fact_evidence").await, 0);
    assert_eq!(chart_count(&store, "chart_reviews").await, 0);
    assert_eq!(chart_count(&store, "chart_consent_events").await, 0);
    assert_eq!(chart_count(&store, "chart_pair_evaluations").await, 0);
    assert_eq!(chart_count(&store, "chart_interpretations").await, 0);
    assert_eq!(chart_count(&store, "charts").await, 2);

    let early_cleanup = store
        .cleanup_expired_chart_data(chrono::Utc::now(), 1)
        .await
        .unwrap();
    assert_eq!(early_cleanup.source_documents, 0);
    assert_eq!(chart_count(&store, "chart_source_documents").await, 2);

    let cleanup = store
        .cleanup_expired_chart_data(deleted_at + chrono::Duration::seconds(1), 1)
        .await
        .unwrap();
    assert_eq!(cleanup.source_documents, 1);
    assert_eq!(chart_count(&store, "chart_source_documents").await, 1);
    assert_eq!(chart_count(&store, "charts").await, 2);
    assert_eq!(chart_count(&store, "chart_revisions").await, 1);
}
