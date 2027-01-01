use crate::{
    application::ports::MatchHistoryPort,
    domain::{
        error::{AppError, ErrorKind},
        match_history::MatchImpression,
    },
    infrastructure::store::Store,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};
use uuid::Uuid;

fn storage(error: impl std::fmt::Display) -> AppError {
    tracing::error!(error = %error, "match history persistence failed");
    AppError(
        ErrorKind::Internal,
        "Match history is temporarily unavailable".into(),
    )
}

impl Store {
    fn placeholders(backend: DatabaseBackend, count: usize) -> Vec<String> {
        Self::placeholders_from(backend, 1, count)
    }

    fn placeholders_from(backend: DatabaseBackend, start: usize, count: usize) -> Vec<String> {
        (start..start + count)
            .map(|index| match backend {
                DatabaseBackend::Postgres => format!("${index}"),
                _ => "?".to_owned(),
            })
            .collect()
    }

    fn parse_impression(row: &sea_orm::QueryResult) -> Result<MatchImpression, AppError> {
        let id: String = row.try_get("", "id").map_err(storage)?;
        let search_id: String = row.try_get("", "search_id").map_err(storage)?;
        let snapshot: String = row.try_get("", "snapshot").map_err(storage)?;
        let matched_at = match row.try_get::<DateTime<Utc>>("", "matched_at") {
            Ok(value) => value,
            Err(_) => {
                let value: String = row.try_get("", "matched_at").map_err(storage)?;
                DateTime::parse_from_rfc3339(&value)
                    .map(|value| value.with_timezone(&Utc))
                    .map_err(storage)?
            }
        };
        Ok(MatchImpression {
            id: Uuid::parse_str(&id).map_err(storage)?,
            viewer_id: row.try_get("", "viewer_id").map_err(storage)?,
            candidate_id: row.try_get("", "candidate_id").map_err(storage)?,
            search_id: Uuid::parse_str(&search_id).map_err(storage)?,
            tier: row.try_get("", "tier").map_err(storage)?,
            match_percent: row.try_get("", "match_percent").map_err(storage)?,
            snapshot: serde_json::from_str(&snapshot).map_err(storage)?,
            matched_at,
        })
    }
}

#[async_trait]
impl MatchHistoryPort for Store {
    async fn record(&self, impressions: &[MatchImpression]) -> Result<(), AppError> {
        if impressions.is_empty() {
            return Ok(());
        }
        let backend = self.db.get_database_backend();
        // Multi-row batch INSERT eliminates 32x per-row round-trips on every /v2/matches search.
        for chunk in impressions.chunks(64) {
            let mut row_clauses = Vec::with_capacity(chunk.len());
            let mut values = Vec::with_capacity(chunk.len() * 8);
            for (row_idx, impression) in chunk.iter().enumerate() {
                let row_placeholders = Self::placeholders_from(backend, row_idx * 8 + 1, 8);
                row_clauses.push(format!("({})", row_placeholders.join(",")));
                values.push(impression.id.to_string().into());
                values.push(impression.viewer_id.clone().into());
                values.push(impression.candidate_id.clone().into());
                values.push(impression.search_id.to_string().into());
                values.push(impression.tier.clone().into());
                values.push(impression.match_percent.into());
                values.push(impression.snapshot.to_string().into());
                values.push(impression.matched_at.into());
            }
            let sql = format!(
                "INSERT INTO match_impressions \
                 (id,viewer_id,candidate_id,search_id,tier,match_percent,snapshot,matched_at) \
                 VALUES {} ON CONFLICT(viewer_id,search_id,candidate_id) DO NOTHING",
                row_clauses.join(",")
            );
            self.db
                .execute(Statement::from_sql_and_values(backend, &sql, values))
                .await
                .map_err(storage)?;
        }
        Ok(())
    }

