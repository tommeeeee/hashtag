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
        let sql = format!("UPDATE media_assets SET updated_at = {} WHERE id = (SELECT id FROM media_assets WHERE status = 'processing' AND updated_at < {} ORDER BY updated_at LIMIT 1) AND status = 'processing' AND updated_at < {} RETURNING id", marks[0], marks[1], marks[2]);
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
}

impl From<DbErr> for DomainError {
    fn from(error: DbErr) -> Self {
        DomainError::StorageError(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::media::MediaAsset;

    fn asset(profile: &str, id: &str, position: i32) -> MediaAsset {
        MediaAsset::new_pending(
            id.to_owned(),
            profile,
            format!("uploads/{profile}/{id}/original"),
            "image/jpeg",
            4096,
            position,
        )
    }

    async fn store() -> Store {
        Store::connect("sqlite::memory:").await.unwrap()
    }

    #[tokio::test]
    async fn processing_claim_survives_queue_restart_and_prevents_double_claim() {
        let store = store().await;
        store.insert_asset(&asset("u1", "work", 0)).await.unwrap();
        store
            .mark_processing("work", InputFormat::Jpeg, 100)
            .await
            .unwrap();
        assert_eq!(
            store.claim_processing().await.unwrap().as_deref(),
            Some("work")
        );
        assert!(store.clone().claim_processing().await.unwrap().is_none());
        let backend = store.db.get_database_backend();
        store
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "UPDATE media_assets SET updated_at = ? WHERE id = 'work'",
                vec![(Utc::now() - chrono::Duration::minutes(3)).into()],
            ))
            .await
            .unwrap();
        assert_eq!(
            store.clone().claim_processing().await.unwrap().as_deref(),
            Some("work")
        );
    }

    #[tokio::test]
    async fn inserts_reads_and_orders_by_position() {
        let store = store().await;
        store.insert_asset(&asset("u1", "m2", 1)).await.unwrap();
        store.insert_asset(&asset("u1", "m1", 0)).await.unwrap();
        let active = store.list_active_assets("u1").await.unwrap();
        assert_eq!(
            active.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            vec!["m1", "m2"]
        );
        assert_eq!(active[0].status, MediaStatus::Pending);
        assert_eq!(active[0].declared_bytes, 4096);
        assert_eq!(active[0].attempts, 0);
        assert_eq!(
            store.get_asset("m1").await.unwrap().unwrap().profile_id,
            "u1"
        );
        assert!(store.get_asset("nope").await.unwrap().is_none());
        assert!(store.list_active_assets("u2").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn status_transitions_round_trip_metadata() {
        let store = store().await;
        store.insert_asset(&asset("u1", "m1", 0)).await.unwrap();
        store
            .mark_processing("m1", InputFormat::Jpeg, 8123)
            .await
            .unwrap();
        let processing = store.get_asset("m1").await.unwrap().unwrap();
        assert_eq!(processing.status, MediaStatus::Processing);
        assert_eq!(processing.format, Some(InputFormat::Jpeg));
        assert_eq!(processing.actual_bytes, Some(8123));

        let variants = vec![MediaVariant {
            size: "thumb".into(),
            width: 400,
            height: 300,
            bytes: 20_000,
            url: "https://cdn.test/public/u1/m1/thumb.jpeg".into(),
        }];
        store.mark_ready("m1", 1600, 1200, &variants).await.unwrap();
        let ready = store.get_asset("m1").await.unwrap().unwrap();
        assert_eq!(ready.status, MediaStatus::Ready);
        assert_eq!(ready.width, Some(1600));
        assert_eq!(ready.height, Some(1200));
        assert_eq!(ready.variants, variants);
        assert!(ready.processed_at.is_some());

        store.insert_asset(&asset("u1", "m2", 1)).await.unwrap();
        store.mark_failed("m2", "decode failed").await.unwrap();
        let failed = store.get_asset("m2").await.unwrap().unwrap();
        assert_eq!(failed.status, MediaStatus::Failed);
        assert_eq!(failed.error.as_deref(), Some("decode failed"));
        assert_eq!(store.list_active_assets("u1").await.unwrap().len(), 1);
        assert_eq!(store.list_assets("u1").await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn attempts_counter_increments() {
        let store = store().await;
        store.insert_asset(&asset("u1", "m1", 0)).await.unwrap();
        assert_eq!(store.record_attempt("m1").await.unwrap(), 1);
        assert_eq!(store.record_attempt("m1").await.unwrap(), 2);
        assert_eq!(store.get_asset("m1").await.unwrap().unwrap().attempts, 2);
        assert!(store.record_attempt("missing").await.is_err());
    }

    #[tokio::test]
    async fn positions_are_replaced_and_delete_is_owner_scoped() {
        let store = store().await;
        for index in 0..3 {
            store
                .insert_asset(&asset("u1", &format!("m{index}"), index))
                .await
                .unwrap();
        }
        store
            .set_positions(&["m2".into(), "m0".into(), "m1".into()])
            .await
            .unwrap();
        let ordered = store.list_active_assets("u1").await.unwrap();
        assert_eq!(
            ordered.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            vec!["m2", "m0", "m1"]
        );
        assert_eq!(
            ordered.iter().map(|a| a.position).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );

        assert!(
            !store.soft_delete("m0", "u2").await.unwrap(),
            "another profile cannot delete this asset"
        );
        assert!(store.soft_delete("m0", "u1").await.unwrap());
        assert!(!store.soft_delete("m0", "u1").await.unwrap());
        let deleted = store.get_asset("m0").await.unwrap().unwrap();
        assert_eq!(deleted.status, MediaStatus::Deleted);
        assert_eq!(deleted.position, -1);
        assert_eq!(store.list_active_assets("u1").await.unwrap().len(), 2);
        assert!(!store
            .list_assets("u1")
            .await
            .unwrap()
            .iter()
            .any(|a| a.id == "m0"));
    }

    #[tokio::test]
    async fn stale_pending_sweep_only_returns_expired_rows() {
        let store = store().await;
        let mut expired = asset("u1", "old", 0);
        expired.created_at = Utc::now() - chrono::Duration::hours(2);
        store.insert_asset(&expired).await.unwrap();
        store.insert_asset(&asset("u1", "fresh", 1)).await.unwrap();
        let mut ready = asset("u2", "ready", 0);
        ready.status = MediaStatus::Ready;
        store.insert_asset(&ready).await.unwrap();

        let stale = store
            .list_stale_pending(Utc::now() - chrono::Duration::hours(1))
            .await
            .unwrap();
        assert_eq!(stale.len(), 1);
        assert_eq!(stale[0].id, "old");
        assert!(store
            .list_stale_pending(Utc::now() + chrono::Duration::hours(1))
            .await
            .unwrap()
            .iter()
            .any(|a| a.id == "fresh"));
    }

    #[tokio::test]
    async fn unreadable_variant_json_degrades_to_empty() {
        assert!(read_variants("not json").is_empty());
        assert_eq!(read_variants("[]").len(), 0);
        let json = serde_json::to_string(&vec![MediaVariant {
            size: "card".into(),
            width: 1,
            height: 2,
            bytes: 3,
            url: "u".into(),
        }])
        .unwrap();
        assert_eq!(read_variants(&json).len(), 1);
    }
}
