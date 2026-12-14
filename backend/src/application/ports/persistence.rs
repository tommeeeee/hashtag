use crate::domain::{
    entities::{NotificationItem, OutboxEvent, User},
    error::{AppError, DomainError},
    match_history::MatchImpression,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

/// Port for managing phone-based user identity persistence.
#[async_trait]
pub trait UserStorePort: Send + Sync {
    async fn get_user_by_id(&self, id: Uuid) -> Result<Option<User>, DomainError>;
    async fn get_user_by_phone(&self, phone: &str) -> Result<Option<User>, DomainError>;
    async fn create_user(&self, user: &User) -> Result<User, DomainError>;
}
pub type UserRepository = dyn UserStorePort;

/// Port for notifications persistence, cursor-based pagination, and read state tracking.
#[async_trait]
pub trait NotificationStorePort: Send + Sync {
    async fn list_notifications(
        &self,
        user_id: Uuid,
        since: Option<&str>,
        limit: usize,
    ) -> Result<Vec<NotificationItem>, DomainError>;
    async fn mark_notifications_read(
        &self,
        user_id: Uuid,
        ids: &[Uuid],
    ) -> Result<u64, DomainError>;
    async fn create_notification(&self, notification: &NotificationItem)
        -> Result<(), DomainError>;
}
pub type NotificationRepository = dyn NotificationStorePort;

/// Port for transactional outbox pattern persistence and polling.
#[async_trait]
pub trait OutboxStorePort: Send + Sync {
    async fn enqueue_outbox_event(&self, event: &OutboxEvent) -> Result<(), DomainError>;
    async fn fetch_pending_outbox_events(
        &self,
        limit: usize,
    ) -> Result<Vec<OutboxEvent>, DomainError>;
    async fn mark_outbox_event_processed(&self, id: Uuid) -> Result<(), DomainError>;
    /// Atomically write a notification item and an outbox event in the same transaction.
    async fn save_notification_with_outbox(
        &self,
        notification: &NotificationItem,
        outbox: &OutboxEvent,
    ) -> Result<(), DomainError>;
}
pub type OutboxRepository = dyn OutboxStorePort;

#[async_trait]
pub trait MatchHistoryPort: Send + Sync {
    async fn record(&self, impressions: &[MatchImpression]) -> Result<(), AppError>;
    async fn list_latest(
        &self,
        viewer_id: &str,
        limit: usize,
    ) -> Result<Vec<MatchImpression>, AppError>;
    async fn list_between(
        &self,
        viewer_id: &str,
        since: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Vec<MatchImpression>, AppError>;
}

/// Keyset pagination cursor for chat history. `(created_at, id)` totally orders messages
/// even when timestamps collide; clients receive it opaquely (base64url) and echo it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageCursor {
    pub created_at: DateTime<Utc>,
    pub id: String,
}

impl MessageCursor {
    /// Builds a cursor from a stored message row, if it carries the ordering fields.
    pub fn from_message(value: &Value) -> Option<Self> {
        let created_at = DateTime::parse_from_rfc3339(value["created_at"].as_str()?)
            .ok()?
            .with_timezone(&Utc);
        Some(Self {
            created_at,
            id: value["id"].as_str()?.to_owned(),
        })
    }

    /// Opaque URL-safe token clients echo back as the `before`/`after` query params.
    pub fn encode(&self) -> String {
        use base64::Engine;
        let raw = format!("{}|{}", self.created_at.to_rfc3339(), self.id);
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw)
    }

    /// Parses a client-supplied cursor token; `None` for malformed input.
    pub fn decode(token: &str) -> Option<Self> {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(token)
            .ok()?;
        let raw = String::from_utf8(bytes).ok()?;
        let (timestamp, id) = raw.split_once('|')?;
        let created_at = DateTime::parse_from_rfc3339(timestamp)
            .ok()?
            .with_timezone(&Utc);
        Some(Self {
            created_at,
            id: id.to_owned(),
        })
    }
}

/// Chronological ordering key for the in-memory fallback implementations.
fn message_order_key(value: &Value) -> (DateTime<Utc>, String) {
    let created_at = value["created_at"]
        .as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|| DateTime::from_timestamp(0, 0).unwrap());
    (created_at, value["id"].as_str().unwrap_or("").to_owned())
}

