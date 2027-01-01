//! Key-value records, user accounts, notifications, and transactional outbox operations.
use super::{notification, outbox_event, record, user, Store, StoreError};
use crate::application::ports::{NotificationStorePort, OutboxStorePort, UserStorePort};
use crate::domain::{
    entities::{NotificationItem, OutboxEvent, User},
    error::DomainError,
};
use chrono::{DateTime, Utc};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, DbErr, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, QuerySelect, Set, Statement, TransactionTrait,
};
use serde_json::Value;
use uuid::Uuid;

impl Store {
    const SESSION_CACHE_TTL_SECS: u64 = 300;
    const SOCIAL_PROFILE_CACHE_TTL_SECS: u64 = 30;
    const SESSION_CACHE_MAX_ENTRIES: usize = 50_000;

    fn cache_record(&self, kind: &str, id: &str, value: &Value, ttl_secs: u64) {
        if let Ok(mut guard) = self.session_cache.write() {
            let now = std::time::Instant::now();
            if guard.len() >= Self::SESSION_CACHE_MAX_ENTRIES {
                guard.retain(|_, (_, exp)| *exp > now);
                if guard.len() >= Self::SESSION_CACHE_MAX_ENTRIES {
                    guard.clear();
                }
            }
            guard.insert(
                format!("{kind}:{id}"),
                (
                    value.clone(),
                    now + std::time::Duration::from_secs(ttl_secs),
                ),
            );
        }
    }

    // --- Legacy / Records Key-Value Store Operations ---

    pub async fn get(&self, kind: &str, id: &str) -> Result<Option<Value>, DbErr> {
        let cache_ttl = match kind {
            "session" => Some(Self::SESSION_CACHE_TTL_SECS),
            "persona" | "profile" => Some(Self::SOCIAL_PROFILE_CACHE_TTL_SECS),
            _ => None,
        };
        let cache_key = format!("{kind}:{id}");
        if cache_ttl.is_some() {
            if let Ok(guard) = self.session_cache.read() {
                if let Some((cached, expires_at)) = guard.get(&cache_key) {
                    if std::time::Instant::now() < *expires_at {
                        return Ok(Some(cached.clone()));
                    }
                }
            }
        }
        let fetched = record::Entity::find_by_id((kind.to_owned(), id.to_owned()))
            .one(&self.db)
            .await?
            .map(|row| decode(&row.data))
            .transpose()?;
        if let Some(ttl) = cache_ttl {
            if let Some(ref val) = fetched {
                self.cache_record(kind, id, val, ttl);
            }
        }
        Ok(fetched)
    }

    pub async fn delete_record(&self, kind: &str, id: &str) -> Result<bool, DbErr> {
        let result = record::Entity::delete_by_id((kind.to_owned(), id.to_owned()))
            .exec(&self.db)
            .await?;
        if matches!(kind, "session" | "persona" | "profile") {
            if let Ok(mut cache) = self.session_cache.write() {
                cache.remove(&format!("{kind}:{id}"));
            }
        }
        Ok(result.rows_affected == 1)
    }

    pub async fn delete_owner_records(&self, kind: &str, owner: &str) -> Result<u64, DbErr> {
        let result = record::Entity::delete_many()
            .filter(
                Condition::all()
                    .add(record::Column::Kind.eq(kind))
                    .add(record::Column::Owner.eq(owner)),
            )
            .exec(&self.db)
            .await?;
        if let Ok(mut cache) = self.session_cache.write() {
            let prefix = format!("{kind}:");
            cache.retain(|key, _| !key.starts_with(&prefix));
        }
        Ok(result.rows_affected)
    }

    pub async fn get_many(
        &self,
        kind: &str,
        ids: &[String],
    ) -> Result<std::collections::HashMap<String, Value>, DbErr> {
        if ids.is_empty() {
            return Ok(std::collections::HashMap::new());
        }
        let rows = record::Entity::find()
            .filter(record::Column::Kind.eq(kind))
            .filter(record::Column::Id.is_in(ids.iter().cloned()))
            .all(&self.db)
            .await?;
        let mut out = std::collections::HashMap::with_capacity(rows.len());
        for row in rows {
            out.insert(row.id, decode(&row.data)?);
        }
        Ok(out)
    }

