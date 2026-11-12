//! Kafka event bus and Redis pub/sub fanout adapters.
use crate::{
    application::ports::{EventBusPort, RealtimeFanoutPort},
    domain::error::DomainError,
};
use async_trait::async_trait;
use rdkafka::{
    config::{ClientConfig, RDKafkaLogLevel},
    consumer::{Consumer, ConsumerContext, Rebalance, StreamConsumer},
    error::KafkaError,
    message::{BorrowedMessage, Header, OwnedHeaders},
    producer::{FutureProducer, FutureRecord, Producer},
    ClientContext,
};
use std::{sync::Arc, time::Duration};
use tokio::sync::RwLock;

/// Custom `rdkafka` client & consumer context bridging C `librdkafka` logs,
/// background broker errors, and consumer group rebalance events into `tracing`.
#[derive(Clone, Default)]
pub struct TracingKafkaContext;

impl ClientContext for TracingKafkaContext {
    fn log(&self, level: RDKafkaLogLevel, fac: &str, log_message: &str) {
        match level {
            RDKafkaLogLevel::Emerg
            | RDKafkaLogLevel::Alert
            | RDKafkaLogLevel::Critical
            | RDKafkaLogLevel::Error => {
                tracing::error!(target: "librdkafka", facility = fac, "{log_message}");
            }
            RDKafkaLogLevel::Warning => {
                tracing::warn!(target: "librdkafka", facility = fac, "{log_message}");
            }
            RDKafkaLogLevel::Notice | RDKafkaLogLevel::Info => {
                tracing::info!(target: "librdkafka", facility = fac, "{log_message}");
            }
            RDKafkaLogLevel::Debug => {
                tracing::debug!(target: "librdkafka", facility = fac, "{log_message}");
            }
        }
    }

    fn error(&self, error: KafkaError, reason: &str) {
        tracing::warn!(
            target: "librdkafka",
            %error,
            reason,
            "Kafka background client error"
        );
    }
}

impl ConsumerContext for TracingKafkaContext {
    fn pre_rebalance(
        &self,
        _base_consumer: &rdkafka::consumer::BaseConsumer<Self>,
        rebalance: &Rebalance<'_>,
    ) {
        tracing::info!(target: "librdkafka", ?rebalance, "Kafka consumer pre-rebalance");
    }

    fn post_rebalance(
        &self,
        _base_consumer: &rdkafka::consumer::BaseConsumer<Self>,
        rebalance: &Rebalance<'_>,
    ) {
        tracing::info!(target: "librdkafka", ?rebalance, "Kafka consumer post-rebalance");
    }
}

/// Map domain outbox event types to their authoritative Kafka topics.
pub fn map_event_to_kafka_topic(event_type: &str) -> &'static str {
    match event_type {
        "interest.created" | "interest" => "interest.created",
        "match.accepted" | "accepted" | "match" => "match.accepted",
        "message.sent" | "message" => "message.sent",
        "match.impressions.observed" => "match.impressions.observed",
        _ => "outbox.events",
    }
}

/// Helper to apply SASL / SSL authentication when running against managed Kafka (e.g. Upstash, Confluent).
fn apply_kafka_auth_config(cfg: &mut ClientConfig) {
    if let Ok(username) =
        std::env::var("KAFKA_SASL_USERNAME").or_else(|_| std::env::var("KAFKA_USERNAME"))
    {
        if !username.trim().is_empty() {
            let protocol =
                std::env::var("KAFKA_SECURITY_PROTOCOL").unwrap_or_else(|_| "SASL_SSL".into());
            let mechanism =
                std::env::var("KAFKA_SASL_MECHANISM").unwrap_or_else(|_| "SCRAM-SHA-256".into());
            cfg.set("security.protocol", protocol)
                .set("sasl.mechanism", mechanism)
                .set("sasl.username", username);

            if let Ok(password) =
                std::env::var("KAFKA_SASL_PASSWORD").or_else(|_| std::env::var("KAFKA_PASSWORD"))
            {
                cfg.set("sasl.password", password);
            }
        }
    } else if let Ok(protocol) = std::env::var("KAFKA_SECURITY_PROTOCOL") {
        if !protocol.trim().is_empty() {
            cfg.set("security.protocol", protocol);
        }
    }
}

/// Builds a production-hardened `ClientConfig` for idempotent Kafka producing.
pub fn build_producer_client_config(brokers: &str) -> ClientConfig {
    let mut cfg = ClientConfig::new();
    cfg.set("bootstrap.servers", brokers)
        .set("message.timeout.ms", "5000")
        .set("queue.buffering.max.ms", "5")
        .set("enable.idempotence", "true")
        .set("acks", "all")
        .set("max.in.flight.requests.per.connection", "5")
        .set("compression.type", "lz4")
        .set("retry.backoff.ms", "100");
    apply_kafka_auth_config(&mut cfg);
    cfg
}

