//! Composition root is the only place choosing concrete adapters for ports.
//!
//! Wires PostgreSQL store pool, Redis client/pool, Kafka producer/consumer,
//! and application services, and hosts the Outbox Relay background worker.

use crate::{
    application::{
        ports::{EventBusPort, OtpPort, QueryCachePort, RateLimiterPort, RealtimeFanoutPort},
        services::Services,
    },
    domain::{entities::OutboxEvent, error::DomainError},
    infrastructure::{
        adapters::{ArgonPasswords, ProviderMatcher, RedisAdapter},
        store::Store,
    },
    presentation,
};
use async_trait::async_trait;
use rdkafka::{
    config::ClientConfig,
    consumer::{Consumer, StreamConsumer},
    producer::{FutureProducer, FutureRecord},
};
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

/// Map domain outbox event types to their authoritative Kafka topics.
pub fn map_event_to_kafka_topic(event_type: &str) -> &'static str {
    match event_type {
        "interest.created" | "interest" => "interest.created",
        "match.accepted" | "accepted" | "match" => "match.accepted",
        "message.sent" | "message" => "message.sent",
        _ => "outbox.events",
    }
}

/// Kafka Event Bus producer adapter satisfying `EventBusPort`.
#[derive(Clone)]
pub struct KafkaEventBus {
    producer: Option<FutureProducer>,
    /// When true, a configured-but-unavailable broker fails events instead of silently dropping them.
    required: bool,
}

impl KafkaEventBus {
    pub fn new(brokers: Option<&str>) -> Self {
        Self::with_requirement(brokers, false)
    }

    pub fn with_requirement(brokers: Option<&str>, required: bool) -> Self {
        let brokers_configured = brokers.is_some_and(|b| !b.trim().is_empty());
        let producer = brokers.and_then(|b| {
            let b = b.trim();
            if b.is_empty() {
                None
            } else {
                match ClientConfig::new()
                    .set("bootstrap.servers", b)
                    .set("message.timeout.ms", "5000")
                    .set("queue.buffering.max.ms", "20")
                    .create::<FutureProducer>()
                {
                    Ok(p) => {
                        tracing::info!(brokers = %b, "Kafka producer connected");
                        Some(p)
                    }
                    Err(e) => {
                        tracing::warn!(brokers = %b, error = %e, "Kafka producer init failed; falling back to offline simulation");
                        None
                    }
                }
            }
        });
        Self {
            producer,
            required: required && brokers_configured,
        }
    }

    pub fn from_env() -> Self {
        let brokers = std::env::var("KAFKA_BROKERS")
            .or_else(|_| std::env::var("KAFKA_BOOTSTRAP_SERVERS"))
            .ok();
        let required = std::env::var("KAFKA_REQUIRED").as_deref() == Ok("true");
        Self::with_requirement(brokers.as_deref(), required)
    }

    pub fn is_connected(&self) -> bool {
        self.producer.is_some()
    }
}

#[async_trait]
impl EventBusPort for KafkaEventBus {
    async fn publish(&self, topic: &str, key: &str, payload: &[u8]) -> Result<(), DomainError> {
        if let Some(producer) = &self.producer {
            let record = FutureRecord::to(topic).key(key).payload(payload);
            producer
                .send(record, Duration::from_secs(5))
                .await
                .map_err(|(e, _)| DomainError::internal(format!("Kafka send error: {e}")))?;
            tracing::info!(
                topic,
                key,
                bytes = payload.len(),
                "Published domain event to Kafka"
            );
            Ok(())
        } else if self.required {
            Err(DomainError::Unavailable(
                "Kafka is required but the producer is unavailable".into(),
            ))
        } else {
            tracing::debug!(
                topic,
                key,
                bytes = payload.len(),
                "Kafka publication simulated (offline/demo mode)"
            );
            Ok(())
        }
    }
}

/// Factory for Kafka StreamConsumer.
pub fn create_kafka_consumer(
    brokers: &str,
    group_id: &str,
    topics: &[&str],
) -> Result<StreamConsumer, rdkafka::error::KafkaError> {
    let consumer: StreamConsumer = ClientConfig::new()
        .set("group.id", group_id)
        .set("bootstrap.servers", brokers)
        .set("enable.partition.eof", "false")
        .set("session.timeout.ms", "6000")
        .set("enable.auto.commit", "true")
        .set("auto.offset.reset", "earliest")
        .create()?;
    consumer.subscribe(topics)?;
    Ok(consumer)
}

