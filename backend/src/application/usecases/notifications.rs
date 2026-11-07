//! Notification use cases, including the transactional notification + outbox write.

use super::super::ports::Repository;
use super::super::services::{
    support::{blocked, user},
    AppResult, ServiceError, Services,
};
use crate::domain::{
    entities::{NotificationItem, OutboxEvent},
    error::DomainError,
};
use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

/// Persists a notification and its outbox event, preferring a single transactional write.
pub(crate) async fn record_notification_and_outbox(
    store: &dyn Repository,
    notification: &NotificationItem,
    outbox: &OutboxEvent,
) -> Result<(), DomainError> {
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

pub async fn notifications(service: &Services, token: Option<&str>) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    let mut output = vec![];
    for n in store.list("notification", Some(&uid)).await? {
        if !blocked(store, &uid, n["actor_id"].as_str().unwrap_or("")).await? {
            output.push(n);
        }
    }
    Ok(json!({"notifications":output}))
}