    pub async fn list(&self, kind: &str, owner: Option<&str>) -> Result<Vec<Value>, DbErr> {
        let mut query = record::Entity::find().filter(record::Column::Kind.eq(kind));
        if let Some(owner) = owner {
            query = query.filter(record::Column::Owner.eq(owner));
        }
        let rows = query.order_by_asc(record::Column::Id).all(&self.db).await?;
        rows.into_iter().map(|row| decode(&row.data)).collect()
    }

    pub async fn list_by_owners(
        &self,
        kind: &str,
        owners: &[String],
    ) -> Result<std::collections::HashMap<String, Vec<Value>>, DbErr> {
        if owners.is_empty() {
            return Ok(std::collections::HashMap::new());
        }
        let rows = record::Entity::find()
            .filter(record::Column::Kind.eq(kind))
            .filter(record::Column::Owner.is_in(owners.iter().cloned()))
            .order_by_asc(record::Column::Id)
            .all(&self.db)
            .await?;
        let mut out: std::collections::HashMap<String, Vec<Value>> =
            std::collections::HashMap::with_capacity(owners.len());
        for row in rows {
            out.entry(row.owner).or_default().push(decode(&row.data)?);
        }
        Ok(out)
    }

    /// Indexed participant lookup prevents scanning unrelated users' interests.
    pub async fn participant_records(&self, kind: &str, user: &str) -> Result<Vec<Value>, DbErr> {
        let rows = record::Entity::find()
            .filter(record::Column::Kind.eq(kind))
            .filter(
                Condition::any()
                    .add(record::Column::Owner.eq(user))
                    .add(record::Column::Peer.eq(user)),
            )
            .order_by_asc(record::Column::Id)
            .all(&self.db)
            .await?;
        rows.into_iter().map(|r| decode(&r.data)).collect()
    }