/// Redis Pub/Sub adapter satisfying `RealtimeFanoutPort`.
#[derive(Clone)]
pub struct RedisFanout {
    client: Option<redis::Client>,
}

impl RedisFanout {
    pub fn new(url: Option<&str>) -> Self {
        let client = url.and_then(|u| {
            let u = u.trim();
            if u.is_empty() {
                None
            } else {
                match redis::Client::open(u) {
                    Ok(c) => {
                        tracing::info!(url = %u, "Redis fanout client connected");
                        Some(c)
                    }
                    Err(e) => {
                        tracing::warn!(url = %u, error = %e, "Redis client connection failed; falling back to offline simulation");
                        None
                    }
                }
            }
        });
        Self { client }
    }

    pub fn from_env() -> Self {
        let url = std::env::var("REDIS_URL").ok();
        Self::new(url.as_deref())
    }

    pub fn is_connected(&self) -> bool {
        self.client.is_some()
    }
}

#[async_trait]
impl RealtimeFanoutPort for RedisFanout {
    async fn fanout(&self, channel: &str, message: &str) -> Result<(), DomainError> {
        if let Some(client) = &self.client {
            match client.get_multiplexed_async_connection().await {
                Ok(mut conn) => {
                    let cmd_res: Result<(), redis::RedisError> = redis::cmd("PUBLISH")
                        .arg(channel)
                        .arg(message)
                        .query_async(&mut conn)
                        .await;
                    match cmd_res {
                        Ok(_) => {
                            tracing::debug!(channel, "Redis pub/sub message fanned out");
                            Ok(())
                        }
                        Err(e) => {
                            tracing::warn!(channel, error = %e, "Redis PUBLISH command failed");
                            Err(DomainError::internal(format!("Redis PUBLISH failed: {e}")))
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "Redis connection acquisition failed");
                    Err(DomainError::internal(format!(
                        "Redis connection failed: {e}"
                    )))
                }
            }
        } else {
            tracing::debug!(channel, "Redis fanout simulated (offline/demo mode)");
            Ok(())
        }
    }
}

/// Outbox Relay Handle allowing clean cancellation and graceful shutdown.
pub struct OutboxRelayHandle {
    shutdown_tx: watch::Sender<bool>,
    worker_handle: tokio::task::JoinHandle<()>,
}

impl OutboxRelayHandle {
    /// Signal the outbox relay background loop to cancel.
    pub fn cancel(&self) {
        let _ = self.shutdown_tx.send(true);
    }

