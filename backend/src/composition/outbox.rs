//! Transactional outbox polling and background relay worker.
use super::map_event_to_kafka_topic;
use crate::{
    application::ports::{EventBusPort, RealtimeFanoutPort},
    domain::entities::OutboxEvent,
    infrastructure::store::Store,
};
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement, TransactionTrait};
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

/// Outbox Relay Handle allowing clean cancellation and graceful shutdown.
pub struct OutboxRelayHandle {
    shutdown_tx: watch::Sender<bool>,
    worker_handle: tokio::task::JoinHandle<()>,
}

impl OutboxRelayHandle {
    /// Creates an inert handle when background workers are disabled on `APP_ROLE=api` nodes.
    pub fn noop() -> Self {
        let (shutdown_tx, _) = watch::channel(true);
        let worker_handle = tokio::spawn(async {});
        Self {
            shutdown_tx,
            worker_handle,
        }
    }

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

/// Polls pending unpublished outbox events from the database without claiming them.
///
/// Note: this performs no locking; use `claim_unprocessed_outbox_events` in relay
/// loops where multiple replicas may run concurrently.
pub async fn poll_unprocessed_outbox_events(
    db: &DatabaseConnection,
    limit: usize,
) -> Result<Vec<OutboxEvent>, sea_orm::DbErr> {
    let backend = db.get_database_backend();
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

/// Atomically claims pending outbox events by marking them processed in the same
/// statement that selects them, so concurrent relay replicas never deliver duplicates.
/// Callers must release the claim via `release_outbox_event_claim` when publishing fails.
pub async fn claim_unprocessed_outbox_events(
    db: &DatabaseConnection,
    limit: usize,
) -> Result<Vec<OutboxEvent>, sea_orm::DbErr> {
    let backend = db.get_database_backend();
    let select_cols =
        "id, aggregate_type, aggregate_id, event_type, payload, created_at, processed_at";
    if backend == sea_orm::DatabaseBackend::Postgres {
        let sql = format!(
            "UPDATE outbox_events SET processed_at = NOW() \
             WHERE id IN ( \
                SELECT id FROM outbox_events \
                WHERE processed_at IS NULL \
                ORDER BY created_at ASC \
                LIMIT $1 FOR UPDATE SKIP LOCKED \
             ) RETURNING {select_cols}"
        );
        let stmt = Statement::from_sql_and_values(backend, sql, vec![(limit as u64).into()]);
        let rows = db.query_all(stmt).await?;
        let mut events = Vec::new();
        for row in rows {
            if let Ok(event) = parse_outbox_row(&row) {
                events.push(event);
            }
        }
        return Ok(events);
    }

    // SQLite: no SKIP LOCKED / UPDATE...IN(SELECT...LIMIT) support; a single relay
    // instance is expected, so a transaction-guarded select-then-update is sufficient.
    let tx = db.begin().await?;
    let select_sql = format!(
        "SELECT id FROM outbox_events WHERE processed_at IS NULL ORDER BY created_at ASC LIMIT $1"
    );
    let id_rows = tx
        .query_all(Statement::from_sql_and_values(
            backend,
            select_sql,
            vec![(limit as u64).into()],
        ))
        .await?;
    let ids: Vec<uuid::Uuid> = id_rows
        .iter()
        .filter_map(|row| row.try_get::<uuid::Uuid>("", "id").ok())
        .collect();
    if ids.is_empty() {
        tx.commit().await?;
        return Ok(Vec::new());
    }
    let placeholders: Vec<String> = (0..ids.len()).map(|i| format!("${}", i + 1)).collect();
    let update_sql = format!(
        "UPDATE outbox_events SET processed_at = CURRENT_TIMESTAMP \
         WHERE processed_at IS NULL AND id IN ({}) RETURNING {select_cols}",
        placeholders.join(",")
    );
    let values: Vec<sea_orm::Value> = ids.into_iter().map(uuid::Uuid::into).collect();
    let rows = tx
        .query_all(Statement::from_sql_and_values(backend, update_sql, values))
        .await?;
    tx.commit().await?;
    let mut events = Vec::new();
    for row in rows {
        if let Ok(event) = parse_outbox_row(&row) {
            events.push(event);
        }
    }
    Ok(events)
}

/// Releases a claimed outbox event (sets processed_at back to NULL) after a failed
/// publish attempt so the relay can retry it later.
pub async fn release_outbox_event_claim(
    db: &DatabaseConnection,
    id: uuid::Uuid,
) -> Result<(), sea_orm::DbErr> {
    let backend = db.get_database_backend();
    db.execute(Statement::from_sql_and_values(
        backend,
        "UPDATE outbox_events SET processed_at = NULL WHERE id = $1",
        vec![id.into()],
    ))
    .await?;
    Ok(())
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
#[tracing::instrument(
    skip(db, event, event_bus, fanout),
    fields(
        event_id = %event.id,
        event_type = %event.event_type,
        aggregate_type = %event.aggregate_type,
        request_id = event.payload["request_id"].as_str().unwrap_or("-"),
    )
)]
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

