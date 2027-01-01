//! Kafka consumer that persists derived match-impression history outside the request path.
use super::{create_kafka_consumer, mark_message_processed};
use crate::{
    application::ports::{EventBusPort, MatchHistoryPort},
    domain::match_history::{
        MatchImpressionsObserved, MATCH_IMPRESSIONS_DLQ_TOPIC, MATCH_IMPRESSIONS_TOPIC,
    },
};
use base64::Engine;
use rdkafka::Message;
use serde::Serialize;
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

const CONSUMER_GROUP: &str = "hastag-match-history-writer-v1";
const MAX_DB_ATTEMPTS: usize = 5;

#[derive(Serialize)]
struct DeadLetter<'a> {
    source_topic: &'a str,
    partition: i32,
    offset: i64,
    error: &'a str,
    payload_base64: String,
}

/// Deserialize, validate, and idempotently persist one observed search.
pub async fn process_match_history_payload(
    history: &dyn MatchHistoryPort,
    payload: &[u8],
) -> Result<MatchImpressionsObserved, String> {
    let event: MatchImpressionsObserved =
        serde_json::from_slice(payload).map_err(|error| format!("invalid JSON: {error}"))?;
    event.validate()?;
    history
        .record(&event.impressions)
        .await
        .map_err(|error| format!("match-history write failed: {error}"))?;
    Ok(event)
}

pub struct MatchHistoryWorkerHandle {
    shutdown_tx: watch::Sender<bool>,
    worker_handle: tokio::task::JoinHandle<()>,
}

impl MatchHistoryWorkerHandle {
    pub fn noop() -> Self {
        let (shutdown_tx, _) = watch::channel(true);
        Self {
            shutdown_tx,
            worker_handle: tokio::spawn(async {}),
        }
    }

    pub fn spawn_if_configured(
        history: Arc<dyn MatchHistoryPort>,
        event_bus: Arc<dyn EventBusPort>,
        enabled: bool,
    ) -> Self {
        if !enabled {
            return Self::noop();
        }
        let brokers = std::env::var("KAFKA_BROKERS")
            .or_else(|_| std::env::var("KAFKA_BOOTSTRAP_SERVERS"))
            .unwrap_or_default();
        if brokers.trim().is_empty() {
            let production = std::env::var("APP_ENV")
                .map(|value| value.eq_ignore_ascii_case("production"))
                .unwrap_or(false);
            if production {
                panic!("KAFKA_BROKERS is required for the production match-history worker");
            }
            tracing::warn!("Match-history Kafka worker disabled because KAFKA_BROKERS is empty");
            return Self::noop();
        }

        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let worker_handle = tokio::spawn(run_worker(brokers, history, event_bus, shutdown_rx));
        Self {
            shutdown_tx,
            worker_handle,
        }
    }
}

impl Drop for MatchHistoryWorkerHandle {
    fn drop(&mut self) {
        let _ = self.shutdown_tx.send(true);
        self.worker_handle.abort();
    }
}

