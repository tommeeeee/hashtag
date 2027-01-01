use super::{Store, StoreError};
use chrono::{DateTime, Utc};
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait};
use uuid::Uuid;

pub const MAX_CHART_CLEANUP_BATCH: u64 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChartCleanupCounts {
    pub source_documents: u64,
    pub pair_evaluations: u64,
    pub interpretations: u64,
}

impl Store {
    /// Removes expired chart records in one transaction, at most `limit` rows
    /// from each independently expiring collection. Requested batches are capped.
    pub async fn cleanup_expired_chart_data(
        &self,
        as_of: DateTime<Utc>,
        requested_limit: u64,
    ) -> Result<ChartCleanupCounts, StoreError> {
        if requested_limit == 0 {
            return Err(StoreError::Custom(
                "Chart cleanup batch limit must be greater than zero".into(),
            ));
        }

        let limit = requested_limit.min(MAX_CHART_CLEANUP_BATCH);
        let backend = self.db.get_database_backend();
        let expiration = if backend == DatabaseBackend::Sqlite {
            "julianday(expires_at) <= julianday($1)"
        } else {
            "expires_at <= $1::timestamptz"
        };
        let deletion = if backend == DatabaseBackend::Sqlite {
            "julianday(deleted_at) <= julianday($1)"
        } else {
            "deleted_at <= $1::timestamptz"
        };
        let timestamp = as_of.to_rfc3339();
        let tx = self.db.begin().await?;

        let pair_sql = format!(
            "DELETE FROM chart_pair_evaluations WHERE evaluation_id IN ( \
                SELECT evaluation_id FROM chart_pair_evaluations \
                WHERE {expiration} ORDER BY expires_at, evaluation_id LIMIT $2 \
             )"
        );
        let pair_evaluations = tx
            .execute(Statement::from_sql_and_values(
                backend,
                pair_sql,
                vec![timestamp.clone().into(), limit.into()],
            ))
            .await?
            .rows_affected();

        let interpretation_sql = format!(
            "DELETE FROM chart_interpretations WHERE interpretation_id IN ( \
                SELECT interpretation_id FROM chart_interpretations \
                WHERE {expiration} ORDER BY expires_at, interpretation_id LIMIT $2 \
             )"
        );
        let interpretations = tx
            .execute(Statement::from_sql_and_values(
                backend,
                interpretation_sql,
                vec![timestamp.clone().into(), limit.into()],
            ))
            .await?
            .rows_affected();

        let source_sql = format!(
            "DELETE FROM chart_source_documents WHERE document_ref IN ( \
                SELECT document_ref FROM chart_source_documents \
                WHERE (deleted_at IS NOT NULL AND {deletion}) OR \
                    (expires_at IS NOT NULL AND {expiration}) \
                ORDER BY COALESCE(deleted_at, expires_at), document_ref LIMIT $2 \
             )"
        );
        let source_documents = tx
            .execute(Statement::from_sql_and_values(
                backend,
                source_sql,
                vec![timestamp.into(), limit.into()],
            ))
            .await?
            .rows_affected();

        tx.commit().await?;
        Ok(ChartCleanupCounts {
            source_documents,
            pair_evaluations,
            interpretations,
        })
    }

    /// Redacts a source document and removes every chart revision derived from it.
    /// The remaining opaque tombstone is hard-deleted by the bounded expiry sweep.
    pub async fn soft_delete_chart_source_document(
        &self,
        owner_id: Uuid,
        document_ref: &str,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, StoreError> {
        let backend = self.db.get_database_backend();
        let tx = self.db.begin().await?;
        let timestamp = deleted_at.to_rfc3339();
        let timestamp_param = if backend == DatabaseBackend::Postgres {
            "$1::timestamptz"
        } else {
            "$1"
        };
        let updated = tx
            .execute(Statement::from_sql_and_values(
                backend,
                format!(
                    "UPDATE chart_source_documents \
                     SET deleted_at = {timestamp_param}, expires_at = {timestamp_param}, \
                         media_type = NULL, input_hash = NULL, retention_policy = NULL, metadata = '{{}}' \
                     WHERE document_ref = $2 AND owner_id = $3 AND deleted_at IS NULL"
                ),
                vec![timestamp.into(), document_ref.to_owned().into(), owner_id.into()],
            ))
            .await?
            .rows_affected();

        if updated == 0 {
            tx.commit().await?;
            return Ok(false);
        }

        let affected_charts = tx
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT DISTINCT chart_id FROM chart_revisions \
                 WHERE source_document_ref = $1 AND owner_id = $2",
                vec![document_ref.to_owned().into(), owner_id.into()],
            ))
            .await?
            .into_iter()
            .map(|row| row.try_get::<String>("", "chart_id"))
            .collect::<Result<Vec<_>, _>>()?;

        tx.execute(Statement::from_sql_and_values(
            backend,
            "DELETE FROM chart_fact_evidence WHERE document_ref = $1 AND owner_id = $2",
            vec![document_ref.to_owned().into(), owner_id.into()],
        ))
        .await?;
        tx.execute(Statement::from_sql_and_values(
            backend,
            "DELETE FROM chart_revisions WHERE source_document_ref = $1 AND owner_id = $2",
            vec![document_ref.to_owned().into(), owner_id.into()],
        ))
        .await?;
        for chart_id in affected_charts {
            tx.execute(Statement::from_sql_and_values(
                backend,
                "DELETE FROM charts WHERE chart_id = $1 AND owner_id = $2 \
                 AND NOT EXISTS (SELECT 1 FROM chart_revisions WHERE chart_id = charts.chart_id)",
                vec![chart_id.into(), owner_id.into()],
            ))
            .await?;
        }

        tx.execute(Statement::from_sql_and_values(
            backend,
            "UPDATE chart_source_documents SET document_ref = $1, kind = 'manual' \
             WHERE document_ref = $2 AND owner_id = $3",
            vec![
                format!("deleted:{}", Uuid::new_v4()).into(),
                document_ref.to_owned().into(),
                owner_id.into(),
            ],
        ))
        .await?;

        tx.commit().await?;
        Ok(true)
    }
}
