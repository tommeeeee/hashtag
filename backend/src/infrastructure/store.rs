//! Durable SeaORM repository shared by SQLite development and PostgreSQL deployments.
//!
//! `kind` is the logical collection; `(kind, id)` is its unique key. All writes use
//! database constraints, so independent API processes share the same authority.
use crate::application::ports::{NotificationStorePort, OutboxStorePort, UserStorePort};
use crate::domain::{
    entities::{NotificationItem, OutboxEvent, User},
    error::{AppError, DomainError},
    rag_chunks::{ChunkAspect, HardFilterMetadata, ProfileChunk},
};
use chrono::{DateTime, Utc};
use sea_orm::{
    ColumnTrait, Condition, ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbErr,
    EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, QuerySelect, Set, Statement,
    TransactionTrait,
};
use serde_json::Value;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("Database error: {0}")]
    Db(#[from] DbErr),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Serialization error: {0}")]
    Serialization(String),
    #[error("Store error: {0}")]
    Custom(String),
}

impl From<StoreError> for AppError {
    fn from(err: StoreError) -> Self {
        AppError(crate::domain::error::ErrorKind::Internal, err.to_string())
    }
}

impl From<StoreError> for DomainError {
    fn from(err: StoreError) -> Self {
        DomainError::StorageError(err.to_string())
    }
}

pub mod record {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "records")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub kind: String,
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub owner: String,
        pub peer: String,
        /// Canonical JSON text supports portable atomic compare-and-swap.
        pub data: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}
    impl ActiveModelBehavior for ActiveModel {}
}

