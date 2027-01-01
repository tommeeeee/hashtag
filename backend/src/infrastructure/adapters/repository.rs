//! SeaORM implementation of the application `Repository` port.
use crate::{
    application::ports::{MessageCursor, Repository},
    domain::error::{AppError, ErrorKind},
    infrastructure::store::Store,
};
use async_trait::async_trait;
use serde_json::Value;

fn persistence(e: sea_orm::DbErr) -> AppError {
    tracing::error!(error=%e,"persistence operation failed");
    AppError(ErrorKind::Internal, "Database operation failed".into())
}
#[async_trait]
impl Repository for Store {
    async fn get(&self, kind: &str, id: &str) -> Result<Option<Value>, AppError> {
        Store::get(self, kind, id).await.map_err(persistence)
    }
    async fn delete_owner_records(&self, kind: &str, owner: &str) -> Result<u64, AppError> {
        Store::delete_owner_records(self, kind, owner)
            .await
            .map_err(persistence)
    }
    async fn delete(&self, kind: &str, id: &str) -> Result<bool, AppError> {
        Store::delete_record(self, kind, id)
            .await
            .map_err(persistence)
    }
    async fn get_many(
        &self,
        kind: &str,
        ids: &[String],
    ) -> Result<std::collections::HashMap<String, Value>, AppError> {
        Store::get_many(self, kind, ids).await.map_err(persistence)
    }
    async fn list(&self, kind: &str, owner: Option<&str>) -> Result<Vec<Value>, AppError> {
        Store::list(self, kind, owner).await.map_err(persistence)
    }
    async fn list_by_owners(
        &self,
        kind: &str,
        owners: &[String],
    ) -> Result<std::collections::HashMap<String, Vec<Value>>, AppError> {
        Store::list_by_owners(self, kind, owners)
            .await
            .map_err(persistence)
    }
    async fn list_messages_page(
        &self,
        conversation_id: &str,
        before: Option<&MessageCursor>,
        after: Option<&MessageCursor>,
        limit: usize,
    ) -> Result<Vec<Value>, AppError> {
        Store::list_messages_page(self, conversation_id, before, after, limit)
            .await
            .map_err(persistence)
    }
    async fn conversation_last_messages(
        &self,
        conversation_ids: &[String],
    ) -> Result<std::collections::HashMap<String, Value>, AppError> {
        Store::conversation_last_messages(self, conversation_ids)
            .await
            .map_err(persistence)
    }
    async fn conversation_unread_counts(
        &self,
        conversation_ids: &[String],
        user_id: &str,
        read_at_by_conv: &std::collections::HashMap<String, String>,
    ) -> Result<std::collections::HashMap<String, usize>, AppError> {
        Store::conversation_unread_counts(self, conversation_ids, user_id, read_at_by_conv)
            .await
            .map_err(persistence)
    }
    async fn list_notifications_page(
        &self,
        user_id: &str,
        since: Option<chrono::DateTime<chrono::Utc>>,
        limit: usize,
    ) -> Result<Vec<Value>, AppError> {
        Store::list_notifications_page(self, user_id, since, limit)
            .await
            .map_err(persistence)
    }
    async fn participant_records(
        &self,
        kind: &str,
        participant: &str,
    ) -> Result<Vec<Value>, AppError> {
        Store::participant_records(self, kind, participant)
            .await
            .map_err(persistence)
    }
    async fn put(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        peer: &str,
        data: Value,
    ) -> Result<(), AppError> {
        Store::put(self, kind, id, owner, peer, data)
            .await
            .map_err(persistence)
    }
    async fn delete_owned(&self, kind: &str, id: &str, owner: &str) -> Result<bool, AppError> {
        Store::delete_owned(self, kind, id, owner)
            .await
            .map_err(persistence)
    }
    async fn create(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        peer: &str,
        data: Value,
    ) -> Result<bool, AppError> {
        Store::create(self, kind, id, owner, peer, data)
            .await
            .map_err(persistence)
    }
    async fn replace_if(
        &self,
        kind: &str,
        id: &str,
        expected: Value,
        next: Value,
    ) -> Result<bool, AppError> {
        Store::replace_if(self, kind, id, expected, next)
            .await
            .map_err(persistence)
    }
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
    ) -> Result<bool, AppError> {
        Store::transition_with_notification(
            self,
            id,
            sender,
            recipient,
            expected,
            next,
            notification_owner,
            actor,
            notification,
        )
        .await
        .map_err(persistence)
    }
    async fn get_user_by_phone(
        &self,
        phone: &str,
    ) -> Result<Option<crate::domain::entities::User>, AppError> {
        Store::find_user_by_phone(self, phone)
            .await
            .map_err(Into::into)
    }
    async fn create_phone_user(
        &self,
        user: &crate::domain::entities::User,
    ) -> Result<crate::domain::entities::User, AppError> {
        Store::create_user(self, user).await.map_err(Into::into)
    }
    async fn ensure_user(
        &self,
        id: uuid::Uuid,
        phone: &str,
        display_name: &str,
        email: Option<&str>,
    ) -> Result<crate::domain::entities::User, AppError> {
        Store::ensure_user(self, id, phone, display_name, email)
            .await
            .map_err(Into::into)
    }
    async fn release_phone_claim(&self, phone: &str, keep_id: uuid::Uuid) -> Result<u64, AppError> {
        Store::release_phone_claim(self, phone, keep_id)
            .await
            .map_err(Into::into)
    }
    async fn get_user_interest(&self, id: uuid::Uuid) -> Result<Option<String>, AppError> {
        Store::get_user_interest(self, id).await.map_err(Into::into)
    }
    async fn set_user_interest(&self, id: uuid::Uuid, interest: &str) -> Result<(), AppError> {
        Store::set_user_interest(self, id, interest)
            .await
            .map_err(Into::into)
    }
    async fn list_notifications(
        &self,
        user_id: uuid::Uuid,
        since: Option<&str>,
        limit: usize,
    ) -> Result<Vec<crate::domain::entities::NotificationItem>, AppError> {
        <Store as crate::application::ports::NotificationStorePort>::list_notifications(
            self, user_id, since, limit,
        )
        .await
        .map_err(Into::into)
    }
    async fn mark_notifications_read(
        &self,
        user_id: uuid::Uuid,
        ids: &[uuid::Uuid],
    ) -> Result<u64, AppError> {
        <Store as crate::application::ports::NotificationStorePort>::mark_notifications_read(
            self, user_id, ids,
        )
        .await
        .map_err(Into::into)
    }
    async fn save_outbox_event(
        &self,
        event: &crate::domain::entities::OutboxEvent,
    ) -> Result<(), AppError> {
        <Store as crate::application::ports::OutboxStorePort>::enqueue_outbox_event(self, event)
            .await
            .map_err(Into::into)
    }
    async fn fetch_pending_outbox_events(
        &self,
        limit: usize,
    ) -> Result<Vec<crate::domain::entities::OutboxEvent>, AppError> {
        <Store as crate::application::ports::OutboxStorePort>::fetch_pending_outbox_events(
            self, limit,
        )
        .await
        .map_err(Into::into)
    }
    async fn mark_outbox_event_processed(&self, id: uuid::Uuid) -> Result<(), AppError> {
        <Store as crate::application::ports::OutboxStorePort>::mark_outbox_event_processed(self, id)
            .await
            .map_err(Into::into)
    }
    async fn mark_outbox_realtime_delivered(&self, id: uuid::Uuid) -> Result<(), AppError> {
        Store::mark_outbox_realtime_delivered(self, id)
            .await
            .map_err(persistence)
    }
    async fn save_notification_with_outbox(
        &self,
        notification: &crate::domain::entities::NotificationItem,
        outbox: &crate::domain::entities::OutboxEvent,
    ) -> Result<(), AppError> {
        <Store as crate::application::ports::OutboxStorePort>::save_notification_with_outbox(
            self,
            notification,
            outbox,
        )
        .await
        .map_err(Into::into)
    }
}