/// Kafka Event Bus producer adapter satisfying `EventBusPort`.
#[derive(Clone)]
pub struct KafkaEventBus {
    producer: Option<FutureProducer<TracingKafkaContext>>,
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
                match build_producer_client_config(b)
                    .create_with_context::<TracingKafkaContext, FutureProducer<TracingKafkaContext>>(
                        TracingKafkaContext,
                    ) {
                    Ok(p) => {
                        tracing::info!(
                            brokers = %b,
                            idempotent = true,
                            compression = "lz4",
                            "Kafka producer connected"
                        );
                        Some(p)
                    }
                    Err(e) => {
                        tracing::warn!(
                            brokers = %b,
                            error = %e,
                            "Kafka producer init failed; falling back to offline simulation"
                        );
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
        self.publish_with_headers(topic, key, payload, &[]).await
    }

    async fn publish_with_headers(
        &self,
        topic: &str,
        key: &str,
        payload: &[u8],
        headers: &[(&str, &str)],
    ) -> Result<(), DomainError> {
        if let Some(producer) = &self.producer {
            let mut record = FutureRecord::to(topic).key(key).payload(payload);
            if !headers.is_empty() {
                let mut owned_headers = OwnedHeaders::new_with_capacity(headers.len());
                for (k, v) in headers {
                    owned_headers = owned_headers.insert(Header {
                        key: k,
                        value: Some(*v),
                    });
                }
                record = record.headers(owned_headers);
            }
            producer
                .send(record, Duration::from_secs(5))
                .await
                .map_err(|(e, _)| DomainError::internal(format!("Kafka send error: {e}")))?;
            tracing::info!(
                topic,
                key,
                bytes = payload.len(),
                headers_count = headers.len(),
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
                headers_count = headers.len(),
                "Kafka publication simulated (offline/demo mode)"
            );
            Ok(())
        }
    }

    async fn flush(&self) -> Result<(), DomainError> {
        if let Some(producer) = &self.producer {
            producer
                .flush(Duration::from_secs(5))
                .map_err(|e| DomainError::internal(format!("Kafka flush error: {e}")))?;
            tracing::info!("Kafka producer in-flight buffer flushed");
        }
        Ok(())
    }
}

/// Builds a production-safe `ClientConfig` for at-least-once Kafka consumption.
///
/// Sets `enable.auto.commit = true` paired with `enable.auto.offset.store = false`
/// so offsets are only marked for background commit after the application explicitly
/// calls [`mark_message_processed`].
pub fn build_consumer_client_config(brokers: &str, group_id: &str) -> ClientConfig {
    let mut cfg = ClientConfig::new();
    cfg.set("group.id", group_id)
        .set("bootstrap.servers", brokers)
        .set("enable.partition.eof", "false")
        .set("session.timeout.ms", "6000")
        .set("enable.auto.commit", "true")
        .set("enable.auto.offset.store", "false")
        .set("auto.offset.reset", "earliest");
    apply_kafka_auth_config(&mut cfg);
    cfg
}

/// Factory for Kafka `StreamConsumer` with `TracingKafkaContext` and manual offset store safety.
pub fn create_kafka_consumer(
    brokers: &str,
    group_id: &str,
    topics: &[&str],
) -> Result<StreamConsumer<TracingKafkaContext>, KafkaError> {
    let consumer: StreamConsumer<TracingKafkaContext> =
        build_consumer_client_config(brokers, group_id).create_with_context(TracingKafkaContext)?;
    consumer.subscribe(topics)?;
    Ok(consumer)
}

/// Explicitly stores the offset of a consumed message after downstream processing succeeds.
pub fn mark_message_processed<C: ConsumerContext>(
    consumer: &StreamConsumer<C>,
    message: &BorrowedMessage<'_>,
) -> Result<(), KafkaError> {
    consumer.store_offset_from_message(message)
}

/// Redis Pub/Sub adapter satisfying `RealtimeFanoutPort`.
///
/// Reuses a single multiplexed `redis::aio::ConnectionManager` with configured
/// connection and response timeouts instead of opening a new TCP connection per publish.
#[derive(Clone)]
pub struct RedisFanout {
    client: Option<redis::Client>,
    manager: Arc<RwLock<Option<redis::aio::ConnectionManager>>>,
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
                        tracing::info!(url = %u, "Redis fanout client initialized");
                        Some(c)
                    }
                    Err(e) => {
                        tracing::warn!(
                            url = %u,
                            error = %e,
                            "Redis client initialization failed; falling back to offline simulation"
                        );
                        None
                    }
                }
            }
        });
        Self {
            client,
            manager: Arc::new(RwLock::new(None)),
        }
    }

    pub fn from_env() -> Self {
        let url = std::env::var("REDIS_URL").ok();
        Self::new(url.as_deref())
    }

    pub fn is_connected(&self) -> bool {
        self.client.is_some()
    }

    async fn get_or_init_manager(
        &self,
        client: &redis::Client,
    ) -> Result<redis::aio::ConnectionManager, redis::RedisError> {
        if let Some(existing) = self.manager.read().await.as_ref() {
            return Ok(existing.clone());
        }
        let mut guard = self.manager.write().await;
        if let Some(existing) = guard.as_ref() {
            return Ok(existing.clone());
        }
        let config = redis::aio::ConnectionManagerConfig::new()
            .set_connection_timeout(Some(Duration::from_secs(3)))
            .set_response_timeout(Some(Duration::from_secs(3)));
        let mgr = redis::aio::ConnectionManager::new_with_config(client.clone(), config).await?;
        *guard = Some(mgr.clone());
        Ok(mgr)
    }
}

#[async_trait]
impl RealtimeFanoutPort for RedisFanout {
    async fn fanout(&self, channel: &str, message: &str) -> Result<(), DomainError> {
        if let Some(client) = &self.client {
            match self.get_or_init_manager(client).await {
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
                    tracing::warn!(error = %e, "Redis ConnectionManager acquisition failed");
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