    let event_id_str = event.id.to_string();
    let created_at_str = event.created_at.to_rfc3339();
    let request_id_str = event.payload["request_id"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let mut headers = vec![
        ("event_id", event_id_str.as_str()),
        ("event_type", event.event_type.as_str()),
        ("aggregate_type", event.aggregate_type.as_str()),
        ("created_at", created_at_str.as_str()),
    ];
    if !request_id_str.is_empty() {
        headers.push(("request_id", request_id_str.as_str()));
    }

    // 1. Publish event to Kafka with structured metadata headers
    event_bus
        .publish_with_headers(topic, &key, &payload_bytes, &headers)
        .await
        .map_err(|e| format!("Kafka publication failed: {e}"))?;

    // Replays use the same typed envelope as live socket events. Stable message
    // IDs let receivers deduplicate retries after an interrupted Redis publish.
    let mut recipients = std::collections::HashSet::new();
    for key in ["recipient_id", "user_id", "user1", "user2"] {
        if let Some(uid) = event.payload[key].as_str() {
            recipients.insert(uid);
        }
    }
    if event.event_type == "message.sent" {
        if let Some(uid) = event.payload["sender_id"].as_str() {
            recipients.insert(uid);
        }
    }
    let recipient_count = recipients.len();
    let skip_realtime = event.payload["realtime_delivered"].as_bool() == Some(true);
    if !skip_realtime {
        let message_str = serde_json::json!({
            "type":"event", "event":event.event_type, "event_type":event.event_type,
            "event_id":event.id, "request_id":event.payload["request_id"],
            "payload":event.payload,
        })
        .to_string();
        for uid in recipients {
            fanout
                .fanout(&format!("user:{uid}"), &message_str)
                .await
                .map_err(|e| format!("Redis publication failed: {e}"))?;
        }
    }
    // Only mark processed after every intended user channel was published.
    // Kafka consumers and WS clients must deduplicate by the stable event/message ID.
    mark_outbox_event_processed(db, event.id)
        .await
        .map_err(|e| format!("Marking outbox event processed failed: {e}"))?;

    tracing::info!(
        event_id = %event.id,
        event_type = %event.event_type,
        topic,
        recipients = recipient_count,
        realtime_skipped = skip_realtime,
        "Outbox event successfully published to Kafka and fanned out"
    );

    Ok(())
}

/// Asynchronous loop polling unpublished outbox events with backoff, concurrent batching, and cancellation.
pub async fn run_outbox_relay_loop(
    store: Store,
    event_bus: Arc<dyn EventBusPort>,
    fanout: Arc<dyn RealtimeFanoutPort>,
    mut shutdown_rx: watch::Receiver<bool>,
    poll_interval: Duration,
) {
    use futures_util::stream::{self, StreamExt};

    let mut backoff = poll_interval;
    let max_backoff = Duration::from_secs(10);
    let mut failures: std::collections::HashMap<uuid::Uuid, (u32, std::time::Instant)> =
        std::collections::HashMap::new();
    const MAX_EVENT_ATTEMPTS: u32 = 10;
    const BATCH_CONCURRENCY: usize = 16;

    tracing::info!("Outbox Relay background worker started");

    loop {
        tokio::select! {
            _ = tokio::time::sleep(backoff) => {},
            changed = shutdown_rx.changed() => {
                if changed.is_err() || *shutdown_rx.borrow() {
                    tracing::info!("Outbox Relay flushing event bus and shutting down gracefully");
                    let _ = event_bus.flush().await;
                    break;
                }
            }
        }

        if *shutdown_rx.borrow() {
            tracing::info!("Outbox Relay received shutdown signal; flushing and stopping");
            let _ = event_bus.flush().await;
            break;
        }

        match claim_unprocessed_outbox_events(&store.db, 50).await {
            Ok(events) => {
                if events.is_empty() {
                    backoff = poll_interval;
                } else {
                    tracing::debug!(
                        count = events.len(),
                        "Polling found unprocessed outbox events"
                    );
                    let mut any_failure = false;
                    let mut ready_events = Vec::with_capacity(events.len());
                    let now = std::time::Instant::now();

                    for event in events {
                        // Poison-event backoff: one failing event must not starve the queue.
                        if let Some((attempts, next_at)) = failures.get(&event.id) {
                            if now < *next_at {
                                // Not due yet: release the claim so a later pass can retry it.
                                if let Err(e) =
                                    release_outbox_event_claim(&store.db, event.id).await
                                {
                                    tracing::warn!(event_id = %event.id, error = %e, "Failed to release outbox claim");
                                }
                                any_failure = true;
                                continue;
                            }
                            if *attempts >= MAX_EVENT_ATTEMPTS {
                                tracing::error!(
                                    event_id = %event.id,
                                    attempts = *attempts,
                                    "Outbox event exceeded retry budget; needs operator attention"
                                );
                                if let Err(e) =
                                    release_outbox_event_claim(&store.db, event.id).await
                                {
                                    tracing::warn!(event_id = %event.id, error = %e, "Failed to release outbox claim");
                                }
                                any_failure = true;
                                continue;
                            }
                        }
                        ready_events.push(event);
                    }

                    // Dispatch ready events concurrently so librdkafka batches records into a single round-trip
                    let outcomes: Vec<(
                        uuid::Uuid,
                        Result<(), Box<dyn std::error::Error + Send + Sync>>,
                    )> = stream::iter(ready_events)
                        .map(|event| {
                            let db = &store.db;
                            let bus = event_bus.as_ref();
                            let fan = fanout.as_ref();
                            async move {
                                let res = process_single_outbox_event(db, &event, bus, fan).await;
                                (event.id, res)
                            }
                        })
                        .buffer_unordered(BATCH_CONCURRENCY)
                        .collect()
                        .await;

                    for (event_id, res) in outcomes {
                        match res {
                            Ok(()) => {
                                failures.remove(&event_id);
                            }
                            Err(err) => {
                                // Publishing failed: release the claim so the event is retried.
                                if let Err(e) =
                                    release_outbox_event_claim(&store.db, event_id).await
                                {
                                    tracing::warn!(event_id = %event_id, error = %e, "Failed to release outbox claim");
                                }
                                let attempts = failures
                                    .get(&event_id)
                                    .map(|(count, _)| count + 1)
                                    .unwrap_or(1);
                                let delay = Duration::from_secs((1u64 << attempts.min(6)).min(300));
                                failures.insert(
                                    event_id,
                                    (attempts, std::time::Instant::now() + delay),
                                );
                                tracing::warn!(
                                    event_id = %event_id,
                                    attempts,
                                    error = %err,
                                    "Transient error processing outbox event; retrying later"
                                );
                                any_failure = true;
                            }
                        }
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

/// Deletes expired session and fallback rate-limit rows from `records`.
///
/// These kinds store their expiry inside the JSON payload and have no TTL,
/// so without periodic pruning the table and its indexes grow unbounded.
pub async fn cleanup_expired_records(db: &DatabaseConnection) -> Result<u64, sea_orm::DbErr> {
    if db.get_database_backend() != sea_orm::DatabaseBackend::Postgres {
        return Ok(0);
    }
    let now = chrono::Utc::now().timestamp();
    let sql = "DELETE FROM records WHERE \
         (kind = 'session' AND data::jsonb->>'expires_at' ~ '^[0-9]+$' \
            AND (data::jsonb->>'expires_at')::bigint < $1) \
         OR (kind = 'rate_limit' AND data::jsonb->>'reset_at' ~ '^[0-9]+$' \
            AND (data::jsonb->>'reset_at')::bigint < $1)";
    let result = db
        .execute(Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            sql,
            vec![now.into()],
        ))
        .await?;
    Ok(result.rows_affected())
}

/// Spawns an hourly background reaper that prunes expired session/rate-limit records.
pub fn spawn_expired_records_reaper(store: Store) {
    tokio::spawn(async move {
        let interval = Duration::from_secs(3600);
        loop {
            tokio::time::sleep(interval).await;
            match cleanup_expired_records(&store.db).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(pruned = n, "Pruned expired session/rate-limit records"),
                Err(e) => tracing::warn!(error = %e, "Expired records cleanup failed"),
            }
        }
    });
}

/// Reaps expired chart records once per minute, with bounded per-table batches.
pub fn spawn_expired_chart_data_reaper(store: Store) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            match store
                .cleanup_expired_chart_data(
                    chrono::Utc::now(),
                    crate::infrastructure::store::MAX_CHART_CLEANUP_BATCH,
                )
                .await
            {
                Ok(counts)
                    if counts.source_documents
                        + counts.pair_evaluations
                        + counts.interpretations
                        > 0 =>
                {
                    tracing::info!(
                        source_documents = counts.source_documents,
                        pair_evaluations = counts.pair_evaluations,
                        interpretations = counts.interpretations,
                        "Pruned expired chart data"
                    );
                }
                Ok(_) => {}
                Err(error) => tracing::warn!(%error, "Expired chart data cleanup failed"),
            }
        }
    });
}
