use super::*;
use crate::domain::media::MediaAsset;

fn asset(profile: &str, id: &str, position: i32) -> MediaAsset {
    MediaAsset::new_pending(
        id.to_owned(),
        profile,
        format!("uploads/{profile}/{id}/original"),
        "image/jpeg",
        4096,
        position,
    )
}

async fn store() -> Store {
    Store::connect("sqlite::memory:").await.unwrap()
}

#[tokio::test]
async fn processing_claim_survives_queue_restart_and_prevents_double_claim() {
    let store = store().await;
    store.insert_asset(&asset("u1", "work", 0)).await.unwrap();
    store
        .mark_processing("work", InputFormat::Jpeg, 100)
        .await
        .unwrap();
    assert_eq!(
        store.claim_processing().await.unwrap().as_deref(),
        Some("work")
    );
    assert!(store.clone().claim_processing().await.unwrap().is_none());
    let backend = store.db.get_database_backend();
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "UPDATE media_assets SET updated_at = ? WHERE id = 'work'",
            vec![(Utc::now() - chrono::Duration::minutes(3)).into()],
        ))
        .await
        .unwrap();
    assert_eq!(
        store.clone().claim_processing().await.unwrap().as_deref(),
        Some("work")
    );
}

#[tokio::test]
async fn inserts_reads_and_orders_by_position() {
    let store = store().await;
    store.insert_asset(&asset("u1", "m2", 1)).await.unwrap();
    store.insert_asset(&asset("u1", "m1", 0)).await.unwrap();
    let active = store.list_active_assets("u1").await.unwrap();
    assert_eq!(
        active.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        vec!["m1", "m2"]
    );
    assert_eq!(active[0].status, MediaStatus::Pending);
    assert_eq!(active[0].declared_bytes, 4096);
    assert_eq!(active[0].attempts, 0);
    assert_eq!(
        store.get_asset("m1").await.unwrap().unwrap().profile_id,
        "u1"
    );
    assert!(store.get_asset("nope").await.unwrap().is_none());
    assert!(store.list_active_assets("u2").await.unwrap().is_empty());
}

#[tokio::test]
async fn status_transitions_round_trip_metadata() {
    let store = store().await;
    store.insert_asset(&asset("u1", "m1", 0)).await.unwrap();
    store
        .mark_processing("m1", InputFormat::Jpeg, 8123)
        .await
        .unwrap();
    let processing = store.get_asset("m1").await.unwrap().unwrap();
    assert_eq!(processing.status, MediaStatus::Processing);
    assert_eq!(processing.format, Some(InputFormat::Jpeg));
    assert_eq!(processing.actual_bytes, Some(8123));

    let variants = vec![MediaVariant {
        size: "thumb".into(),
        width: 400,
        height: 300,
        bytes: 20_000,
        url: "https://cdn.test/public/u1/m1/thumb.jpeg".into(),
    }];
    store.mark_ready("m1", 1600, 1200, &variants).await.unwrap();
    let ready = store.get_asset("m1").await.unwrap().unwrap();
    assert_eq!(ready.status, MediaStatus::Ready);
    assert_eq!(ready.width, Some(1600));
    assert_eq!(ready.height, Some(1200));
    assert_eq!(ready.variants, variants);
    assert!(ready.processed_at.is_some());

    store.insert_asset(&asset("u1", "m2", 1)).await.unwrap();
    store.mark_failed("m2", "decode failed").await.unwrap();
    let failed = store.get_asset("m2").await.unwrap().unwrap();
    assert_eq!(failed.status, MediaStatus::Failed);
    assert_eq!(failed.error.as_deref(), Some("decode failed"));
    assert_eq!(store.list_active_assets("u1").await.unwrap().len(), 1);
    assert_eq!(store.list_assets("u1").await.unwrap().len(), 2);
}

#[tokio::test]
async fn attempts_counter_increments() {
    let store = store().await;
    store.insert_asset(&asset("u1", "m1", 0)).await.unwrap();
    assert_eq!(store.record_attempt("m1").await.unwrap(), 1);
    assert_eq!(store.record_attempt("m1").await.unwrap(), 2);
    assert_eq!(store.get_asset("m1").await.unwrap().unwrap().attempts, 2);
    assert!(store.record_attempt("missing").await.is_err());
}

#[tokio::test]
async fn positions_are_replaced_and_delete_is_owner_scoped() {
    let store = store().await;
    for index in 0..3 {
        store
            .insert_asset(&asset("u1", &format!("m{index}"), index))
            .await
            .unwrap();
    }
    store
        .set_positions(&["m2".into(), "m0".into(), "m1".into()])
        .await
        .unwrap();
    let ordered = store.list_active_assets("u1").await.unwrap();
    assert_eq!(
        ordered.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        vec!["m2", "m0", "m1"]
    );
    assert_eq!(
        ordered.iter().map(|a| a.position).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );

    assert!(
        !store.soft_delete("m0", "u2").await.unwrap(),
        "another profile cannot delete this asset"
    );
    assert!(store.soft_delete("m0", "u1").await.unwrap());
    assert!(!store.soft_delete("m0", "u1").await.unwrap());
    let deleted = store.get_asset("m0").await.unwrap().unwrap();
    assert_eq!(deleted.status, MediaStatus::Deleted);
    assert_eq!(deleted.position, -1);
    assert_eq!(store.list_active_assets("u1").await.unwrap().len(), 2);
    assert!(!store
        .list_assets("u1")
        .await
        .unwrap()
        .iter()
        .any(|a| a.id == "m0"));
}

#[tokio::test]
async fn stale_pending_sweep_only_returns_expired_rows() {
    let store = store().await;
    let mut expired = asset("u1", "old", 0);
    expired.created_at = Utc::now() - chrono::Duration::hours(2);
    store.insert_asset(&expired).await.unwrap();
    store.insert_asset(&asset("u1", "fresh", 1)).await.unwrap();
    let mut ready = asset("u2", "ready", 0);
    ready.status = MediaStatus::Ready;
    store.insert_asset(&ready).await.unwrap();

    let stale = store
        .list_stale_pending(Utc::now() - chrono::Duration::hours(1))
        .await
        .unwrap();
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].id, "old");
    assert!(store
        .list_stale_pending(Utc::now() + chrono::Duration::hours(1))
        .await
        .unwrap()
        .iter()
        .any(|a| a.id == "fresh"));
}

#[tokio::test]
async fn unreadable_variant_json_degrades_to_empty() {
    assert!(read_variants("not json").is_empty());
    assert_eq!(read_variants("[]").len(), 0);
    let json = serde_json::to_string(&vec![MediaVariant {
        size: "card".into(),
        width: 1,
        height: 2,
        bytes: 3,
        url: "u".into(),
    }])
    .unwrap();
    assert_eq!(read_variants(&json).len(), 1);
}
