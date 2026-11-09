use super::*;
use sea_orm::{ConnectionTrait, Statement};
use tokio::sync::watch;
use uuid::Uuid;

struct CountingFanout(std::sync::atomic::AtomicUsize);

#[async_trait::async_trait]
impl crate::application::ports::RealtimeFanoutPort for CountingFanout {
    async fn fanout(
        &self,
        _channel: &str,
        _message: &str,
    ) -> Result<(), crate::domain::error::DomainError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test]
async fn closed_shutdown_channel_exits_without_a_busy_loop() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let (sender, receiver) = watch::channel(false);
    drop(sender);
    tokio::time::timeout(
        Duration::from_millis(200),
        run_outbox_relay_loop(
            store,
            Arc::new(KafkaEventBus::new(None)),
            Arc::new(RedisFanout::new(None)),
            receiver,
            Duration::from_secs(60),
        ),
    )
    .await
    .expect("closed cancellation channel must stop the worker immediately");
}

#[tokio::test]
async fn application_router_keeps_outbox_relay_alive() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let event = crate::domain::entities::OutboxEvent::new(
        "test",
        Uuid::new_v4(),
        "test.created",
        serde_json::json!({}),
    );
    use crate::application::ports::OutboxStorePort;
    store.enqueue_outbox_event(&event).await.unwrap();
    let router = app(store.clone()).await;
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if poll_unprocessed_outbox_events(&store.db, 10)
                .await
                .unwrap()
                .is_empty()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("the router must retain its running relay");
    drop(router);
}

#[test]
fn test_map_event_to_kafka_topic() {
    assert_eq!(
        map_event_to_kafka_topic("interest.created"),
        "interest.created"
    );
    assert_eq!(map_event_to_kafka_topic("interest"), "interest.created");
    assert_eq!(map_event_to_kafka_topic("match.accepted"), "match.accepted");
    assert_eq!(map_event_to_kafka_topic("accepted"), "match.accepted");
    assert_eq!(map_event_to_kafka_topic("match"), "match.accepted");
    assert_eq!(map_event_to_kafka_topic("message.sent"), "message.sent");
    assert_eq!(map_event_to_kafka_topic("message"), "message.sent");
    assert_eq!(map_event_to_kafka_topic("unknown.event"), "outbox.events");
}

#[tokio::test]
async fn test_mock_kafka_and_redis_adapters() {
    let kafka = KafkaEventBus::new(None);
    assert!(!kafka.is_connected());
    assert!(kafka
        .publish("test.topic", "key1", b"payload")
        .await
        .is_ok());

    let redis = RedisFanout::new(None);
    assert!(!redis.is_connected());
    assert!(redis
        .fanout("user:123", "{\"hello\":\"world\"}")
        .await
        .is_ok());
}

#[tokio::test]
async fn test_outbox_relay_cancellation() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let kafka = Arc::new(KafkaEventBus::new(None));
    let redis = Arc::new(RedisFanout::new(None));

    let handle = spawn_outbox_relay(store, kafka, redis, Duration::from_millis(50));

    tokio::time::sleep(Duration::from_millis(100)).await;
    handle.shutdown().await;
}

#[tokio::test]
async fn test_process_single_outbox_event() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let event_id = Uuid::new_v4();
    let aggregate_id = Uuid::new_v4();

    // Insert with bound UUID parameters so SQLite stores the same BLOB representation
    // SeaORM uses for entity inserts; a quoted text literal would not match the UPDATE.
    let backend = store.db.get_database_backend();
    store
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO outbox_events \
                 (id, aggregate_type, aggregate_id, event_type, payload, created_at) \
                 VALUES ($1, $2, $3, $4, $5, CURRENT_TIMESTAMP)",
            vec![
                event_id.into(),
                "interest".into(),
                aggregate_id.into(),
                "interest.created".into(),
                serde_json::json!({ "recipient_id": "user_99" }).into(),
            ],
        ))
        .await
        .unwrap();

    // Poll it
    let events = poll_unprocessed_outbox_events(&store.db, 10).await.unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].id, event_id);
    assert_eq!(events[0].event_type, "interest.created");
    assert!(events[0].processed_at.is_none());

    // Process it
    let kafka = KafkaEventBus::new(None);
    let redis = RedisFanout::new(None);
    process_single_outbox_event(&store.db, &events[0], &kafka, &redis)
        .await
        .unwrap();

    // Verify it is now processed
    let pending = poll_unprocessed_outbox_events(&store.db, 10).await.unwrap();
    assert!(pending.is_empty());
}

#[tokio::test]
async fn direct_realtime_success_skips_duplicate_outbox_fanout() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let event = crate::domain::entities::OutboxEvent::new(
        "message",
        Uuid::new_v4(),
        "message.sent",
        serde_json::json!({
            "sender_id": Uuid::new_v4().to_string(),
            "recipient_id": Uuid::new_v4().to_string(),
            "realtime_delivered": true,
        }),
    );
    use crate::application::ports::OutboxStorePort;
    store.enqueue_outbox_event(&event).await.unwrap();
    let event = poll_unprocessed_outbox_events(&store.db, 1)
        .await
        .unwrap()
        .pop()
        .unwrap();
    let fanout = CountingFanout(std::sync::atomic::AtomicUsize::new(0));
    process_single_outbox_event(&store.db, &event, &KafkaEventBus::new(None), &fanout)
        .await
        .unwrap();
    assert_eq!(fanout.0.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert!(poll_unprocessed_outbox_events(&store.db, 1)
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn test_app_starts_with_outbox_relay() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let (router, relay) = build_app(store, None, None).await;
    let _ = router;
    tokio::time::sleep(Duration::from_millis(50)).await;
    relay.shutdown().await;
}

#[test]
fn test_kafka_producer_and_consumer_production_configs() {
    let prod_cfg = build_producer_client_config("localhost:9092");
    assert_eq!(prod_cfg.get("enable.idempotence"), Some("true"));
    assert_eq!(prod_cfg.get("acks"), Some("all"));
    assert_eq!(
        prod_cfg.get("max.in.flight.requests.per.connection"),
        Some("5")
    );
    assert_eq!(prod_cfg.get("compression.type"), Some("lz4"));

    let cons_cfg = build_consumer_client_config("localhost:9092", "hastag-group");
    assert_eq!(cons_cfg.get("group.id"), Some("hastag-group"));
    assert_eq!(cons_cfg.get("enable.auto.commit"), Some("true"));
    assert_eq!(cons_cfg.get("enable.auto.offset.store"), Some("false"));
    assert_eq!(cons_cfg.get("auto.offset.reset"), Some("earliest"));
}

#[tokio::test]
async fn test_kafka_publish_with_headers_and_flush_in_offline_mode() {
    let kafka = KafkaEventBus::new(None);
    let headers = [("event_id", "evt-123"), ("event_type", "interest.created")];
    assert!(kafka
        .publish_with_headers("interest.created", "agg-1", b"{}", &headers)
        .await
        .is_ok());
    assert!(kafka.flush().await.is_ok());
}