async fn run_worker(
    brokers: String,
    history: Arc<dyn MatchHistoryPort>,
    event_bus: Arc<dyn EventBusPort>,
    mut shutdown: watch::Receiver<bool>,
) {
    let consumer = match create_kafka_consumer(&brokers, CONSUMER_GROUP, &[MATCH_IMPRESSIONS_TOPIC])
    {
        Ok(consumer) => consumer,
        Err(error) => {
            tracing::error!(%error, "Cannot create match-history Kafka consumer");
            return;
        }
    };
    tracing::info!(
        group = CONSUMER_GROUP,
        topic = MATCH_IMPRESSIONS_TOPIC,
        "Match-history worker started"
    );

    loop {
        let message = tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() { break; }
                continue;
            }
            result = consumer.recv() => match result {
                Ok(message) => message,
                Err(error) => {
                    tracing::warn!(%error, "Match-history Kafka receive failed");
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    continue;
                }
            }
        };

        let payload = message.payload().unwrap_or_default().to_vec();
        let mut last_error = String::new();
        let mut persisted = false;
        for attempt in 1..=MAX_DB_ATTEMPTS {
            match process_match_history_payload(history.as_ref(), &payload).await {
                Ok(event) => {
                    tracing::info!(event_id = %event.event_id, search_id = %event.search_id, impressions = event.impressions.len(), "Match history persisted");
                    persisted = true;
                    break;
                }
                Err(error) => {
                    last_error = error;
                    if attempt < MAX_DB_ATTEMPTS {
                        let delay = Duration::from_millis(100 * (1_u64 << (attempt - 1)));
                        tracing::warn!(attempt, error = %last_error, ?delay, "Match-history processing failed; retrying");
                        tokio::time::sleep(delay).await;
                    }
                }
            }
        }

        if !persisted {
            let dead_letter = DeadLetter {
                source_topic: message.topic(),
                partition: message.partition(),
                offset: message.offset(),
                error: &last_error,
                payload_base64: base64::engine::general_purpose::STANDARD.encode(&payload),
            };
            let dlq_payload = match serde_json::to_vec(&dead_letter) {
                Ok(payload) => payload,
                Err(error) => {
                    tracing::error!(%error, "Cannot serialize match-history dead letter");
                    continue;
                }
            };
            let key = format!("{}:{}", message.partition(), message.offset());
            loop {
                match event_bus
                    .publish(MATCH_IMPRESSIONS_DLQ_TOPIC, &key, &dlq_payload)
                    .await
                {
                    Ok(()) => {
                        tracing::error!(error = %last_error, partition = message.partition(), offset = message.offset(), "Match-history event moved to DLQ");
                        break;
                    }
                    Err(error) => {
                        tracing::error!(%error, "Match-history DLQ publish failed; offset remains uncommitted");
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_secs(1)) => {},
                            _ = shutdown.changed() => return,
                        }
                    }
                }
            }
        }

        while let Err(error) = mark_message_processed(&consumer, &message) {
            tracing::error!(%error, "Could not store match-history Kafka offset; retrying");
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(250)) => {},
                _ = shutdown.changed() => return,
            }
        }
    }
    tracing::info!("Match-history worker stopped");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{error::AppError, match_history::MatchImpression};
    use async_trait::async_trait;
    use chrono::{DateTime, Utc};
    use serde_json::json;
    use std::sync::Mutex;
    use uuid::Uuid;

    #[derive(Default)]
    struct RecordingHistory(Mutex<Vec<MatchImpression>>);

    #[async_trait]
    impl MatchHistoryPort for RecordingHistory {
        async fn record(&self, impressions: &[MatchImpression]) -> Result<(), AppError> {
            self.0.lock().unwrap().extend_from_slice(impressions);
            Ok(())
        }

        async fn list_latest(
            &self,
            _viewer_id: &str,
            _limit: usize,
        ) -> Result<Vec<MatchImpression>, AppError> {
            Ok(self.0.lock().unwrap().clone())
        }

        async fn list_between(
            &self,
            _viewer_id: &str,
            _since: DateTime<Utc>,
            _until: DateTime<Utc>,
        ) -> Result<Vec<MatchImpression>, AppError> {
            Ok(self.0.lock().unwrap().clone())
        }

        async fn invalidate_profile(&self, profile_id: &str) -> Result<(), AppError> {
            self.0.lock().unwrap().retain(|impression| {
                impression.viewer_id != profile_id && impression.candidate_id != profile_id
            });
            Ok(())
        }
    }

    fn event() -> MatchImpressionsObserved {
        let search_id = Uuid::new_v4();
        let matched_at = Utc::now();
        MatchImpressionsObserved::new(
            "viewer-1".into(),
            search_id,
            matched_at,
            vec![MatchImpression {
                id: Uuid::new_v4(),
                viewer_id: "viewer-1".into(),
                candidate_id: "candidate-1".into(),
                search_id,
                tier: "primary".into(),
                match_percent: 91.0,
                snapshot: json!({"display_name":"Candidate"}),
                matched_at,
            }],
        )
    }

    #[tokio::test]
    async fn valid_payload_is_persisted() {
        let history = RecordingHistory::default();
        let payload = serde_json::to_vec(&event()).unwrap();
        let processed = process_match_history_payload(&history, &payload)
            .await
            .unwrap();
        assert_eq!(processed.impressions.len(), 1);
        assert_eq!(history.0.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn mismatched_envelope_is_rejected_before_write() {
        let history = RecordingHistory::default();
        let mut invalid = event();
        invalid.impressions[0].viewer_id = "someone-else".into();
        let error = process_match_history_payload(&history, &serde_json::to_vec(&invalid).unwrap())
            .await
            .unwrap_err();
        assert!(error.contains("do not match"));
        assert!(history.0.lock().unwrap().is_empty());
    }
}