    /// Signal shutdown and wait for the relay worker task to complete.
    pub async fn shutdown(self) {
        let _ = self.shutdown_tx.send(true);
        let _ = self.worker_handle.await;
    }
}

/// Parses an outbox database row into an `OutboxEvent`.
fn parse_outbox_row(row: &sea_orm::QueryResult) -> Result<OutboxEvent, sea_orm::DbErr> {
    let id = match row.try_get::<uuid::Uuid>("", "id") {
        Ok(u) => u,
        Err(_) => {
            let s: String = row.try_get("", "id")?;
            uuid::Uuid::parse_str(&s).map_err(|e| sea_orm::DbErr::Custom(e.to_string()))?
        }
    };
    let aggregate_type: String = row.try_get("", "aggregate_type")?;
    let aggregate_id = match row.try_get::<uuid::Uuid>("", "aggregate_id") {
        Ok(u) => u,
        Err(_) => {
            let s: String = row.try_get("", "aggregate_id")?;
            uuid::Uuid::parse_str(&s).map_err(|e| sea_orm::DbErr::Custom(e.to_string()))?
        }
    };
    let event_type: String = row.try_get("", "event_type")?;
    let payload: serde_json::Value = match row.try_get::<serde_json::Value>("", "payload") {
        Ok(v) => v,
        Err(_) => {
            let s: String = row.try_get("", "payload")?;
            serde_json::from_str(&s).unwrap_or(serde_json::Value::String(s))
        }
    };
    let created_at = match row.try_get::<chrono::DateTime<chrono::Utc>>("", "created_at") {
        Ok(dt) => dt,
        Err(_) => {
            let s: Result<String, _> = row.try_get("", "created_at");
            match s {
                Ok(ts) => chrono::DateTime::parse_from_rfc3339(&ts)
                    .map(|d| d.with_timezone(&chrono::Utc))
                    .unwrap_or_else(|_| chrono::Utc::now()),
                Err(_) => chrono::Utc::now(),
            }
        }
    };
    let processed_at = row
        .try_get::<Option<chrono::DateTime<chrono::Utc>>>("", "processed_at")
        .unwrap_or(None);

    Ok(OutboxEvent {
        id,
        aggregate_type,
        aggregate_id,
        event_type,
        payload,
        created_at,
        processed_at,
    })
}

/// Polls pending unpublished outbox events from the database.
pub async fn poll_unprocessed_outbox_events(
    db: &DatabaseConnection,
    limit: usize,
) -> Result<Vec<OutboxEvent>, sea_orm::DbErr> {
    let backend = db.get_database_backend();
    // SKIP LOCKED lets multiple relay replicas poll concurrently without duplicate delivery.
    let lock = if backend == sea_orm::DatabaseBackend::Postgres {
        " FOR UPDATE SKIP LOCKED"
    } else {
        ""
    };
    let sql = format!(
        "SELECT id, aggregate_type, aggregate_id, event_type, payload, created_at, processed_at \
         FROM outbox_events \
         WHERE processed_at IS NULL \
         ORDER BY created_at ASC \
         LIMIT $1{lock}"
    );
    let stmt = Statement::from_sql_and_values(backend, sql, vec![(limit as u64).into()]);
    let rows = db.query_all(stmt).await?;
    let mut events = Vec::new();
    for row in rows {
        if let Ok(event) = parse_outbox_row(&row) {
            events.push(event);
        }
    }
    Ok(events)
}

/// Marks an outbox event as processed in the database.
pub async fn mark_outbox_event_processed(
    db: &DatabaseConnection,
    id: uuid::Uuid,
) -> Result<(), sea_orm::DbErr> {
    let backend = db.get_database_backend();
    let sql = match backend {
        sea_orm::DatabaseBackend::Postgres => {
            "UPDATE outbox_events SET processed_at = NOW() WHERE id = $1"
        }
        _ => "UPDATE outbox_events SET processed_at = CURRENT_TIMESTAMP WHERE id = $1",
    };
    db.execute(Statement::from_sql_and_values(
        backend,
        sql,
        vec![id.into()],
    ))
    .await?;
    Ok(())
}

/// Publishes a single outbox event to Kafka, marks it processed, and triggers Redis fanout.
pub async fn process_single_outbox_event(
    db: &DatabaseConnection,
    event: &OutboxEvent,
    event_bus: &dyn EventBusPort,
    fanout: &dyn RealtimeFanoutPort,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let topic = map_event_to_kafka_topic(&event.event_type);
    let key = event.aggregate_id.to_string();
    let payload_bytes = match serde_json::to_vec(&event.payload) {
        Ok(b) => b,
        Err(_) => event.payload.to_string().into_bytes(),
    };

    // 1. Publish event to Kafka
    event_bus
        .publish(topic, &key, &payload_bytes)
        .await
        .map_err(|e| format!("Kafka publication failed: {e}"))?;

    // 2. Mark event as processed in the outbox store
    mark_outbox_event_processed(db, event.id)
        .await
        .map_err(|e| format!("Marking outbox event processed failed: {e}"))?;

    // 3. Trigger Redis Pub/Sub fanout for realtime WebSocket delivery
    let message_str = match serde_json::to_string(&event.payload) {
        Ok(s) => s,
        Err(_) => event.payload.to_string(),
    };

    // Target recipient user channels if identifiable
    if let Some(recipient_id) = event.payload.get("recipient_id").and_then(|v| v.as_str()) {
        let channel = format!("user:{}", recipient_id);
        let _ = fanout.fanout(&channel, &message_str).await;
    }
    if let Some(user_id) = event.payload.get("user_id").and_then(|v| v.as_str()) {
        let channel = format!("user:{}", user_id);
        let _ = fanout.fanout(&channel, &message_str).await;
    }

    // Also broadcast to event-type channel and generic channel
    let _ = fanout
        .fanout(&format!("events:{}", event.event_type), &message_str)
        .await;
    let _ = fanout.fanout("events", &message_str).await;

    tracing::info!(
        event_id = %event.id,
        event_type = %event.event_type,
        topic,
        "Outbox event successfully published to Kafka and fanned out"
    );

    Ok(())
}

/// Asynchronous loop polling unpublished outbox events with backoff and cancellation.
pub async fn run_outbox_relay_loop(
    store: Store,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
    mut shutdown_rx: watch::Receiver<bool>,
    poll_interval: Duration,
) {
    let mut backoff = poll_interval;
    let max_backoff = Duration::from_secs(10);
    let mut failures: std::collections::HashMap<uuid::Uuid, (u32, std::time::Instant)> =
        std::collections::HashMap::new();
    const MAX_EVENT_ATTEMPTS: u32 = 10;

    tracing::info!("Outbox Relay background worker started");

    loop {
        tokio::select! {
            _ = tokio::time::sleep(backoff) => {},
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    tracing::info!("Outbox Relay shutting down gracefully");
                    break;
                }
            }
        }

