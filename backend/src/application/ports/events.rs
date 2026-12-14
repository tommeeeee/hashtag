use crate::domain::error::DomainError;
use async_trait::async_trait;

/// Port for publishing asynchronous domain events to Kafka topics.
#[async_trait]
pub trait EventBusPort: Send + Sync {
    /// Publishes a payload to a topic using the given partition key.
    async fn publish(&self, topic: &str, key: &str, payload: &[u8]) -> Result<(), DomainError>;

    /// Publishes a payload with metadata headers (e.g. `event_id`, `event_type`, `trace_id`).
    /// Defaults to delegating to [`EventBusPort::publish`] for simple/mock implementations.
    async fn publish_with_headers(
        &self,
        topic: &str,
        key: &str,
        payload: &[u8],
        _headers: &[(&str, &str)],
    ) -> Result<(), DomainError> {
        self.publish(topic, key, payload).await
    }

    /// Flushes any buffered in-flight records before shutdown.
    async fn flush(&self) -> Result<(), DomainError> {
        Ok(())
    }
}

/// Port for cross-replica WebSocket fanout via Redis Pub/Sub.
#[async_trait]
pub trait RealtimeFanoutPort: Send + Sync {
    /// Broadcasts a message string to a Redis Pub/Sub channel.
    async fn fanout(&self, channel: &str, message: &str) -> Result<(), DomainError>;
}