    /// Commit an interest transition and its durable notification together.
    #[allow(clippy::too_many_arguments)] // Atomic state transition and notification write set.
    pub async fn transition_with_notification(
        &self,
        id: &str,
        owner: &str,
        peer: &str,
        expected: Option<Value>,
        next: Value,
        recipient: &str,
        actor: &str,
        notification: Value,
    ) -> Result<bool, DbErr> {
        use sea_orm::sea_query::{Expr, OnConflict};
        let tx = self.db.begin().await?;
        let changed = if let Some(prior) = expected {
            record::Entity::update_many()
                .col_expr(record::Column::Data, Expr::value(next.to_string()))
                .filter(record::Column::Kind.eq("interest"))
                .filter(record::Column::Id.eq(id))
                .filter(record::Column::Data.eq(prior.to_string()))
                .exec(&tx)
                .await?
                .rows_affected
                == 1
        } else {
            match record::Entity::insert(model("interest", id, owner, peer, next))
                .on_conflict(
                    OnConflict::columns([record::Column::Kind, record::Column::Id])
                        .do_nothing()
                        .to_owned(),
                )
                .exec(&tx)
                .await
            {
                Ok(_) => true,
                Err(DbErr::RecordNotInserted) => false,
                Err(e) => return Err(e),
            }
        };
        if !changed {
            tx.rollback().await?;
            return Ok(false);
        }
        let nid = notification["id"]
            .as_str()
            .ok_or_else(|| DbErr::Custom("Notification id required".into()))?;
        record::Entity::insert(model(
            "notification",
            nid,
            recipient,
            actor,
            notification.clone(),
        ))
        .exec(&tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn put(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        peer: &str,
        data: Value,
    ) -> Result<(), DbErr> {
        use sea_orm::sea_query::OnConflict;
        let cache_copy = match kind {
            "session" => Some((data.clone(), Self::SESSION_CACHE_TTL_SECS)),
            "persona" | "profile" => Some((data.clone(), Self::SOCIAL_PROFILE_CACHE_TTL_SECS)),
            _ => None,
        };
        record::Entity::insert(model(kind, id, owner, peer, data))
            .on_conflict(
                OnConflict::columns([record::Column::Kind, record::Column::Id])
                    .update_columns([
                        record::Column::Owner,
                        record::Column::Peer,
                        record::Column::Data,
                    ])
                    .to_owned(),
            )
            .exec(&self.db)
            .await?;
        if let Some((val, ttl)) = cache_copy {
            self.cache_record(kind, id, &val, ttl);
        }
        Ok(())
    }

    pub async fn delete_owned(&self, kind: &str, id: &str, owner: &str) -> Result<bool, DbErr> {
        let result = record::Entity::delete_many()
            .filter(record::Column::Kind.eq(kind))
            .filter(record::Column::Id.eq(id))
            .filter(record::Column::Owner.eq(owner))
            .exec(&self.db)
            .await?;
        if kind == "birth_chart_revision" {
            if let Ok(mut cache) = self.session_cache.write() {
                cache.remove(&format!("{kind}:{id}"));
            }
        }
        Ok(result.rows_affected > 0)
    }

    /// Insert only if absent. The compound primary key arbitrates concurrent calls.
    pub async fn create(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        peer: &str,
        data: Value,
    ) -> Result<bool, DbErr> {
        use sea_orm::sea_query::OnConflict;
        let result = record::Entity::insert(model(kind, id, owner, peer, data))
            .on_conflict(
                OnConflict::columns([record::Column::Kind, record::Column::Id])
                    .do_nothing()
                    .to_owned(),
            )
            .exec(&self.db)
            .await;
        match result {
            Ok(_) => Ok(true),
            Err(DbErr::RecordNotInserted) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Compare the complete prior value in the UPDATE statement, preventing two
    /// recipients' state transitions from overwriting a newer state.
    pub async fn replace_if(
        &self,
        kind: &str,
        id: &str,
        expected: Value,
        next: Value,
    ) -> Result<bool, DbErr> {
        use sea_orm::sea_query::Expr;
        let result = record::Entity::update_many()
            .col_expr(record::Column::Data, Expr::value(next.to_string()))
            .filter(
                Condition::all()
                    .add(record::Column::Kind.eq(kind))
                    .add(record::Column::Id.eq(id))
                    .add(record::Column::Data.eq(expected.to_string())),
            )
            .exec(&self.db)
            .await?;
        Ok(result.rows_affected == 1)
    }

    // --- PostgreSQL Relational Identity Operations (Users) ---

    pub async fn find_user_by_id(&self, id: Uuid) -> Result<Option<User>, StoreError> {
        let model = user::Entity::find_by_id(id).one(&self.db).await?;
        Ok(model.map(|m| User {
            id: m.id,
            phone: m.phone,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    pub async fn find_user_by_phone(&self, phone: &str) -> Result<Option<User>, StoreError> {
        let model = user::Entity::find()
            .filter(user::Column::Phone.eq(phone))
            .one(&self.db)
            .await?;
        Ok(model.map(|m| User {
            id: m.id,
            phone: m.phone,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    pub async fn create_user_with_phone(
        &self,
        phone: &str,
        display_name: &str,
    ) -> Result<User, StoreError> {
        let new_user = User::new(phone);
        let active_model = user::ActiveModel {
            id: Set(new_user.id),
            phone: Set(new_user.phone.clone()),
            display_name: Set(display_name.to_owned()),
            email: Set(None),
            created_at: Set(new_user.created_at),
            updated_at: Set(new_user.updated_at),
        };
        user::Entity::insert(active_model).exec(&self.db).await?;
        Ok(new_user)
    }

    pub async fn create_user(&self, user: &User) -> Result<User, StoreError> {
        let active_model = user::ActiveModel {
            id: Set(user.id),
            phone: Set(user.phone.clone()),
            display_name: Set(String::new()),
            email: Set(None),
            created_at: Set(user.created_at),
            updated_at: Set(user.updated_at),
        };
        user::Entity::insert(active_model).exec(&self.db).await?;
        Ok(user.clone())
    }

    pub async fn ensure_user(
        &self,
        id: Uuid,
        phone: &str,
        display_name: &str,
        email: Option<&str>,
    ) -> Result<User, StoreError> {
        let now = Utc::now();
        let tx = self.db.begin().await?;

        // 1. Find any conflicting user rows claiming this phone with a different UUID
        let conflicting_users = user::Entity::find()
            .filter(user::Column::Phone.eq(phone))
            .filter(user::Column::Id.ne(id))
            .all(&tx)
            .await?;

        if !conflicting_users.is_empty() {
            return Err(StoreError::Db(DbErr::Custom(
                "Identity conflict: phone belongs to another user; manual review required".into(),
            )));
        }
        if let Some(existing) = user::Entity::find_by_id(id).one(&tx).await? {
            if existing.phone != phone {
                return Err(StoreError::Db(DbErr::Custom("Identity conflict: existing user has a different phone; manual review required".into())));
            }
            // Authentication must never overwrite an existing profile or timestamp.
            tx.commit().await?;
            return Ok(User {
                id: existing.id,
                phone: existing.phone,
                created_at: existing.created_at,
                updated_at: existing.updated_at,
            });
        }

        // 2. Upsert the canonical user
        use sea_orm::sea_query::OnConflict;
        let user_model = user::ActiveModel {
            id: Set(id),
            phone: Set(phone.to_string()),
            display_name: Set(display_name.to_string()),
            email: Set(email.map(|e| e.to_string())),
            created_at: Set(now),
            updated_at: Set(Some(now)),
        };
        user::Entity::insert(user_model)
            .on_conflict(OnConflict::column(user::Column::Id).do_nothing().to_owned())
            .exec_without_returning(&tx)
            .await?;

        tx.commit().await?;

        Ok(User {
            id,
            phone: phone.to_string(),
            created_at: now,
            updated_at: Some(now),
        })
    }

    /// Admin phone bind: free a phone claimed by a different (stray) user so it
    /// can be reassigned to the canonical account. The stray's phone is tombstoned
    /// to a unique non-number value rather than deleted, preserving the row.
    pub async fn release_phone_claim(&self, phone: &str, keep_id: Uuid) -> Result<u64, StoreError> {
        let conflicting = user::Entity::find()
            .filter(user::Column::Phone.eq(phone))
            .filter(user::Column::Id.ne(keep_id))
            .all(&self.db)
            .await?;
        let mut released = 0u64;
        for stray in conflicting {
            // phone is varchar(32); the stray's own UUID (simple form, 32 hex
            // chars) is unique and can never collide with a real E.164 number.
            let tombstone = stray.id.simple().to_string();
            let mut active: user::ActiveModel = stray.into();
            active.phone = Set(tombstone);
            user::Entity::update(active).exec(&self.db).await?;
            released += 1;
        }
        Ok(released)
    }

    /// Read which gender(s) a user is interested in ('male'/'female'/'both'),
    /// or None when unset. Queried directly so matching can gate by gender
    /// without coupling to the persona record.
    pub async fn get_user_interest(&self, id: Uuid) -> Result<Option<String>, StoreError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT interested_in FROM users WHERE id = $1",
                vec![id.into()],
            ))
            .await?;
        Ok(row
            .and_then(|r| r.try_get::<String>("", "interested_in").ok())
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty()))
    }

    /// Admin-set a user's gender interest. CURRENT_TIMESTAMP is portable across
    /// Postgres and SQLite (NOW() is not).
    pub async fn set_user_interest(&self, id: Uuid, interest: &str) -> Result<(), StoreError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE users SET interested_in = $1, updated_at = CURRENT_TIMESTAMP WHERE id = $2",
                vec![interest.to_owned().into(), id.into()],
            ))
            .await?;
        Ok(())
    }

    // --- PostgreSQL Relational Notification Operations ---

    pub async fn create_notification(&self, item: &NotificationItem) -> Result<(), StoreError> {
        let active_model = notification::ActiveModel {
            id: Set(item.id),
            user_id: Set(item.user_id),
            title: Set(item.title.clone()),
            body: Set(item.body.clone()),
            read_at: Set(item.read_at),
            created_at: Set(item.created_at),
        };
        notification::Entity::insert(active_model)
            .exec(&self.db)
            .await?;
        Ok(())
    }

    pub async fn get_notifications(
        &self,
        user_id: Uuid,
        since: Option<DateTime<Utc>>,
        limit: i64,
    ) -> Result<Vec<NotificationItem>, StoreError> {
        let mut query =
            notification::Entity::find().filter(notification::Column::UserId.eq(user_id));

        if let Some(since_time) = since {
            query = query.filter(notification::Column::CreatedAt.gt(since_time));
        }

        let limit_u64 = if limit > 0 { limit as u64 } else { 50 };
        let rows = query
            .order_by_desc(notification::Column::CreatedAt)
            .limit(limit_u64)
            .all(&self.db)
            .await?;

        Ok(rows
            .into_iter()
            .map(|r| NotificationItem {
                id: r.id,
                user_id: r.user_id,
                title: r.title,
                body: r.body,
                read_at: r.read_at,
                created_at: r.created_at,
            })
            .collect())
    }

    pub async fn mark_notifications_read(
        &self,
        user_id: Uuid,
        ids: &[Uuid],
    ) -> Result<(), StoreError> {
        self.mark_notifications_read_count(user_id, ids).await?;
        Ok(())
    }

    pub async fn mark_notifications_read_count(
        &self,
        user_id: Uuid,
        ids: &[Uuid],
    ) -> Result<u64, StoreError> {
        if ids.is_empty() {
            return Ok(0);
        }
        use sea_orm::sea_query::Expr;
        let res = notification::Entity::update_many()
            .col_expr(notification::Column::ReadAt, Expr::value(Utc::now()))
            .filter(notification::Column::UserId.eq(user_id))
            .filter(notification::Column::Id.is_in(ids.to_vec()))
            .filter(notification::Column::ReadAt.is_null())
            .exec(&self.db)
            .await?;
        Ok(res.rows_affected)
    }

    // --- PostgreSQL Outbox Pattern Operations ---

    pub async fn insert_outbox_event(&self, event: &OutboxEvent) -> Result<(), StoreError> {
        self.insert_outbox_event_tx(&self.db, event).await
    }

    pub async fn insert_outbox_event_tx<C: ConnectionTrait>(
        &self,
        db: &C,
        event: &OutboxEvent,
    ) -> Result<(), StoreError> {
        let model = outbox_event::ActiveModel {
            id: Set(event.id),
            aggregate_type: Set(event.aggregate_type.clone()),
            aggregate_id: Set(event.aggregate_id),
            event_type: Set(event.event_type.clone()),
            payload: Set(event.payload.clone()),
            created_at: Set(event.created_at),
            processed_at: Set(event.processed_at),
        };
        outbox_event::Entity::insert(model).exec(db).await?;
        Ok(())
    }

    pub async fn insert_outbox_event_mut(&mut self, event: &OutboxEvent) -> Result<(), StoreError> {
        self.insert_outbox_event(event).await
    }

    pub async fn fetch_unprocessed_outbox_events(
        &self,
        limit: i64,
    ) -> Result<Vec<OutboxEvent>, StoreError> {
        let limit_u64 = if limit > 0 { limit as u64 } else { 50 };
        let rows = outbox_event::Entity::find()
            .filter(outbox_event::Column::ProcessedAt.is_null())
            .order_by_asc(outbox_event::Column::CreatedAt)
            .limit(limit_u64)
            .all(&self.db)
            .await?;

        Ok(rows
            .into_iter()
            .map(|r| OutboxEvent {
                id: r.id,
                aggregate_type: r.aggregate_type,
                aggregate_id: r.aggregate_id,
                event_type: r.event_type,
                payload: r.payload,
                created_at: r.created_at,
                processed_at: r.processed_at,
            })
            .collect())
    }

    pub async fn mark_outbox_event_processed(&self, id: Uuid) -> Result<(), StoreError> {
        use sea_orm::sea_query::Expr;
        outbox_event::Entity::update_many()
            .col_expr(outbox_event::Column::ProcessedAt, Expr::value(Utc::now()))
            .filter(outbox_event::Column::Id.eq(id))
            .exec(&self.db)
            .await?;
        Ok(())
    }

    pub async fn mark_outbox_realtime_delivered(&self, id: Uuid) -> Result<(), DbErr> {
        let backend = self.db.get_database_backend();
        let sql = if backend == sea_orm::DatabaseBackend::Postgres {
            "UPDATE outbox_events SET payload = jsonb_set(payload, '{realtime_delivered}', 'true'::jsonb, true) WHERE id = $1 AND processed_at IS NULL"
        } else {
            "UPDATE outbox_events SET payload = json_set(payload, '$.realtime_delivered', json('true')) WHERE id = $1 AND processed_at IS NULL"
        };
        self.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                sql,
                vec![id.into()],
            ))
            .await?;
        Ok(())
    }

    pub async fn save_notification_with_outbox(
        &self,
        notification: &NotificationItem,
        outbox: &OutboxEvent,
    ) -> Result<(), StoreError> {
        use sea_orm::sea_query::OnConflict;
        let tx = self.db.begin().await?;
        let mock = crate::mock_users::find_mock_user_by_id(&notification.user_id);
        let placeholder_phone = mock
            .as_ref()
            .map(|m| m.phone.clone())
            .unwrap_or_else(|| notification.user_id.simple().to_string());
        let placeholder_name = mock
            .as_ref()
            .map(|m| m.display_name.clone())
            .unwrap_or_default();
        let placeholder_email = mock.as_ref().map(|m| m.email.clone());

        let user_placeholder = user::ActiveModel {
            id: Set(notification.user_id),
            phone: Set(placeholder_phone),
            display_name: Set(placeholder_name),
            email: Set(placeholder_email),
            created_at: Set(notification.created_at),
            updated_at: Set(None),
        };
        user::Entity::insert(user_placeholder)
            .on_conflict(OnConflict::column(user::Column::Id).do_nothing().to_owned())
            .exec_without_returning(&tx)
            .await?;

        let notif_model = notification::ActiveModel {
            id: Set(notification.id),
            user_id: Set(notification.user_id),
            title: Set(notification.title.clone()),
            body: Set(notification.body.clone()),
            read_at: Set(notification.read_at),
            created_at: Set(notification.created_at),
        };
        notification::Entity::insert(notif_model).exec(&tx).await?;

        let outbox_model = outbox_event::ActiveModel {
            id: Set(outbox.id),
            aggregate_type: Set(outbox.aggregate_type.clone()),
            aggregate_id: Set(outbox.aggregate_id),
            event_type: Set(outbox.event_type.clone()),
            payload: Set(outbox.payload.clone()),
            created_at: Set(outbox.created_at),
            processed_at: Set(outbox.processed_at),
        };
        outbox_event::Entity::insert(outbox_model).exec(&tx).await?;
        tx.commit().await?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl UserStorePort for Store {
    async fn get_user_by_id(&self, id: Uuid) -> Result<Option<User>, DomainError> {
        self.find_user_by_id(id).await.map_err(Into::into)
    }

    async fn get_user_by_phone(&self, phone: &str) -> Result<Option<User>, DomainError> {
        self.find_user_by_phone(phone).await.map_err(Into::into)
    }

    async fn create_user(&self, user: &User) -> Result<User, DomainError> {
        self.create_user(user).await.map_err(Into::into)
    }
}

#[async_trait::async_trait]
impl NotificationStorePort for Store {
    async fn list_notifications(
        &self,
        user_id: Uuid,
        since: Option<&str>,
        limit: usize,
    ) -> Result<Vec<NotificationItem>, DomainError> {
        let since_dt = since.and_then(|s| {
            chrono::DateTime::parse_from_rfc3339(s)
                .ok()
                .map(|dt| dt.with_timezone(&Utc))
        });
        self.get_notifications(user_id, since_dt, limit as i64)
            .await
            .map_err(Into::into)
    }

    async fn mark_notifications_read(
        &self,
        user_id: Uuid,
        ids: &[Uuid],
    ) -> Result<u64, DomainError> {
        self.mark_notifications_read_count(user_id, ids)
            .await
            .map_err(Into::into)
    }

    async fn create_notification(
        &self,
        notification: &NotificationItem,
    ) -> Result<(), DomainError> {
        self.create_notification(notification)
            .await
            .map_err(Into::into)
    }
}

#[async_trait::async_trait]
impl OutboxStorePort for Store {
    async fn enqueue_outbox_event(&self, event: &OutboxEvent) -> Result<(), DomainError> {
        self.insert_outbox_event(event).await.map_err(Into::into)
    }

    async fn fetch_pending_outbox_events(
        &self,
        limit: usize,
    ) -> Result<Vec<OutboxEvent>, DomainError> {
        self.fetch_unprocessed_outbox_events(limit as i64)
            .await
            .map_err(Into::into)
    }

    async fn mark_outbox_event_processed(&self, id: Uuid) -> Result<(), DomainError> {
        self.mark_outbox_event_processed(id)
            .await
            .map_err(Into::into)
    }

    async fn save_notification_with_outbox(
        &self,
        notification: &NotificationItem,
        outbox: &OutboxEvent,
    ) -> Result<(), DomainError> {
        self.save_notification_with_outbox(notification, outbox)
            .await
            .map_err(Into::into)
    }
}

fn model(kind: &str, id: &str, owner: &str, peer: &str, data: Value) -> record::ActiveModel {
    let created_at = data
        .get("created_at")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    record::Model {
        kind: kind.to_owned(),
        id: id.to_owned(),
        owner: owner.to_owned(),
        peer: peer.to_owned(),
        data: data.to_string(),
        created_at,
    }
    .into_active_model()
}

fn decode(data: &str) -> Result<Value, DbErr> {
    serde_json::from_str(data)
        .map_err(|error| DbErr::Custom(format!("invalid stored JSON: {error}")))
}