        if *shutdown_rx.borrow() {
            tracing::info!("Outbox Relay received shutdown signal; stopping");
            break;
        }

        match poll_unprocessed_outbox_events(&store.db, 50).await {
            Ok(events) => {
                if events.is_empty() {
                    backoff = poll_interval;
                } else {
                    tracing::debug!(
                        count = events.len(),
                        "Polling found unprocessed outbox events"
                    );
                    let mut any_failure = false;
                    for event in events {
                        if *shutdown_rx.borrow() {
                            tracing::info!("Outbox Relay shutting down mid-batch");
                            return;
                        }
                        // Poison-event backoff: one failing event must not starve the queue.
                        if let Some((attempts, next_at)) = failures.get(&event.id) {
                            if std::time::Instant::now() < *next_at {
                                any_failure = true;
                                continue;
                            }
                            if *attempts >= MAX_EVENT_ATTEMPTS {
                                tracing::error!(
                                    event_id = %event.id,
                                    attempts = *attempts,
                                    "Outbox event exceeded retry budget; needs operator attention"
                                );
                                any_failure = true;
                                continue;
                            }
                        }
                        if let Err(err) = process_single_outbox_event(
                            &store.db,
                            &event,
                            event_bus.as_ref(),
                            fanout.as_ref(),
                        )
                        .await
                        {
                            let attempts = failures
                                .get(&event.id)
                                .map(|(count, _)| count + 1)
                                .unwrap_or(1);
                            let delay = Duration::from_secs((1u64 << attempts.min(6)).min(300));
                            failures
                                .insert(event.id, (attempts, std::time::Instant::now() + delay));
                            tracing::warn!(event_id = %event.id, attempts, error = %err, "Transient error processing outbox event; retrying later");
                            any_failure = true;
                            continue;
                        }
                        failures.remove(&event.id);
                    }
                    if any_failure {
                        backoff = std::cmp::min(backoff * 2, max_backoff);
                    } else {
                        backoff = poll_interval;
                    }
                }
            }
            Err(e) => {
                tracing::debug!(error = %e, "Outbox events polling blip; applying backoff");
                backoff = std::cmp::min(backoff * 2, max_backoff);
            }
        }
    }
}

/// Spawns the Outbox Relay background worker on tokio runtime.
pub fn spawn_outbox_relay(
    store: Store,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
    poll_interval: Duration,
) -> OutboxRelayHandle {
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let worker_handle = tokio::spawn(run_outbox_relay_loop(
        store,
        event_bus,
        fanout,
        shutdown_rx,
        poll_interval,
    ));
    OutboxRelayHandle {
        shutdown_tx,
        worker_handle,
    }
}

/// Constructs the full application router with all custom components and spawns Outbox Relay.
pub fn app_with_all_components(
    store: Store,
    otp: Option<Arc<dyn OtpPort>>,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
) -> (axum::Router, OutboxRelayHandle) {
    app_with_integrations(store, otp, event_bus, fanout, None, None)
}

/// Full composition including shared cache and distributed rate limiting ports.
pub fn app_with_integrations(
    store: Store,
    otp: Option<Arc<dyn OtpPort>>,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
    query_cache: Option<Arc<dyn QueryCachePort>>,
    rate_limiter: Option<Arc<dyn RateLimiterPort>>,
) -> (axum::Router, OutboxRelayHandle) {
    app_with_storage(
        store,
        otp,
        event_bus,
        fanout,
        query_cache,
        rate_limiter,
        Arc::new(crate::infrastructure::storage::SandboxStorage::with_base(
            crate::infrastructure::storage::sandbox_base_url(),
        )),
    )
}

