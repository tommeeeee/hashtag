//! `media_assets` persistence. Raw SQL with portable placeholders, mirroring the match-history
//! adapter, so the same statements run on SQLite demo databases and PostgreSQL deployments.

use super::store::Store;
use crate::{
    application::ports::MediaStorePort,
    domain::{
        error::DomainError,
        media::{InputFormat, MediaAsset, MediaStatus, MediaVariant},
    },
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sea_orm::{ConnectionTrait, DatabaseBackend, DbErr, QueryResult, Statement, TransactionTrait};
use serde_json::Value;

fn storage(error: impl std::fmt::Display) -> DomainError {
    DomainError::StorageError(error.to_string())
}

fn placeholders(backend: DatabaseBackend, first: usize, count: usize) -> Vec<String> {
    (first..first + count)
        .map(|index| match backend {
            DatabaseBackend::Postgres => format!("${index}"),
            _ => "?".to_owned(),
        })
        .collect()
}

/// SQLite returns timestamps as text; PostgreSQL hands back a typed value.
fn read_timestamp(row: &QueryResult, column: &str) -> Result<Option<DateTime<Utc>>, DomainError> {
    match row.try_get::<Option<DateTime<Utc>>>("", column) {
        Ok(value) => Ok(value),
        Err(_) => {
            let raw: Option<String> = row
                .try_get::<Option<String>>("", column)
                .map_err(|e| storage(format!("column {column}: {e}")))?;
            raw.map(|value| {
                DateTime::parse_from_rfc3339(&value)
                    .map(|value| value.with_timezone(&Utc))
                    .map_err(|e| storage(format!("column {column}: {e}")))
            })
            .transpose()
        }
    }
}

fn read_optional_i64(row: &QueryResult, column: &str) -> Result<Option<i64>, DomainError> {
    match row.try_get::<Option<i64>>("", column) {
        Ok(value) => Ok(value),
        Err(_) => {
            let value: Option<String> = row
                .try_get::<Option<String>>("", column)
                .unwrap_or_default();
            Ok(value.and_then(|raw| raw.parse::<i64>().ok()))
        }
    }
}

fn read_optional_u32(row: &QueryResult, column: &str) -> Result<Option<u32>, DomainError> {
    Ok(row
        .try_get::<Option<i32>>("", column)
        .ok()
        .flatten()
        .and_then(|value| u32::try_from(value).ok()))
}

fn read_variants(raw: &str) -> Vec<MediaVariant> {
    match serde_json::from_str::<Vec<MediaVariant>>(raw) {
        Ok(variants) => variants,
        Err(_) => {
            tracing::warn!(
                "stored media variants were unreadable; treating the asset as unpublished"
            );
            Vec::new()
        }
    }
}

fn map_row(row: &QueryResult) -> Result<MediaAsset, DomainError> {
    let id: String = row.try_get("", "id").map_err(storage)?;
    let profile_id: String = row.try_get("", "profile_id").map_err(storage)?;
    let status_raw: String = row.try_get("", "status").map_err(storage)?;
    let status = MediaStatus::parse(&status_raw)
        .ok_or_else(|| storage(format!("unknown media status '{status_raw}'")))?;
    let format_raw: Option<String> = row
        .try_get::<Option<String>>("", "format")
        .map_err(storage)?;
    let variants_raw: String = row.try_get("", "variants").map_err(storage)?;
    Ok(MediaAsset {
        id,
        profile_id,
        status,
        storage_key: row.try_get("", "storage_key").map_err(storage)?,
        content_type: row.try_get("", "content_type").map_err(storage)?,
        format: format_raw.as_deref().and_then(InputFormat::parse),
        declared_bytes: row.try_get("", "declared_bytes").map_err(storage)?,
        actual_bytes: read_optional_i64(row, "actual_bytes")?,
        width: read_optional_u32(row, "width")?,
        height: read_optional_u32(row, "height")?,
        position: row.try_get("", "position").map_err(storage)?,
        variants: read_variants(&variants_raw),
        error: row.try_get::<Option<String>>("", "error").unwrap_or(None),
        attempts: row
            .try_get::<i32>("", "attempts")
            .unwrap_or_default()
            .max(0) as u32,
        created_at: read_timestamp(row, "created_at")?.unwrap_or_else(Utc::now),
        updated_at: read_timestamp(row, "updated_at")?.unwrap_or_else(Utc::now),
        processed_at: read_timestamp(row, "processed_at")?,
    })
}

const SELECT_COLUMNS: &str = "id, profile_id, status, storage_key, content_type, format, \
     declared_bytes, actual_bytes, width, height, position, variants, error, attempts, \
     created_at, updated_at, processed_at";

impl Store {
    async fn query_media(
        &self,
        sql: &str,
        values: Vec<sea_orm::Value>,
    ) -> Result<Vec<MediaAsset>, DomainError> {
        let backend = self.db.get_database_backend();
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(storage)?;
        rows.iter().map(map_row).collect()
    }
}

#[async_trait]
impl MediaStorePort for Store {
    async fn claim_processing(&self) -> Result<Option<String>, DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 3);
        let lock = if backend == DatabaseBackend::Postgres {
            " FOR UPDATE SKIP LOCKED"
        } else {
            ""
        };
        let sql = format!("UPDATE media_assets SET updated_at = {} WHERE id = (SELECT id FROM media_assets WHERE status = 'processing' AND updated_at < {} ORDER BY updated_at LIMIT 1{lock}) AND status = 'processing' AND updated_at < {} RETURNING id", marks[0], marks[1], marks[2]);
        let now = Utc::now();
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                backend,
                sql,
                vec![
                    now.into(),
                    (now - chrono::Duration::seconds(120)).into(),
                    (now - chrono::Duration::seconds(120)).into(),
                ],
            ))
            .await
            .map_err(storage)?;
        row.map(|r| r.try_get("", "id").map_err(storage))
            .transpose()
    }

    async fn insert_asset(&self, asset: &MediaAsset) -> Result<(), DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 14);
        let sql = format!(
            "INSERT INTO media_assets \
             (id, profile_id, status, storage_key, content_type, format, declared_bytes, \
              position, variants, error, attempts, created_at, updated_at, processed_at) \
             VALUES ({})",
            marks.join(",")
        );
        let values = vec![
            asset.id.clone().into(),
            asset.profile_id.clone().into(),
            asset.status.as_str().into(),
            asset.storage_key.clone().into(),
            asset.content_type.clone().into(),
            asset.format.map(|f| f.as_str().to_owned()).into(),
            asset.declared_bytes.into(),
            asset.position.into(),
            serde_json::to_string(&asset.variants)
                .unwrap_or_else(|_| "[]".to_owned())
                .into(),
            asset.error.clone().into(),
            i32::try_from(asset.attempts).unwrap_or(i32::MAX).into(),
            asset.created_at.into(),
            asset.updated_at.into(),
            asset.processed_at.into(),
        ];
        self.db
            .execute(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(storage)?;
        Ok(())
    }

    async fn get_asset(&self, id: &str) -> Result<Option<MediaAsset>, DomainError> {
        let backend = self.db.get_database_backend();
        let sql = format!(
            "SELECT {SELECT_COLUMNS} FROM media_assets WHERE id = {}",
            placeholders(backend, 1, 1).join(",")
        );
        Ok(self
            .query_media(&sql, vec![id.to_owned().into()])
            .await?
            .into_iter()
            .next())
    }

    async fn list_active_assets(&self, profile_id: &str) -> Result<Vec<MediaAsset>, DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 4);
        let sql = format!(
            "SELECT {SELECT_COLUMNS} FROM media_assets \
             WHERE profile_id = {} AND status IN ({},{},{}) \
             ORDER BY position ASC, created_at ASC",
            marks[0], marks[1], marks[2], marks[3]
        );
        self.query_media(
            &sql,
            vec![
                profile_id.to_owned().into(),
                MediaStatus::Pending.as_str().into(),
                MediaStatus::Processing.as_str().into(),
                MediaStatus::Ready.as_str().into(),
            ],
        )
        .await
    }

    async fn list_assets(&self, profile_id: &str) -> Result<Vec<MediaAsset>, DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 2);
        let sql = format!(
            "SELECT {SELECT_COLUMNS} FROM media_assets \
             WHERE profile_id = {} AND status <> {} \
             ORDER BY position ASC, created_at ASC",
            marks[0], marks[1]
        );
        self.query_media(
            &sql,
            vec![
                profile_id.to_owned().into(),
                MediaStatus::Deleted.as_str().into(),
            ],
        )
        .await
    }

    async fn mark_processing(
        &self,
        id: &str,
        format: InputFormat,
        actual_bytes: i64,
    ) -> Result<(), DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 6);
        let sql = format!(
            "UPDATE media_assets SET status = {}, format = {}, actual_bytes = {}, \
             error = NULL, updated_at = {} \
             WHERE id = {} AND status = {}",
            marks[0], marks[1], marks[2], marks[3], marks[4], marks[5]
        );
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                &sql,
                vec![
                    MediaStatus::Processing.as_str().into(),
                    format.as_str().to_owned().into(),
                    actual_bytes.into(),
                    (Utc::now() - chrono::Duration::seconds(121)).into(),
                    id.to_owned().into(),
                    MediaStatus::Pending.as_str().into(),
                ],
            ))
            .await
            .map_err(storage)?;
        Ok(())
    }

    async fn mark_failed(&self, id: &str, reason: &str) -> Result<(), DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 5);
        let sql = format!(
            "UPDATE media_assets SET status = {}, error = {}, updated_at = {} \
             WHERE id = {} AND status <> {}",
            marks[0], marks[1], marks[2], marks[3], marks[4]
        );
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                &sql,
                vec![
                    MediaStatus::Failed.as_str().into(),
                    reason.to_owned().into(),
                    Utc::now().into(),
                    id.to_owned().into(),
                    MediaStatus::Deleted.as_str().into(),
                ],
            ))
            .await
            .map_err(storage)?;
        Ok(())
    }

    async fn mark_ready(
        &self,
        id: &str,
        width: u32,
        height: u32,
        variants: &[MediaVariant],
    ) -> Result<(), DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 7);
        let sql = format!(
            "UPDATE media_assets SET status = {}, width = {}, height = {}, variants = {}, \
             error = NULL, processed_at = {}, updated_at = {} WHERE id = {} AND status = 'processing'",
            marks[0], marks[1], marks[2], marks[3], marks[4], marks[5], marks[6]
        );
        let now = Utc::now();
        let bounded = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                &sql,
                vec![
                    MediaStatus::Ready.as_str().into(),
                    bounded(width).into(),
                    bounded(height).into(),
                    serde_json::to_string(variants)
                        .unwrap_or_else(|_| Value::Null.to_string())
                        .into(),
                    now.into(),
                    now.into(),
                    id.to_owned().into(),
                ],
            ))
            .await
            .map_err(storage)?;
        Ok(())
    }

    async fn record_attempt(&self, id: &str) -> Result<u32, DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 2);
        let sql = format!(
            "UPDATE media_assets SET attempts = attempts + 1, updated_at = {} WHERE id = {} RETURNING attempts",
            marks[0], marks[1]
        );
        // SQLite supports RETURNING since 3.35 and sqlx surfaces it; fall back to a read.
        match self
            .db
            .query_one(Statement::from_sql_and_values(
                backend.clone(),
                &sql,
                vec![Utc::now().into(), id.to_owned().into()],
            ))
            .await
        {
            Ok(Some(row)) => {
                let attempts: i32 = row.try_get("", "attempts").map_err(storage)?;
                Ok(attempts.max(0) as u32)
            }
            Ok(None) => Err(DomainError::NotFound("media asset missing".into())),
            Err(error) => {
                tracing::debug!(error = %error, "attempt counter falling back to read-modify-write");
                let current = self
                    .get_asset(id)
                    .await?
                    .ok_or_else(|| DomainError::NotFound("media asset missing".into()))?;
                let next = current.attempts + 1;
                let marks = placeholders(backend, 1, 3);
                let update = format!(
                    "UPDATE media_assets SET attempts = {}, updated_at = {} WHERE id = {}",
                    marks[0], marks[1], marks[2]
                );
                self.db
                    .execute(Statement::from_sql_and_values(
                        backend,
                        &update,
                        vec![
                            i32::try_from(next).unwrap_or(i32::MAX).into(),
                            Utc::now().into(),
                            id.to_owned().into(),
                        ],
                    ))
                    .await
                    .map_err(storage)?;
                Ok(next)
            }
        }
    }

    async fn set_positions(&self, ids: &[String]) -> Result<(), DomainError> {
        if ids.is_empty() {
            return Ok(());
        }
        let tx = self.db.begin().await.map_err(storage)?;
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 3);
        let sql = format!(
            "UPDATE media_assets SET position = {}, updated_at = {} WHERE id = {}",
            marks[0], marks[1], marks[2]
        );
        for (index, id) in ids.iter().enumerate() {
            tx.execute(Statement::from_sql_and_values(
                backend,
                &sql,
                vec![
                    (-(index as i32) - 1).into(),
                    Utc::now().into(),
                    id.clone().into(),
                ],
            ))
            .await
            .map_err(storage)?;
        }
        for (index, id) in ids.iter().enumerate() {
            tx.execute(Statement::from_sql_and_values(
                backend.clone(),
                &sql,
                vec![(index as i32).into(), Utc::now().into(), id.clone().into()],
            ))
            .await
            .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(())
    }

    async fn soft_delete(&self, id: &str, profile_id: &str) -> Result<bool, DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 4);
        let sql = format!(
            "UPDATE media_assets SET status = {}, position = -1, updated_at = {} \
             WHERE id = {} AND profile_id = {} AND status <> 'deleted'",
            marks[0], marks[1], marks[2], marks[3]
        );
        let result = self
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                &sql,
                vec![
                    MediaStatus::Deleted.as_str().into(),
                    Utc::now().into(),
                    id.to_owned().into(),
                    profile_id.to_owned().into(),
                ],
            ))
            .await
            .map_err(storage)?;
        Ok(result.rows_affected() == 1)
    }

    async fn list_stale_pending(
        &self,
        older_than: DateTime<Utc>,
    ) -> Result<Vec<MediaAsset>, DomainError> {
        let backend = self.db.get_database_backend();
        let marks = placeholders(backend, 1, 2);
        let sql = format!(
            "SELECT {SELECT_COLUMNS} FROM media_assets \
             WHERE status = {} AND created_at < {} \
             ORDER BY created_at ASC LIMIT 200",
            marks[0], marks[1]
        );
        self.query_media(
            &sql,
            vec![MediaStatus::Pending.as_str().into(), older_than.into()],
        )
        .await
    }

    async fn list_ready_assets_batch(
        &self,
        profile_ids: &[String],
    ) -> Result<Vec<MediaAsset>, DomainError> {
        if profile_ids.is_empty() {
            return Ok(Vec::new());
        }
        let backend = self.db.get_database_backend();
        let status_mark = placeholders(backend, 1, 1);
        let id_marks = placeholders(backend, 2, profile_ids.len());
        let sql = format!(
            "SELECT {SELECT_COLUMNS} FROM media_assets \
             WHERE status = {} AND profile_id IN ({}) \
             ORDER BY profile_id ASC, position ASC, created_at ASC",
            status_mark[0],
            id_marks.join(",")
        );
        let mut values = Vec::with_capacity(profile_ids.len() + 1);
        values.push(MediaStatus::Ready.as_str().into());
        for id in profile_ids {
            values.push(id.clone().into());
        }
        self.query_media(&sql, values).await
    }
}

impl From<DbErr> for DomainError {
    fn from(error: DbErr) -> Self {
        DomainError::StorageError(error.to_string())
    }
}

#[cfg(test)]
mod tests;