pub mod user {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "users")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        #[sea_orm(unique)]
        pub phone: String,
        pub display_name: String,
        pub email: Option<String>,
        pub created_at: DateTimeUtc,
        pub updated_at: Option<DateTimeUtc>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {
        #[sea_orm(has_many = "super::notification::Entity")]
        Notifications,
    }

    impl Related<super::notification::Entity> for Entity {
        fn to() -> RelationDef {
            Relation::Notifications.def()
        }
    }

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod notification {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "notifications")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub user_id: Uuid,
        pub title: String,
        pub body: String,
        pub read_at: Option<DateTimeUtc>,
        pub created_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {
        #[sea_orm(
            belongs_to = "super::user::Entity",
            from = "Column::UserId",
            to = "super::user::Column::Id"
        )]
        User,
    }

    impl Related<super::user::Entity> for Entity {
        fn to() -> RelationDef {
            Relation::User.def()
        }
    }

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod outbox_event {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
    #[sea_orm(table_name = "outbox_events")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub aggregate_type: String,
        pub aggregate_id: Uuid,
        pub event_type: String,
        pub payload: Json,
        pub created_at: DateTimeUtc,
        pub processed_at: Option<DateTimeUtc>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

#[derive(Clone)]
pub struct Store {
    pub db: DatabaseConnection,
    pub vector_db: Option<DatabaseConnection>,
}

impl Store {
    pub fn vector_conn(&self) -> &DatabaseConnection {
        self.vector_db.as_ref().unwrap_or(&self.db)
    }

    pub async fn connect(url: &str) -> Result<Self, DbErr> {
        let mut options = ConnectOptions::new(url.to_owned());
        // Bound per-process pool use. SQLite uses one connection for :memory: URLs.
        options
            .max_connections(if url.starts_with("sqlite:") { 1 } else { 16 })
            .min_connections(1)
            .connect_timeout(Duration::from_secs(10))
            .acquire_timeout(Duration::from_secs(30))
            .idle_timeout(Duration::from_secs(300))
            .sqlx_logging(false);
        let db = Database::connect(options).await?;
        if url.starts_with("sqlite:") {
            db.execute(Statement::from_string(
                db.get_database_backend(),
                "PRAGMA busy_timeout = 10000".to_owned(),
            ))
            .await?;
            if !url.contains(":memory:") {
                let _ = db
                    .execute(Statement::from_string(
                        db.get_database_backend(),
                        "PRAGMA journal_mode = WAL".to_owned(),
                    ))
                    .await;
            }
        }

        let vector_db = if let Ok(vec_url) = std::env::var("VECTOR_DATABASE_URL") {
            let trimmed = vec_url.trim();
            if !trimmed.is_empty() && trimmed != url && !url.starts_with("sqlite:") {
                let mut vec_opts = ConnectOptions::new(trimmed.to_owned());
                vec_opts
                    .max_connections(16)
                    .min_connections(1)
                    .connect_timeout(Duration::from_secs(10))
                    .acquire_timeout(Duration::from_secs(30))
                    .idle_timeout(Duration::from_secs(300))
                    .sqlx_logging(false);
                Database::connect(vec_opts).await.ok()
            } else {
                None
            }
        } else {
            None
        };

        let store = Self { db, vector_db };
        store.migrate().await?;
        Ok(store)
    }

    pub async fn in_memory() -> Result<Self, DbErr> {
        Self::connect("sqlite::memory:").await
    }

    async fn migrate(&self) -> Result<(), DbErr> {
        // Portable SQL deliberately avoids vendor-specific JSON storage. Schema
        // creation is idempotent for local startup; deploy migrations before replicas.
        let migration = without_sql_comments(include_str!("../../migrations/001_records.sql"));
        for sql in migration.split(';') {
            let trimmed = sql.trim();
            if !trimmed.is_empty() {
                let sql_stmt = if self.db.get_database_backend() == sea_orm::DatabaseBackend::Sqlite
                {
                    trimmed
                        .replace("DEFAULT NOW()", "DEFAULT CURRENT_TIMESTAMP")
                        .replace("default now()", "default CURRENT_TIMESTAMP")
                } else {
                    trimmed.to_owned()
                };
                self.db
                    .execute(Statement::from_string(
                        self.db.get_database_backend(),
                        sql_stmt,
                    ))
                    .await?;
            }
        }
        let migration =
            without_sql_comments(include_str!("../../migrations/004_match_impressions.sql"));
        for sql in migration.split(';') {
            let trimmed = sql.trim();
            if !trimmed.is_empty() {
                let sql_stmt = if self.db.get_database_backend() == sea_orm::DatabaseBackend::Sqlite
                {
                    trimmed.replace("DEFAULT NOW()", "DEFAULT CURRENT_TIMESTAMP")
                } else {
                    trimmed.to_owned()
                };
                self.db
                    .execute(Statement::from_string(
                        self.db.get_database_backend(),
                        sql_stmt,
                    ))
                    .await?;
            }
        }
        let migration = without_sql_comments(include_str!("../../migrations/005_media_assets.sql"));
        for sql in migration.split(';') {
            let trimmed = sql.trim();
            if !trimmed.is_empty() {
                let sql_stmt = if self.db.get_database_backend() == sea_orm::DatabaseBackend::Sqlite
                {
                    trimmed
                        .replace("DEFAULT NOW()", "DEFAULT CURRENT_TIMESTAMP")
                        .replace("default now()", "default CURRENT_TIMESTAMP")
                } else {
                    trimmed.to_owned()
                };
                self.db
                    .execute(Statement::from_string(
                        self.db.get_database_backend(),
                        sql_stmt,
                    ))
                    .await?;
            }
        }
        if self.db.get_database_backend() == sea_orm::DatabaseBackend::Postgres {
            let migration = without_sql_comments(include_str!("../../migrations/002_pgvector.sql"));
            for sql in migration.split(';') {
                if !sql.trim().is_empty() {
                    self.db
                        .execute(Statement::from_string(
                            self.db.get_database_backend(),
                            sql.to_owned(),
                        ))
                        .await?;
                }
            }
            let migration_003 =
                without_sql_comments(include_str!("../../migrations/003_rag_profile_chunks.sql"));
            for sql in migration_003.split(';') {
                let trimmed = sql.trim();
                if !trimmed.is_empty() {
                    self.db
                        .execute(Statement::from_string(
                            self.db.get_database_backend(),
                            trimmed.to_owned(),
                        ))
                        .await?;
                }
            }
            if let Some(ref vdb) = self.vector_db {
                if vdb.get_database_backend() == sea_orm::DatabaseBackend::Postgres {
                    for m in [
                        include_str!("../../migrations/001_records.sql"),
                        include_str!("../../migrations/002_pgvector.sql"),
                        include_str!("../../migrations/003_rag_profile_chunks.sql"),
                    ] {
                        for sql in without_sql_comments(m).split(';') {
                            let trimmed = sql.trim();
                            if !trimmed.is_empty() {
                                let _ = vdb
                                    .execute(Statement::from_string(
                                        vdb.get_database_backend(),
                                        trimmed.to_owned(),
                                    ))
                                    .await;
                            }
                        }
                    }
                }
            }
        } else if self.db.get_database_backend() == sea_orm::DatabaseBackend::Sqlite {
            let sqlite_schema = r#"
CREATE TABLE IF NOT EXISTS user_profile_chunks (
    chunk_id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    aspect VARCHAR(50) NOT NULL,
    contextual_text TEXT NOT NULL,
    raw_text TEXT NOT NULL,
    hashtags TEXT NOT NULL DEFAULT '[]',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    embedding TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_user_aspect
    ON user_profile_chunks(user_id, aspect);
CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_aspect
    ON user_profile_chunks(aspect);
"#;
            for sql in sqlite_schema.split(';') {
                let trimmed = sql.trim();
                if !trimmed.is_empty() {
                    self.db
                        .execute(Statement::from_string(
                            self.db.get_database_backend(),
                            trimmed.to_owned(),
                        ))
                        .await?;
                }
            }
        }
        Ok(())
    }

    // --- Legacy / Records Key-Value Store Operations ---

    pub async fn get(&self, kind: &str, id: &str) -> Result<Option<Value>, DbErr> {
        record::Entity::find_by_id((kind.to_owned(), id.to_owned()))
            .one(&self.db)
            .await?
            .map(|row| decode(&row.data))
            .transpose()
    }

    pub async fn list(&self, kind: &str, owner: Option<&str>) -> Result<Vec<Value>, DbErr> {
        let mut query = record::Entity::find().filter(record::Column::Kind.eq(kind));
        if let Some(owner) = owner {
            query = query.filter(record::Column::Owner.eq(owner));
        }
        let rows = query.order_by_asc(record::Column::Id).all(&self.db).await?;
        rows.into_iter().map(|row| decode(&row.data)).collect()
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
        Ok(())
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

    pub async fn save_notification_with_outbox(
        &self,
        notification: &NotificationItem,
        outbox: &OutboxEvent,
    ) -> Result<(), StoreError> {
        use sea_orm::sea_query::OnConflict;
        let tx = self.db.begin().await?;
        let user_placeholder = user::ActiveModel {
            id: Set(notification.user_id),
            phone: Set(format!("uid:{}", notification.user_id)),
            display_name: Set(String::new()),
            email: Set(None),
            created_at: Set(notification.created_at),
            updated_at: Set(None),
        };
        let _ = user::Entity::insert(user_placeholder)
            .on_conflict(OnConflict::column(user::Column::Id).do_nothing().to_owned())
            .exec(&tx)
            .await;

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

    // --- PostgreSQL & Multi-Aspect Profile Chunks Operations ---

    pub async fn save_profile_chunk(&self, chunk: &ProfileChunk) -> Result<(), StoreError> {
        self.save_profile_chunk_tx(&self.db, chunk).await
    }

    pub async fn save_profile_chunk_tx<C: ConnectionTrait>(
        &self,
        db: &C,
        chunk: &ProfileChunk,
    ) -> Result<(), StoreError> {
        let backend = self.db.get_database_backend();
        let hashtags_json =
            serde_json::to_string(&chunk.hashtags).unwrap_or_else(|_| "[]".to_string());
        let metadata_json =
            serde_json::to_string(&chunk.metadata).unwrap_or_else(|_| "{}".to_string());
        let embedding_str: Option<String> = chunk.embedding.as_ref().map(|v| {
            let str_vec: Vec<String> = v.iter().map(|f| f.to_string()).collect();
            format!("[{}]", str_vec.join(","))
        });

        if backend == sea_orm::DatabaseBackend::Postgres {
            let sql = r#"
                INSERT INTO user_profile_chunks (
                    chunk_id, user_id, aspect, contextual_text, raw_text,
                    hashtags, metadata_json, embedding, updated_at
                ) VALUES (
                    $1, $2, $3, $4, $5,
                    (SELECT COALESCE(array_agg(x), '{}'::text[]) FROM json_array_elements_text($6::json) t(x)),
                    $7::jsonb,
                    CASE WHEN $8 IS NULL OR $8 = '' THEN NULL ELSE $8::vector END,
                    NOW()
                )
                ON CONFLICT (chunk_id) DO UPDATE SET
                    user_id = EXCLUDED.user_id,
                    aspect = EXCLUDED.aspect,
                    contextual_text = EXCLUDED.contextual_text,
                    raw_text = EXCLUDED.raw_text,
                    hashtags = EXCLUDED.hashtags,
                    metadata_json = EXCLUDED.metadata_json,
                    embedding = EXCLUDED.embedding,
                    updated_at = NOW();
            "#;
            let stmt = Statement::from_sql_and_values(
                backend,
                sql,
                vec![
                    chunk.chunk_id.clone().into(),
                    chunk.user_id.clone().into(),
                    chunk.aspect.as_str().into(),
                    chunk.contextual_text.clone().into(),
                    chunk.raw_text.clone().into(),
                    hashtags_json.into(),
                    metadata_json.into(),
                    embedding_str.into(),
                ],
            );
            db.execute(stmt).await?;
        } else {
            let sql = r#"
                INSERT INTO user_profile_chunks (
                    chunk_id, user_id, aspect, contextual_text, raw_text,
                    hashtags, metadata_json, embedding, updated_at
                ) VALUES (
                    $1, $2, $3, $4, $5, $6, $7, $8, CURRENT_TIMESTAMP
                )
                ON CONFLICT (chunk_id) DO UPDATE SET
                    user_id = excluded.user_id,
                    aspect = excluded.aspect,
                    contextual_text = excluded.contextual_text,
                    raw_text = excluded.raw_text,
                    hashtags = excluded.hashtags,
                    metadata_json = excluded.metadata_json,
                    embedding = excluded.embedding,
                    updated_at = CURRENT_TIMESTAMP;
            "#;
            let stmt = Statement::from_sql_and_values(
                backend,
                sql,
                vec![
                    chunk.chunk_id.clone().into(),
                    chunk.user_id.clone().into(),
                    chunk.aspect.as_str().into(),
                    chunk.contextual_text.clone().into(),
                    chunk.raw_text.clone().into(),
                    hashtags_json.into(),
                    metadata_json.into(),
                    embedding_str.into(),
                ],
            );
            db.execute(stmt).await?;
        }
        Ok(())
    }

    pub async fn save_profile_chunks(&self, chunks: &[ProfileChunk]) -> Result<(), StoreError> {
        let tx = self.db.begin().await?;
        for chunk in chunks {
            self.save_profile_chunk_tx(&tx, chunk).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_profile_chunk(
        &self,
        chunk_id: &str,
    ) -> Result<Option<ProfileChunk>, StoreError> {
        let backend = self.db.get_database_backend();
        let base_sql = select_chunks_sql(backend);
        let sql = format!("{base_sql} WHERE chunk_id = $1");
        let stmt = Statement::from_sql_and_values(backend, sql, vec![chunk_id.to_string().into()]);
        let rows = self.db.query_all(stmt).await?;
        if let Some(row) = rows.first() {
            Ok(Some(map_row_to_profile_chunk(row)?))
        } else {
            Ok(None)
        }
    }

    pub async fn get_profile_chunks_by_user(
        &self,
        user_id: &str,
    ) -> Result<Vec<ProfileChunk>, StoreError> {
        let backend = self.db.get_database_backend();
        let base_sql = select_chunks_sql(backend);
        let sql = format!("{base_sql} WHERE user_id = $1 ORDER BY chunk_id ASC");
        let stmt = Statement::from_sql_and_values(backend, sql, vec![user_id.to_string().into()]);
        let rows = self.db.query_all(stmt).await?;
        rows.iter().map(map_row_to_profile_chunk).collect()
    }

    pub async fn get_profile_chunk_by_aspect(
        &self,
        user_id: &str,
        aspect: ChunkAspect,
    ) -> Result<Option<ProfileChunk>, StoreError> {
        let backend = self.db.get_database_backend();
        let base_sql = select_chunks_sql(backend);
        let sql = format!("{base_sql} WHERE user_id = $1 AND aspect = $2");
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![user_id.to_string().into(), aspect.as_str().into()],
        );
        let rows = self.db.query_all(stmt).await?;
        if let Some(row) = rows.first() {
            Ok(Some(map_row_to_profile_chunk(row)?))
        } else {
            Ok(None)
        }
    }

    pub async fn get_chunks_by_aspect(
        &self,
        aspect: ChunkAspect,
        limit: usize,
    ) -> Result<Vec<ProfileChunk>, StoreError> {
        let backend = self.db.get_database_backend();
        let base_sql = select_chunks_sql(backend);
        let limit_val = if limit > 0 { limit as u64 } else { 50 };
        let sql = format!("{base_sql} WHERE aspect = $1 ORDER BY created_at DESC LIMIT $2");
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![aspect.as_str().into(), limit_val.into()],
        );
        let rows = self.db.query_all(stmt).await?;
        rows.iter().map(map_row_to_profile_chunk).collect()
    }

    pub async fn delete_profile_chunks_by_user(&self, user_id: &str) -> Result<u64, StoreError> {
        let backend = self.db.get_database_backend();
        let sql = "DELETE FROM user_profile_chunks WHERE user_id = $1";
        let stmt = Statement::from_sql_and_values(backend, sql, vec![user_id.to_string().into()]);
        let res = self.db.execute(stmt).await?;
        Ok(res.rows_affected())
    }

    pub async fn count_profile_chunks(&self) -> Result<u64, StoreError> {
        let backend = self.db.get_database_backend();
        let sql = "SELECT COUNT(*) AS count FROM user_profile_chunks";
        let stmt = Statement::from_string(backend, sql);
        let rows = self.db.query_all(stmt).await?;
        if let Some(row) = rows.first() {
            let count: i64 = row.try_get("", "count").unwrap_or(0);
            Ok(count as u64)
        } else {
            Ok(0)
        }
    }

    pub async fn find_chunks_by_hashtags(
        &self,
        hashtags: &[String],
        limit: usize,
    ) -> Result<Vec<ProfileChunk>, StoreError> {
        if hashtags.is_empty() {
            return Ok(Vec::new());
        }
        let backend = self.db.get_database_backend();
        let limit_val = if limit > 0 { limit as u64 } else { 50 };

        if backend == sea_orm::DatabaseBackend::Postgres {
            let tags_json = serde_json::to_string(hashtags).unwrap_or_else(|_| "[]".to_string());
            let sql = r#"
                SELECT chunk_id, user_id, aspect, contextual_text, raw_text,
                       array_to_json(hashtags)::text AS hashtags,
                       metadata_json::text AS metadata_json,
                       embedding::text AS embedding
                FROM user_profile_chunks
                WHERE hashtags && (SELECT COALESCE(array_agg(x), '{}'::text[]) FROM json_array_elements_text($1::json) t(x))
                ORDER BY created_at DESC
                LIMIT $2
            "#;
            let stmt = Statement::from_sql_and_values(
                backend,
                sql,
                vec![tags_json.into(), limit_val.into()],
            );
            let rows = self.db.query_all(stmt).await?;
            rows.iter().map(map_row_to_profile_chunk).collect()
        } else {
            // SQLite fallback: retrieve chunks and filter by hashtag overlap
            let base_sql = select_chunks_sql(backend);
            let sql = format!("{base_sql} ORDER BY created_at DESC LIMIT $1");
            let stmt = Statement::from_sql_and_values(backend, sql, vec![(limit_val * 4).into()]);
            let rows = self.db.query_all(stmt).await?;
            let mut matches = Vec::new();
            for row in rows {
                let chunk = map_row_to_profile_chunk(&row)?;
                if chunk.hashtags.iter().any(|h| {
                    hashtags
                        .iter()
                        .any(|query_tag| query_tag.eq_ignore_ascii_case(h))
                }) {
                    matches.push(chunk);
                    if matches.len() >= limit {
                        break;
                    }
                }
            }
            Ok(matches)
        }
    }

    pub async fn find_chunks_with_filters(
        &self,
        aspect: Option<ChunkAspect>,
        target_gender: Option<&str>,
        min_age: Option<u8>,
        max_age: Option<u8>,
        location: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ProfileChunk>, StoreError> {
        let backend = self.db.get_database_backend();
        let limit_val = if limit > 0 { limit as u64 } else { 50 };
        let aspect_str = aspect.map(|a| a.as_str().to_string()).unwrap_or_default();
        let gender_str = target_gender.unwrap_or_default().to_string();
        let loc_str = location.unwrap_or_default().to_string();
        let min_age_val = min_age.unwrap_or(0) as i32;
        let max_age_val = max_age.unwrap_or(120) as i32;

        if backend == sea_orm::DatabaseBackend::Postgres {
            let sql = r#"
                SELECT chunk_id, user_id, aspect, contextual_text, raw_text,
                       array_to_json(hashtags)::text AS hashtags,
                       metadata_json::text AS metadata_json,
                       embedding::text AS embedding
                FROM user_profile_chunks
                WHERE ($1 = '' OR aspect = $1)
                  AND ($2 = '' OR metadata_json->>'target_gender' = $2)
                  AND ($3 = 0 OR COALESCE((metadata_json->>'max_age')::int, 120) >= $3)
                  AND ($4 = 120 OR COALESCE((metadata_json->>'min_age')::int, 0) <= $4)
                  AND ($5 = '' OR lower(metadata_json->>'location') LIKE lower('%' || $5 || '%'))
                ORDER BY created_at DESC
                LIMIT $6
            "#;
            let stmt = Statement::from_sql_and_values(
                backend,
                sql,
                vec![
                    aspect_str.into(),
                    gender_str.into(),
                    min_age_val.into(),
                    max_age_val.into(),
                    loc_str.into(),
                    limit_val.into(),
                ],
            );
            let rows = self.db.query_all(stmt).await?;
            rows.iter().map(map_row_to_profile_chunk).collect()
        } else {
            let base_sql = select_chunks_sql(backend);
            let sql = format!("{base_sql} ORDER BY created_at DESC LIMIT $1");
            let stmt = Statement::from_sql_and_values(backend, sql, vec![(limit_val * 4).into()]);
            let rows = self.db.query_all(stmt).await?;
            let mut matches = Vec::new();
            for row in rows {
                let chunk = map_row_to_profile_chunk(&row)?;
                if let Some(ref a) = aspect {
                    if chunk.aspect != *a {
                        continue;
                    }
                }
                if let Some(gender) = target_gender {
                    if let Some(target) = chunk.metadata.target_gender {
                        if !target.as_str().eq_ignore_ascii_case(gender) {
                            continue;
                        }
                    }
                }
                if let Some(min) = min_age {
                    if let Some(chunk_max) = chunk.metadata.max_age {
                        if chunk_max < min {
                            continue;
                        }
                    }
                }
                if let Some(max) = max_age {
                    if let Some(chunk_min) = chunk.metadata.min_age {
                        if chunk_min > max {
                            continue;
                        }
                    }
                }
                if let Some(loc) = location {
                    if let Some(ref chunk_loc) = chunk.metadata.location {
                        if !chunk_loc.to_lowercase().contains(&loc.to_lowercase()) {
                            continue;
                        }
                    }
                }
                matches.push(chunk);
                if matches.len() >= limit {
                    break;
                }
            }
            Ok(matches)
        }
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
    record::Model {
        kind: kind.to_owned(),
        id: id.to_owned(),
        owner: owner.to_owned(),
        peer: peer.to_owned(),
        data: data.to_string(),
    }
    .into_active_model()
}

fn decode(data: &str) -> Result<Value, DbErr> {
    serde_json::from_str(data)
        .map_err(|error| DbErr::Custom(format!("invalid stored JSON: {error}")))
}

fn without_sql_comments(sql: &str) -> String {
    sql.lines()
        .filter(|line| !line.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn select_chunks_sql(backend: sea_orm::DatabaseBackend) -> &'static str {
    if backend == sea_orm::DatabaseBackend::Postgres {
        "SELECT chunk_id, user_id, aspect, contextual_text, raw_text, \
                array_to_json(hashtags)::text AS hashtags, \
                metadata_json::text AS metadata_json, \
                embedding::text AS embedding \
         FROM user_profile_chunks"
    } else {
        "SELECT chunk_id, user_id, aspect, contextual_text, raw_text, \
                hashtags, \
                metadata_json, \
                embedding \
         FROM user_profile_chunks"
    }
}

fn parse_hashtags_string(s: &str) -> Vec<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.starts_with('[') {
        if let Ok(tags) = serde_json::from_str::<Vec<String>>(trimmed) {
            return tags;
        }
    }
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        let inner = &trimmed[1..trimmed.len() - 1];
        return inner
            .split(',')
            .map(|item| item.trim().trim_matches('"').to_string())
            .filter(|item| !item.is_empty())
            .collect();
    }
    trimmed
        .split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

fn parse_embedding_string(s: &str) -> Option<Vec<f32>> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return None;
    }
    let inner = trimmed.trim_start_matches('[').trim_end_matches(']');
    let floats: Vec<f32> = inner
        .split(',')
        .filter_map(|val| val.trim().parse::<f32>().ok())
        .collect();
    if floats.is_empty() {
        None
    } else {
        Some(floats)
    }
}

fn map_row_to_profile_chunk(row: &sea_orm::QueryResult) -> Result<ProfileChunk, StoreError> {
    let chunk_id = row
        .try_get::<String>("", "chunk_id")
        .map_err(|e| StoreError::Custom(format!("failed to read chunk_id: {e}")))?;
    let user_id = row
        .try_get::<String>("", "user_id")
        .map_err(|e| StoreError::Custom(format!("failed to read user_id: {e}")))?;
    let aspect_str = row
        .try_get::<String>("", "aspect")
        .map_err(|e| StoreError::Custom(format!("failed to read aspect: {e}")))?;
    let contextual_text = row
        .try_get::<String>("", "contextual_text")
        .map_err(|e| StoreError::Custom(format!("failed to read contextual_text: {e}")))?;
    let raw_text = row
        .try_get::<String>("", "raw_text")
        .map_err(|e| StoreError::Custom(format!("failed to read raw_text: {e}")))?;
    let hashtags_str = row.try_get::<String>("", "hashtags").unwrap_or_default();
    let metadata_str = row
        .try_get::<String>("", "metadata_json")
        .unwrap_or_default();
    let embedding_opt = row
        .try_get::<Option<String>>("", "embedding")
        .unwrap_or(None);

    let aspect = match aspect_str.as_str() {
        "lifestyle_hobbies" => ChunkAspect::LifestyleHobbies,
        "personality_values" => ChunkAspect::PersonalityValues,
        "ideal_partner_criteria" => ChunkAspect::IdealPartnerCriteria,
        "synthesized_persona_tags" => ChunkAspect::SynthesizedPersonaTags,
        _ => ChunkAspect::LifestyleHobbies,
    };

    let hashtags = parse_hashtags_string(&hashtags_str);
    let metadata = serde_json::from_str::<HardFilterMetadata>(&metadata_str).unwrap_or_default();
    let embedding = embedding_opt.as_deref().and_then(parse_embedding_string);

    Ok(ProfileChunk {
        chunk_id,
        user_id,
        aspect,
        contextual_text,
        raw_text,
        hashtags,
        metadata,
        embedding,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn uniqueness_and_compare_swap_are_database_atomic() {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        let pending = json!({"status":"pending"});
        assert!(store
            .create("interest", "a:b", "a", "b", pending.clone())
            .await
            .unwrap());
        assert!(!store
            .create("interest", "a:b", "a", "b", pending.clone())
            .await
            .unwrap());
        assert!(store
            .replace_if(
                "interest",
                "a:b",
                pending.clone(),
                json!({"status":"accepted"})
            )
            .await
            .unwrap());
        assert!(!store
            .replace_if("interest", "a:b", pending, json!({"status":"rejected"}))
            .await
            .unwrap());
        assert_eq!(
            store.get("interest", "a:b").await.unwrap(),
            Some(json!({"status":"accepted"}))
        );
        assert_eq!(store.list("interest", Some("a")).await.unwrap().len(), 1);
        assert!(store.list("interest", Some("b")).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_user_persistence_by_phone() {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        let phone = "+66891234567";
        let display_name = "Test User";

        let not_found = store.find_user_by_phone(phone).await.unwrap();
        assert!(not_found.is_none());

        let created = store
            .create_user_with_phone(phone, display_name)
            .await
            .unwrap();
        assert_eq!(created.phone, phone);

        let found = store.find_user_by_phone(phone).await.unwrap();
        assert!(found.is_some());
        let found_user = found.unwrap();
        assert_eq!(found_user.id, created.id);
        assert_eq!(found_user.phone, phone);

        let by_id = store.find_user_by_id(created.id).await.unwrap();
        assert!(by_id.is_some());
        assert_eq!(by_id.unwrap().phone, phone);
    }

    #[tokio::test]
    async fn test_notification_persistence_and_read_tracking() {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        let user = store
            .create_user_with_phone("+66811112222", "Alice")
            .await
            .unwrap();

        let notif1 = NotificationItem::new(user.id, "Title 1", "Body 1");
        let notif2 = NotificationItem::new(user.id, "Title 2", "Body 2");

        store.create_notification(&notif1).await.unwrap();
        store.create_notification(&notif2).await.unwrap();

        let list = store.get_notifications(user.id, None, 10).await.unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|n| n.user_id == user.id && !n.is_read()));

        // Mark notif1 as read
        store
            .mark_notifications_read(user.id, &[notif1.id])
            .await
            .unwrap();

        let list_after = store.get_notifications(user.id, None, 10).await.unwrap();
        let read_item = list_after.iter().find(|n| n.id == notif1.id).unwrap();
        assert!(read_item.is_read());
        let unread_item = list_after.iter().find(|n| n.id == notif2.id).unwrap();
        assert!(!unread_item.is_read());
    }

    #[tokio::test]
    async fn test_outbox_events_lifecycle() {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        let agg_id = Uuid::new_v4();
        let event = OutboxEvent::new(
            "interest",
            agg_id,
            "interest.created",
            json!({"sender_id": "u1", "recipient_id": "u2"}),
        );

        store.insert_outbox_event(&event).await.unwrap();

        let pending = store.fetch_unprocessed_outbox_events(10).await.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, event.id);
        assert_eq!(pending[0].event_type, "interest.created");
        assert!(!pending[0].is_processed());

        // Mark processed
        store.mark_outbox_event_processed(event.id).await.unwrap();

        let pending_after = store.fetch_unprocessed_outbox_events(10).await.unwrap();
        assert!(pending_after.is_empty());
    }

    #[tokio::test]
    async fn test_save_notification_with_outbox_transactional() {
        let store = Store::connect("sqlite::memory:").await.unwrap();
        let user = store
            .create_user_with_phone("+66833334444", "Bob")
            .await
            .unwrap();

        let notif = NotificationItem::new(user.id, "Match Accepted", "You matched with Bob!");
        let outbox = OutboxEvent::new(
            "match",
            user.id,
            "match.accepted",
            json!({"user_id": user.id}),
        );

        store
            .save_notification_with_outbox(&notif, &outbox)
            .await
            .unwrap();

        let notifs = store.get_notifications(user.id, None, 10).await.unwrap();
        assert_eq!(notifs.len(), 1);
        assert_eq!(notifs[0].id, notif.id);

        let outbox_events = store.fetch_unprocessed_outbox_events(10).await.unwrap();
        assert_eq!(outbox_events.len(), 1);
        assert_eq!(outbox_events[0].id, outbox.id);
    }

    #[tokio::test]
    async fn test_profile_chunks_crud_lifecycle() {
        use crate::domain::rag_chunks::{
            decompose_user_profile, Gender, HabitStatus, HardFilterMetadata, Intent,
            UserProfileInput,
        };

        let store = Store::connect("sqlite::memory:").await.unwrap();
        let user_id = "user_test_999";

        let input = UserProfileInput {
            user_id: user_id.into(),
            display_name: "Ploy".into(),
            age: 24,
            gender: Gender::Female,
            location: "Bangkok".into(),
            lifestyle_hobbies: "ชอบไปคาเฟ่ ถ่ายรูปกล้องฟิล์ม เล่นโยคะ #cafehopping #yoga".into(),
            personality_values: "Introverted ใจเย็น รักความสงบ ชอบอ่านหนังสือในห้อง".into(),
            ideal_partner_criteria: "ผู้ชายอายุ 24-30 ไม่สูบบุหรี่ รักสัตว์ คุยรู้เรื่อง".into(),
            tags: vec![
                "#cafehopping".into(),
                "#yoga".into(),
                "#ทาสแมว".into(),
                "#introvert".into(),
            ],
            metadata: HardFilterMetadata {
                target_gender: Some(Gender::Male),
                min_age: Some(24),
                max_age: Some(30),
                location: Some("Bangkok".into()),
                intent: Some(Intent::SeriousRelationship),
                smoking: Some(HabitStatus::Never),
                drinking: Some(HabitStatus::Socially),
                ..Default::default()
            },
        };

        let chunks = decompose_user_profile(&input);
        assert_eq!(chunks.len(), 4);

        // Batch save chunks
        store.save_profile_chunks(&chunks).await.unwrap();

        // Count chunks
        let total = store.count_profile_chunks().await.unwrap();
        assert_eq!(total, 4);

        // Fetch all chunks for user
        let user_chunks = store.get_profile_chunks_by_user(user_id).await.unwrap();
        assert_eq!(user_chunks.len(), 4);

        // Fetch by single chunk_id
        let lifestyle_id = format!("{user_id}_lifestyle");
        let fetched = store.get_profile_chunk(&lifestyle_id).await.unwrap();
        assert!(fetched.is_some());
        let chunk = fetched.unwrap();
        assert_eq!(chunk.aspect, ChunkAspect::LifestyleHobbies);
        assert_eq!(chunk.user_id, user_id);
        assert!(chunk.hashtags.contains(&"#cafehopping".to_string()));
        assert_eq!(chunk.metadata.target_gender, Some(Gender::Male));

        // Fetch by aspect
        let by_aspect = store
            .get_profile_chunk_by_aspect(user_id, ChunkAspect::IdealPartnerCriteria)
            .await
            .unwrap();
        assert!(by_aspect.is_some());
        assert_eq!(by_aspect.unwrap().aspect, ChunkAspect::IdealPartnerCriteria);

        // Fetch chunks by aspect across users
        let aspect_chunks = store
            .get_chunks_by_aspect(ChunkAspect::PersonalityValues, 10)
            .await
            .unwrap();
        assert_eq!(aspect_chunks.len(), 1);
        assert_eq!(aspect_chunks[0].user_id, user_id);

        // Find by hashtags
        let tag_matches = store
            .find_chunks_by_hashtags(&["#cafehopping".into()], 10)
            .await
            .unwrap();
        assert!(!tag_matches.is_empty());
        assert!(tag_matches
            .iter()
            .any(|c| c.hashtags.contains(&"#cafehopping".to_string())));

        // Find with filters
        let filtered = store
            .find_chunks_with_filters(
                Some(ChunkAspect::LifestyleHobbies),
                Some("Male"),
                Some(20),
                Some(35),
                Some("Bangkok"),
                10,
            )
            .await
            .unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].chunk_id, lifestyle_id);

        // Delete chunks for user
        let deleted = store.delete_profile_chunks_by_user(user_id).await.unwrap();
        assert_eq!(deleted, 4);

        // Verify count is 0
        let remaining = store.count_profile_chunks().await.unwrap();
        assert_eq!(remaining, 0);
    }

    #[tokio::test]
    async fn test_profile_chunk_upsert_behavior() {
        let store = Store::connect("sqlite::memory:").await.unwrap();

        let chunk_v1 = ProfileChunk {
            chunk_id: "u1_lifestyle".into(),
            user_id: "u1".into(),
            aspect: ChunkAspect::LifestyleHobbies,
            contextual_text: "Original text".into(),
            raw_text: "Original raw".into(),
            hashtags: vec!["#coffee".into()],
            metadata: HardFilterMetadata::default(),
            embedding: None,
        };

        store.save_profile_chunk(&chunk_v1).await.unwrap();
        assert_eq!(store.count_profile_chunks().await.unwrap(), 1);

        // Save again with same ID and modified content
        let chunk_v2 = ProfileChunk {
            chunk_id: "u1_lifestyle".into(),
            user_id: "u1".into(),
            aspect: ChunkAspect::LifestyleHobbies,
            contextual_text: "Updated text".into(),
            raw_text: "Updated raw".into(),
            hashtags: vec!["#coffee".into(), "#espresso".into()],
            metadata: HardFilterMetadata::default(),
            embedding: None,
        };

        store.save_profile_chunk(&chunk_v2).await.unwrap();
        // Should not duplicate rows
        assert_eq!(store.count_profile_chunks().await.unwrap(), 1);

        let fetched = store
            .get_profile_chunk("u1_lifestyle")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(fetched.raw_text, "Updated raw");
        assert_eq!(fetched.hashtags.len(), 2);
    }

    #[tokio::test]
    async fn test_profile_chunk_embedding_persistence() {
        let store = Store::connect("sqlite::memory:").await.unwrap();

        let embedding = vec![0.123f32, -0.456f32, 0.789f32];
        let chunk = ProfileChunk {
            chunk_id: "u2_personality".into(),
            user_id: "u2".into(),
            aspect: ChunkAspect::PersonalityValues,
            contextual_text: "Text with embedding".into(),
            raw_text: "Raw text".into(),
            hashtags: vec![],
            metadata: HardFilterMetadata::default(),
            embedding: Some(embedding.clone()),
        };

        store.save_profile_chunk(&chunk).await.unwrap();

        let fetched = store
            .get_profile_chunk("u2_personality")
            .await
            .unwrap()
            .unwrap();
        assert!(fetched.embedding.is_some());
        let read_emb = fetched.embedding.unwrap();
        assert_eq!(read_emb.len(), 3);
        assert!((read_emb[0] - 0.123).abs() < 1e-5);
        assert!((read_emb[1] - (-0.456)).abs() < 1e-5);
        assert!((read_emb[2] - 0.789).abs() < 1e-5);

        // Save with None
        let chunk_none = ProfileChunk {
            chunk_id: "u3_criteria".into(),
            user_id: "u3".into(),
            aspect: ChunkAspect::IdealPartnerCriteria,
            contextual_text: "No embedding".into(),
            raw_text: "Raw".into(),
            hashtags: vec![],
            metadata: HardFilterMetadata::default(),
            embedding: None,
        };

        store.save_profile_chunk(&chunk_none).await.unwrap();
        let fetched_none = store
            .get_profile_chunk("u3_criteria")
            .await
            .unwrap()
            .unwrap();
        assert!(fetched_none.embedding.is_none());
    }
}
