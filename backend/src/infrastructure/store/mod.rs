//! Durable SeaORM repository shared by SQLite development and PostgreSQL deployments.
//!
//! `kind` is the logical collection; `(kind, id)` is its unique key. All writes use
//! database constraints, so independent API processes share the same authority.
use crate::domain::error::{AppError, DomainError};
use sea_orm::{ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbErr, Statement};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};

mod chart_platform;
mod chunks;
pub mod entities;
mod messages;
mod records;

pub use chart_platform::{ChartCleanupCounts, MAX_CHART_CLEANUP_BATCH};
use chunks::without_sql_comments;
pub use entities::{notification, outbox_event, record, user};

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

pub type SessionCacheMap = HashMap<String, (Value, Instant)>;

#[derive(Clone)]
pub struct Store {
    pub db: DatabaseConnection,
    pub vector_db: Option<DatabaseConnection>,
    pub session_cache: Arc<RwLock<SessionCacheMap>>,
}

impl Store {
    pub fn vector_conn(&self) -> &DatabaseConnection {
        self.vector_db.as_ref().unwrap_or(&self.db)
    }

    pub async fn connect(url: &str) -> Result<Self, DbErr> {
        let mut options = ConnectOptions::new(url.to_owned());
        let configured_pool = std::env::var("DB_MAX_CONNECTIONS")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(64);
        let max_conns = if url.starts_with("sqlite:") {
            if url.contains(":memory:") {
                1
            } else {
                8
            }
        } else {
            configured_pool.max(16)
        };
        // Bound per-process pool use. SQLite uses one connection for :memory: URLs.
        options
            .max_connections(max_conns)
            .min_connections(if max_conns > 1 { 4 } else { 1 })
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
                    .max_connections(configured_pool.max(16))
                    .min_connections(2)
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

        let store = Self {
            db,
            vector_db,
            session_cache: Arc::new(RwLock::new(HashMap::new())),
        };
        store.migrate().await?;
        Ok(store)
    }

    pub async fn in_memory() -> Result<Self, DbErr> {
        Self::connect("sqlite::memory:").await
    }

    async fn migrate(&self) -> Result<(), DbErr> {
        // Portable SQL deliberately avoids vendor-specific JSON storage. Schema
        // creation is idempotent for local startup; deploy migrations before replicas.
        let backend = self.db.get_database_backend();
        let is_postgres = backend == sea_orm::DatabaseBackend::Postgres;

        // Tracking table: each migration file is applied at most once per database.
        self.db
            .execute(Statement::from_string(
                backend,
                "CREATE TABLE IF NOT EXISTS _migrations (name VARCHAR(255) PRIMARY KEY, applied_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP)"
                    .to_owned(),
            ))
            .await?;
        let applied_rows = self
            .db
            .query_all(Statement::from_string(
                backend,
                "SELECT name FROM _migrations".to_owned(),
            ))
            .await?;
        let applied: std::collections::HashSet<String> = applied_rows
            .iter()
            .filter_map(|row| row.try_get::<String>("", "name").ok())
            .collect();

        // Chronological order; pg_only files are skipped on SQLite (handled below).
        let migrations: [(&str, &str, bool); 8] = [
            (
                "001_records.sql",
                include_str!("../../../migrations/001_records.sql"),
                false,
            ),
            (
                "002_pgvector.sql",
                include_str!("../../../migrations/002_pgvector.sql"),
                true,
            ),
            (
                "003_rag_profile_chunks.sql",
                include_str!("../../../migrations/003_rag_profile_chunks.sql"),
                true,
            ),
            (
                "004_match_impressions.sql",
                include_str!("../../../migrations/004_match_impressions.sql"),
                false,
            ),
            (
                "005_media_assets.sql",
                include_str!("../../../migrations/005_media_assets.sql"),
                false,
            ),
            (
                "006_chat_ordering.sql",
                include_str!("../../../migrations/006_chat_ordering.sql"),
                true,
            ),
            (
                "007_user_interest.sql",
                include_str!("../../../migrations/007_user_interest.sql"),
                true,
            ),
            (
                "008_chart_platform.sql",
                include_str!("../../../migrations/008_chart_platform.sql"),
                false,
            ),
        ];

        for (name, sql, pg_only) in migrations {
            if pg_only && !is_postgres {
                continue;
            }
            if applied.contains(name) {
                continue;
            }
            for stmt in without_sql_comments(sql).split(';') {
                let trimmed = stmt.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let sql_stmt = if backend == sea_orm::DatabaseBackend::Sqlite {
                    trimmed
                        .replace("DEFAULT NOW()", "DEFAULT CURRENT_TIMESTAMP")
                        .replace("default now()", "default CURRENT_TIMESTAMP")
                } else {
                    trimmed.to_owned()
                };
                self.db
                    .execute(Statement::from_string(backend, sql_stmt))
                    .await?;
            }
            self.db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "INSERT INTO _migrations(name) VALUES ($1)",
                    vec![name.to_owned().into()],
                ))
                .await?;
        }

        if is_postgres {
            if let Some(ref vdb) = self.vector_db {
                if vdb.get_database_backend() == sea_orm::DatabaseBackend::Postgres {
                    for m in [
                        include_str!("../../../migrations/001_records.sql"),
                        include_str!("../../../migrations/002_pgvector.sql"),
                        include_str!("../../../migrations/003_rag_profile_chunks.sql"),
                        include_str!("../../../migrations/006_chat_ordering.sql"),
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
        } else if backend == sea_orm::DatabaseBackend::Sqlite {
            // 007 (SQLite): ADD COLUMN has no IF NOT EXISTS, so probe the schema first.
            let user_columns = self
                .db
                .query_all(Statement::from_string(
                    self.db.get_database_backend(),
                    "PRAGMA table_info(users)".to_owned(),
                ))
                .await?;
            let has_interest = user_columns.iter().any(|row| {
                row.try_get::<String>("", "name")
                    .map(|name| name == "interested_in")
                    .unwrap_or(false)
            });
            if !has_interest {
                self.db
                    .execute(Statement::from_string(
                        self.db.get_database_backend(),
                        "ALTER TABLE users ADD COLUMN interested_in VARCHAR(16)".to_owned(),
                    ))
                    .await?;
            }
            // 006 (SQLite): ADD COLUMN has no IF NOT EXISTS, so probe the schema first.
            let columns = self
                .db
                .query_all(Statement::from_string(
                    self.db.get_database_backend(),
                    "PRAGMA table_info(records)".to_owned(),
                ))
                .await?;
            let has_created_at = columns.iter().any(|row| {
                row.try_get::<String>("", "name")
                    .map(|name| name == "created_at")
                    .unwrap_or(false)
            });
            if !has_created_at {
                self.db
                    .execute(Statement::from_string(
                        self.db.get_database_backend(),
                        "ALTER TABLE records ADD COLUMN created_at TEXT".to_owned(),
                    ))
                    .await?;
            }
            self.db
                .execute(Statement::from_string(
                    self.db.get_database_backend(),
                    "CREATE INDEX IF NOT EXISTS records_kind_owner_created_id \
                     ON records (kind, owner, created_at DESC, id DESC)"
                        .to_owned(),
                ))
                .await?;
            // Backfill via the entity so the column's text encoding matches new inserts
            // exactly (uniform keyset order); guarded by IS NULL so later startups are no-ops.
            self.backfill_chat_ordering_sqlite().await?;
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
}

#[cfg(test)]
mod tests;