#[async_trait]
pub trait Repository: Send + Sync {
    async fn get(&self, kind: &str, id: &str) -> Result<Option<Value>, AppError>;
    async fn get_many(
        &self,
        kind: &str,
        ids: &[String],
    ) -> Result<std::collections::HashMap<String, Value>, AppError> {
        let mut map = std::collections::HashMap::with_capacity(ids.len());
        for id in ids {
            if let Some(val) = self.get(kind, id).await? {
                map.insert(id.clone(), val);
            }
        }
        Ok(map)
    }
    async fn list(&self, kind: &str, owner: Option<&str>) -> Result<Vec<Value>, AppError>;
    async fn list_by_owners(
        &self,
        kind: &str,
        owners: &[String],
    ) -> Result<std::collections::HashMap<String, Vec<Value>>, AppError> {
        let mut map = std::collections::HashMap::with_capacity(owners.len());
        for owner in owners {
            let rows = self.list(kind, Some(owner)).await?;
            map.insert(owner.clone(), rows);
        }
        Ok(map)
    }
    /// Newest-first keyset page of a conversation's messages, returned ascending.
    /// `before` scrolls up (older), `after` fetches a forward delta (newer); neither set
    /// returns the latest page. Implementations may return up to `limit` rows.
    async fn list_messages_page(
        &self,
        conversation_id: &str,
        before: Option<&MessageCursor>,
        after: Option<&MessageCursor>,
        limit: usize,
    ) -> Result<Vec<Value>, AppError> {
        let mut rows = self.list("message", Some(conversation_id)).await?;
        rows.sort_by(|a, b| message_order_key(a).cmp(&message_order_key(b)));
        if let Some(after) = after {
            let key = (after.created_at, after.id.clone());
            rows.retain(|r| message_order_key(r) > key);
        }
        if let Some(before) = before {
            let key = (before.created_at, before.id.clone());
            rows.retain(|r| message_order_key(r) < key);
        }
        if after.is_some() {
            rows.truncate(limit);
        } else if rows.len() > limit {
            let drop = rows.len() - limit;
            rows.drain(0..drop);
        }
        Ok(rows)
    }
    /// Latest message per conversation, keyed by conversation id (bounded SQL in adapters).
    async fn conversation_last_messages(
        &self,
        conversation_ids: &[String],
    ) -> Result<std::collections::HashMap<String, Value>, AppError> {
        let by_conv = self.list_by_owners("message", conversation_ids).await?;
        let mut out = std::collections::HashMap::with_capacity(by_conv.len());
        for (conv, mut rows) in by_conv {
            rows.sort_by(|a, b| message_order_key(a).cmp(&message_order_key(b)));
            if let Some(last) = rows.last() {
                out.insert(conv, last.clone());
            }
        }
        Ok(out)
    }
    /// Unread message count per conversation for `user_id`, given each conversation's own
    /// read-marker timestamp (RFC3339). Messages sent by the user never count as unread.
    async fn conversation_unread_counts(
        &self,
        conversation_ids: &[String],
        user_id: &str,
        read_at_by_conv: &std::collections::HashMap<String, String>,
    ) -> Result<std::collections::HashMap<String, usize>, AppError> {
        let by_conv = self.list_by_owners("message", conversation_ids).await?;
        let mut out = std::collections::HashMap::with_capacity(by_conv.len());
        for (conv, rows) in by_conv {
            let read_at = read_at_by_conv.get(&conv);
            let count = rows
                .iter()
                .filter(|m| m["sender_id"].as_str() != Some(user_id))
                .filter(|m| match read_at {
                    Some(read_at) => m["created_at"].as_str().unwrap_or("") > read_at.as_str(),
                    None => true,
                })
                .count();
            out.insert(conv, count);
        }
        Ok(out)
    }
    /// Bounded newest-first notification page used by HTTP sync and WebSocket catch-up.
    async fn list_notifications_page(
        &self,
        user_id: &str,
        since: Option<DateTime<Utc>>,
        limit: usize,
    ) -> Result<Vec<Value>, AppError> {
        let mut rows = self.list("notification", Some(user_id)).await?;
        rows.retain(|row| {
            let Some(since) = since else { return true };
            row["created_at"]
                .as_str()
                .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
                .map(|value| value.with_timezone(&Utc) > since)
                .unwrap_or(false)
        });
        rows.sort_by(|a, b| message_order_key(b).cmp(&message_order_key(a)));
        rows.truncate(limit);
        Ok(rows)
    }
    async fn participant_records(
        &self,
        kind: &str,
        participant: &str,
    ) -> Result<Vec<Value>, AppError>;
    async fn put(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        peer: &str,
        data: Value,
    ) -> Result<(), AppError>;
    async fn create(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        peer: &str,
        data: Value,
    ) -> Result<bool, AppError>;
    async fn replace_if(
        &self,
        kind: &str,
        id: &str,
        expected: Value,
        next: Value,
    ) -> Result<bool, AppError>;
    #[allow(clippy::too_many_arguments)]
    async fn transition_with_notification(
        &self,
        id: &str,
        sender: &str,
        recipient: &str,
        expected: Option<Value>,
        next: Value,
        notification_owner: &str,
        actor: &str,
        notification: Value,
    ) -> Result<bool, AppError>;

    async fn get_user_by_phone(&self, _phone: &str) -> Result<Option<User>, AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    async fn create_phone_user(&self, _user: &User) -> Result<User, AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    async fn ensure_user(
        &self,
        _id: Uuid,
        _phone: &str,
        _display_name: &str,
        _email: Option<&str>,
    ) -> Result<User, AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    async fn release_phone_claim(&self, _phone: &str, _keep_id: Uuid) -> Result<u64, AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    async fn get_user_interest(&self, _id: Uuid) -> Result<Option<String>, AppError> {
        Ok(None)
    }
    async fn set_user_interest(&self, _id: Uuid, _interest: &str) -> Result<(), AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    async fn list_notifications(
        &self,
        _user_id: Uuid,
        _since: Option<&str>,
        _limit: usize,
    ) -> Result<Vec<NotificationItem>, AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    async fn mark_notifications_read(
        &self,
        _user_id: Uuid,
        _ids: &[Uuid],
    ) -> Result<u64, AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    async fn save_outbox_event(&self, _event: &OutboxEvent) -> Result<(), AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    async fn fetch_pending_outbox_events(
        &self,
        _limit: usize,
    ) -> Result<Vec<OutboxEvent>, AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    async fn mark_outbox_event_processed(&self, _id: Uuid) -> Result<(), AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
    /// Marks that the synchronous Redis fast path reached every intended recipient.
    /// Adapters that do not persist an outbox may safely ignore this optimization.
    async fn mark_outbox_realtime_delivered(&self, _id: Uuid) -> Result<(), AppError> {
        Ok(())
    }
    async fn save_notification_with_outbox(
        &self,
        _notification: &NotificationItem,
        _outbox: &OutboxEvent,
    ) -> Result<(), AppError> {
        Err(AppError(
            crate::domain::error::ErrorKind::Internal,
            "Unimplemented".into(),
        ))
    }
}