fn app_with_storage(
    store: Store,
    otp: Option<Arc<dyn OtpPort>>,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
    query_cache: Option<Arc<dyn QueryCachePort>>,
    rate_limiter: Option<Arc<dyn RateLimiterPort>>,
    storage: Arc<dyn crate::application::ports::StoragePort>,
) -> (axum::Router, OutboxRelayHandle) {
    let relay_handle = spawn_outbox_relay(
        store.clone(),
        event_bus.clone(),
        fanout.clone(),
        Duration::from_millis(500),
    );

    let mut services = Services::new(
        Arc::new(store.clone()),
        Arc::new(ProviderMatcher {
            store: store.clone(),
        }),
        Arc::new(ArgonPasswords),
    )
    .with_storage(storage)
    .with_media(Arc::new(store.clone()))
    .with_media_queue(Arc::new(
        crate::infrastructure::media_worker::DurableMediaQueue,
    ))
    .with_media_transform(Arc::new(
        crate::infrastructure::image_pipeline::ImageTransformAdapter,
    ))
    .with_media_limits(crate::domain::media::MediaLimits::from_env())
    .with_event_bus(event_bus)
    .with_realtime(fanout);

    if let Some(cache) = query_cache {
        services = services.with_query_cache(cache);
    }
    if let Some(limiter) = rate_limiter {
        services = services.with_rate_limiter(limiter);
    }

    match crate::infrastructure::persona::ProviderPersonaAI::from_env() {
        Ok(ai) => {
            services = services.with_persona(Arc::new(
                crate::application::services::persona::PersonaServices {
                    repository: Arc::new(store.clone()),
                    ai: Arc::new(ai),
                    index: Arc::new(crate::infrastructure::persona::PersonaStore::new(
                        store.clone(),
                    )),
                    history: Arc::new(store.clone()),
                },
            ));
        }
        Err(error) => tracing::warn!(error=%error, "Two-prompt provider is not configured"),
    }

    if let Some(o) = otp {
        services = services.with_otp(o);
    }

    (presentation::http::router(services), relay_handle)
}

/// Constructs the full application router with custom components and spawns Outbox Relay.
pub fn app_with_components(
    store: Store,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
) -> (axum::Router, OutboxRelayHandle) {
    let otp = Arc::new(RedisAdapter::in_memory());
    app_with_all_components(store, Some(otp), event_bus, fanout)
}

/// Builds the application router with explicit configuration options.
/// Requires a live Redis connection to honor `redis_url`; use this from async contexts.
pub async fn build_app(
    store: Store,
    redis_url: Option<&str>,
    kafka_brokers: Option<&str>,
) -> (axum::Router, OutboxRelayHandle) {
    let kafka = Arc::new(KafkaEventBus::new(kafka_brokers));
    let redis_adapter = Arc::new(match redis_url {
        Some(url) if !url.trim().is_empty() => RedisAdapter::connect_or_in_memory(url).await,
        _ => RedisAdapter::in_memory(),
    });
    app_with_storage(
        store,
        Some(redis_adapter.clone()),
        kafka,
        redis_adapter.clone(),
        Some(redis_adapter.clone()),
        Some(redis_adapter),
        crate::infrastructure::storage::storage_from_env().await,
    )
}

/// Asynchronous builder for application router with live Redis connection when available.
pub async fn build_app_async(
    store: Store,
    redis_url: Option<&str>,
    kafka_brokers: Option<&str>,
) -> (axum::Router, OutboxRelayHandle) {
    build_app(store, redis_url, kafka_brokers).await
}

/// Standard composition root entry point for `hastag-api`.
/// Wires PostgreSQL/SQLite store, Redis (OTP, rate limits, caches, fanout), Kafka producer,
/// and spawns the Outbox Relay worker.
pub async fn app(store: Store) -> axum::Router {
    let kafka = Arc::new(KafkaEventBus::from_env());
    let redis_url = std::env::var("REDIS_URL").ok();
    let redis_adapter = Arc::new(match redis_url.as_deref() {
        Some(url) if !url.trim().is_empty() => RedisAdapter::connect_or_in_memory(url).await,
        _ => RedisAdapter::in_memory(),
    });
    let (router, _relay) = app_with_storage(
        store,
        Some(redis_adapter.clone()),
        kafka,
        redis_adapter.clone(),
        Some(redis_adapter.clone()),
        Some(redis_adapter),
        crate::infrastructure::storage::storage_from_env().await,
    );
    router
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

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
    async fn test_app_starts_with_outbox_relay() {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        let (router, relay) = build_app(store, None, None).await;
        let _ = router;
        tokio::time::sleep(Duration::from_millis(50)).await;
        relay.shutdown().await;
    }
}
