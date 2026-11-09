//! Notification use cases, including the transactional notification + outbox write.

use super::super::ports::Repository;
use super::super::services::{support::user, AppResult, ServiceError, Services};
use crate::domain::{
    entities::{NotificationItem, OutboxEvent},
    error::DomainError,
};
use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

/// Persists a notification and its outbox event, preferring a single transactional write.
/// Stamps the originating request id onto the event payload so the async relay and Kafka
/// consumers can trace the event back to the HTTP request that produced it.
#[tracing::instrument(
    skip(store, notification, outbox),
    fields(
        event_id = %outbox.id,
        event_type = %outbox.event_type,
        notification_id = %notification.id,
    )
)]
pub(crate) async fn record_notification_and_outbox(
    store: &dyn Repository,
    notification: &NotificationItem,
    outbox: &OutboxEvent,
) -> Result<(), DomainError> {
    let mut outbox = outbox.clone();
    if let Some(request_id) = crate::telemetry::current_request_id() {
        outbox.payload["request_id"] = json!(request_id);
    }
    let outbox = &outbox;
    match store
        .save_notification_with_outbox(notification, outbox)
        .await
    {
        Ok(()) => Ok(()),
        Err(err) if err.1 == "Unimplemented" => {
            let mut notif_val = serde_json::to_value(notification)
                .map_err(|e| DomainError::storage(e.to_string()))?;
            if let Some(actor) = outbox
                .payload
                .get("sender_id")
                .or_else(|| outbox.payload.get("user1"))
            {
                notif_val["actor_id"] = actor.clone();
            }
            store
                .put(
                    "notification_item",
                    &notification.id.to_string(),
                    &notification.user_id.to_string(),
                    "",
                    notif_val,
                )
                .await
                .map_err(DomainError::from)?;

            let outbox_val =
                serde_json::to_value(outbox).map_err(|e| DomainError::storage(e.to_string()))?;
            store
                .put(
                    "outbox_event",
                    &outbox.id.to_string(),
                    &outbox.aggregate_id.to_string(),
                    &outbox.aggregate_type,
                    outbox_val,
                )
                .await
                .map_err(DomainError::from)?;

            Ok(())
        }
        Err(err) => Err(DomainError::from(err)),
    }
}

/// Orchestrate notification query with cursor support.
#[tracing::instrument(skip(service, since), fields(user_id = %user_id, limit))]
pub async fn get_user_notifications(
    service: &Services,
    user_id: Uuid,
    since: Option<&str>,
    limit: Option<usize>,
) -> Result<Vec<NotificationItem>, ServiceError> {
    let store = service.repository.as_ref();
    let lim = limit.unwrap_or(50).clamp(1, 200);

    match store.list_notifications(user_id, since, lim).await {
        Ok(items) => Ok(items),
        Err(err) if err.1 == "Unimplemented" => {
            // Fallback scan from records table
            let uid_str = user_id.to_string();
            let mut records = store
                .list("notification_item", Some(&uid_str))
                .await
                .unwrap_or_default();
            if records.is_empty() {
                records = store
                    .list("notification", Some(&uid_str))
                    .await
                    .unwrap_or_default();
            }
            let mut notifs: Vec<NotificationItem> = Vec::new();
            for r in records {
                if let Ok(item) = serde_json::from_value::<NotificationItem>(r.clone()) {
                    if item.user_id == user_id {
                        if let Some(since_val) = since {
                            if let Ok(since_time) = DateTime::parse_from_rfc3339(since_val) {
                                if item.created_at <= since_time.with_timezone(&Utc) {
                                    continue;
                                }
                            } else if let Ok(since_uuid) = Uuid::parse_str(since_val) {
                                if item.id == since_uuid {
                                    continue;
                                }
                            }
                        }
                        notifs.push(item);
                    }
                }
            }
            notifs.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            notifs.truncate(lim);
            Ok(notifs)
        }
        Err(err) => Err(DomainError::from(err)),
    }
}

/// Mark user notifications as read.
#[tracing::instrument(skip(service, ids), fields(user_id = %user_id, requested = ids.len()))]
pub async fn mark_notifications_read(
    service: &Services,
    user_id: Uuid,
    ids: &[Uuid],
) -> Result<u64, ServiceError> {
    let store = service.repository.as_ref();
    match store.mark_notifications_read(user_id, ids).await {
        Ok(count) => Ok(count),
        Err(err) if err.1 == "Unimplemented" => {
            let mut updated = 0u64;
            for id in ids {
                let id_str = id.to_string();
                for collection in ["notification_item", "notification"] {
                    if let Ok(Some(val)) = store.get(collection, &id_str).await {
                        if let Ok(mut item) = serde_json::from_value::<NotificationItem>(val) {
                            if item.user_id == user_id {
                                item.mark_read();
                                if let Ok(updated_val) = serde_json::to_value(&item) {
                                    let _ = store
                                        .put(
                                            collection,
                                            &id_str,
                                            &user_id.to_string(),
                                            "",
                                            updated_val,
                                        )
                                        .await;
                                    updated += 1;
                                }
                            }
                        }
                    }
                }
            }
            Ok(updated)
        }
        Err(err) => Err(DomainError::from(err)),
    }
}

#[tracing::instrument(skip(service, token), fields(user_id = tracing::field::Empty))]
pub async fn notifications(
    service: &Services,
    token: Option<&str>,
    since: Option<&str>,
    limit: Option<usize>,
) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let since = since
        .filter(|value| !value.is_empty())
        .map(|value| DateTime::parse_from_rfc3339(value).map(|dt| dt.with_timezone(&Utc)))
        .transpose()
        .map_err(|_| {
            crate::application::services::support::invalid("Invalid notification cursor")
        })?;
    let limit = limit.unwrap_or(50).clamp(1, 100);
    let mut output = store
        .list_notifications_page(&uid, since, limit + 1)
        .await?;
    let has_more = output.len() > limit;
    output.truncate(limit);
    let actors = output
        .iter()
        .filter_map(|value| value["actor_id"].as_str())
        .filter(|actor| !actor.is_empty())
        .collect::<std::collections::HashSet<_>>();
    let block_keys = actors
        .iter()
        .flat_map(|actor| [format!("{uid}:{actor}"), format!("{actor}:{uid}")])
        .collect::<Vec<_>>();
    let blocks = store.get_many("block", &block_keys).await?;
    output.retain(|value| {
        let actor = value["actor_id"].as_str().unwrap_or("");
        actor.is_empty()
            || (!blocks.contains_key(&format!("{uid}:{actor}"))
                && !blocks.contains_key(&format!("{actor}:{uid}")))
    });
    Ok(json!({"notifications":output, "has_more":has_more}))
}