    async fn list_latest(
        &self,
        viewer_id: &str,
        limit: usize,
    ) -> Result<Vec<MatchImpression>, AppError> {
        let backend = self.db.get_database_backend();
        let placeholders = Self::placeholders(backend, 2);
        let sql = format!(
            "WITH ranked AS (SELECT *,ROW_NUMBER() OVER \
             (PARTITION BY candidate_id ORDER BY matched_at DESC,id DESC) AS position \
             FROM match_impressions WHERE viewer_id={}) \
             SELECT id,viewer_id,candidate_id,search_id,tier,match_percent,snapshot,matched_at \
             FROM ranked WHERE position=1 ORDER BY matched_at DESC,id DESC LIMIT {}",
            placeholders[0], placeholders[1]
        );
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                sql,
                vec![viewer_id.to_owned().into(), (limit as i64).into()],
            ))
            .await
            .map_err(storage)?;
        rows.iter().map(Self::parse_impression).collect()
    }

    async fn list_between(
        &self,
        viewer_id: &str,
        since: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Vec<MatchImpression>, AppError> {
        let backend = self.db.get_database_backend();
        let placeholders = Self::placeholders(backend, 3);
        let sql = format!(
            "SELECT id,viewer_id,candidate_id,search_id,tier,match_percent,snapshot,matched_at \
             FROM match_impressions WHERE viewer_id={} AND matched_at>={} AND matched_at<{} \
             ORDER BY matched_at DESC,id DESC",
            placeholders[0], placeholders[1], placeholders[2]
        );
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                sql,
                vec![viewer_id.to_owned().into(), since.into(), until.into()],
            ))
            .await
            .map_err(storage)?;
        rows.iter().map(Self::parse_impression).collect()
    }

    async fn invalidate_profile(&self, profile_id: &str) -> Result<(), AppError> {
        let backend = self.db.get_database_backend();
        let placeholders = Self::placeholders(backend, 2);
        let sql = format!(
            "DELETE FROM match_impressions WHERE viewer_id={} OR candidate_id={}",
            placeholders[0], placeholders[1]
        );
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                sql,
                vec![profile_id.to_owned().into(), profile_id.to_owned().into()],
            ))
            .await
            .map_err(storage)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};
    use serde_json::json;

    #[tokio::test]
    async fn records_idempotently_and_scopes_owner_ranges() {
        let store = Store::in_memory().await.unwrap();
        let at = Utc.with_ymd_and_hms(2026, 11, 6, 12, 0, 0).unwrap();
        let first = MatchImpression::new(
            "viewer",
            "candidate-a",
            Uuid::new_v4(),
            json!({"tier":"primary","match_percent":88.0}),
            at,
        );
        let duplicate = MatchImpression {
            id: Uuid::new_v4(),
            ..first.clone()
        };
        store.record(&[first.clone(), duplicate]).await.unwrap();
        assert_eq!(store.list_latest("viewer", 10).await.unwrap().len(), 1);
        assert!(store.list_latest("other", 10).await.unwrap().is_empty());

        let second = MatchImpression::new(
            "viewer",
            "candidate-a",
            Uuid::new_v4(),
            json!({"tier":"also_like","match_percent":55.0}),
            at + Duration::hours(1),
        );
        store.record(&[second]).await.unwrap();
        let latest = store.list_latest("viewer", 10).await.unwrap();
        assert_eq!(latest.len(), 1);
        assert_eq!(latest[0].tier, "also_like");

        let weekly = store
            .list_between("viewer", at - Duration::days(1), at + Duration::days(1))
            .await
            .unwrap();
        assert_eq!(weekly.len(), 2);
        assert!(store
            .list_between("viewer", at + Duration::hours(30), at + Duration::days(2))
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn invalidation_removes_snapshots_for_either_participant() {
        let store = Store::in_memory().await.unwrap();
        let at = Utc::now();
        store
            .record(&[
                MatchImpression::new("owner", "candidate", Uuid::new_v4(), json!({}), at),
                MatchImpression::new("viewer", "owner", Uuid::new_v4(), json!({}), at),
            ])
            .await
            .unwrap();

        store.invalidate_profile("owner").await.unwrap();

        assert!(store.list_latest("owner", 10).await.unwrap().is_empty());
        assert!(store.list_latest("viewer", 10).await.unwrap().is_empty());
    }
}
