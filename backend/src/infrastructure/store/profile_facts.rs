use super::Store;
use crate::{
    application::ports::ProfileFactsPort,
    domain::{
        error::{AppError, ErrorKind},
        profile_facts::{FactConsent, FactVisibility, ProfileFact},
    },
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sea_orm::{ConnectionTrait, DbErr, Statement};
use serde::Serialize;

fn persistence(error: DbErr) -> AppError {
    tracing::error!(error = %error, "profile fact persistence failed");
    AppError(ErrorKind::Internal, "Profile fact storage failed".into())
}

fn enum_value(value: &impl Serialize) -> Result<String, AppError> {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .ok_or_else(|| AppError(ErrorKind::Internal, "Invalid profile fact enum".into()))
}

fn decode_row(row: &sea_orm::QueryResult) -> Result<ProfileFact, AppError> {
    let data: String = row.try_get("", "data").map_err(persistence)?;
    let mut fact: ProfileFact = serde_json::from_str(&data).map_err(|error| {
        tracing::error!(error = %error, "stored profile fact is invalid");
        AppError(ErrorKind::Internal, "Stored profile fact is invalid".into())
    })?;
    fact.id = row.try_get("", "id").map_err(persistence)?;
    fact.owner_id = row.try_get("", "owner_id").map_err(persistence)?;
    let visibility: String = row.try_get("", "visibility").map_err(persistence)?;
    fact.visibility =
        serde_json::from_value(serde_json::Value::String(visibility)).map_err(|_| {
            AppError(
                ErrorKind::Internal,
                "Stored fact visibility is invalid".into(),
            )
        })?;
    fact.consent = FactConsent {
        use_for_matching: row.try_get("", "matching_consent").map_err(persistence)?,
        disclose_value: row.try_get("", "disclosure_consent").map_err(persistence)?,
    };
    fact.revoked_at = row
        .try_get::<Option<i64>>("", "revoked_at")
        .map_err(persistence)?
        .and_then(|seconds| DateTime::from_timestamp(seconds, 0));
    Ok(fact)
}

#[async_trait]
impl ProfileFactsPort for Store {
    async fn create_profile_fact(&self, fact: &ProfileFact) -> Result<(), AppError> {
        let backend = self.db.get_database_backend();
        let data = serde_json::to_string(fact).map_err(|_| {
            AppError(
                ErrorKind::Internal,
                "Profile fact serialization failed".into(),
            )
        })?;
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO profile_facts \
                 (id, owner_id, fact_key, data, visibility, matching_consent, \
                  disclosure_consent, created_at, expires_at, retention_until, revoked_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
                vec![
                    fact.id.clone().into(),
                    fact.owner_id.clone().into(),
                    enum_value(&fact.key)?.into(),
                    data.into(),
                    enum_value(&fact.visibility)?.into(),
                    fact.consent.use_for_matching.into(),
                    fact.consent.disclose_value.into(),
                    fact.created_at.timestamp().into(),
                    fact.expires_at.timestamp().into(),
                    fact.retention_until.timestamp().into(),
                    Option::<i64>::None.into(),
                ],
            ))
            .await
            .map_err(persistence)?;
        Ok(())
    }

    async fn list_profile_facts(
        &self,
        owner_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<ProfileFact>, AppError> {
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT id, owner_id, data, visibility, matching_consent, disclosure_consent, revoked_at \
                 FROM profile_facts WHERE owner_id = $1 AND retention_until > $2 \
                 ORDER BY created_at DESC, id",
                vec![owner_id.to_owned().into(), now.timestamp().into()],
            ))
            .await
            .map_err(persistence)?;
        rows.iter().map(decode_row).collect()
    }

    async fn revoke_profile_fact(
        &self,
        owner_id: &str,
        fact_id: &str,
        revoked_at: DateTime<Utc>,
    ) -> Result<bool, AppError> {
        let result = self
            .db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE profile_facts SET matching_consent = FALSE, \
                 disclosure_consent = FALSE, revoked_at = $3 \
                 WHERE owner_id = $1 AND id = $2 AND revoked_at IS NULL",
                vec![
                    owner_id.to_owned().into(),
                    fact_id.to_owned().into(),
                    revoked_at.timestamp().into(),
                ],
            ))
            .await
            .map_err(persistence)?;
        Ok(result.rows_affected() == 1)
    }
}

impl Store {
    pub async fn purge_expired_profile_facts(&self, now: DateTime<Utc>) -> Result<u64, DbErr> {
        let result = self
            .db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "DELETE FROM profile_facts WHERE retention_until <= $1",
                vec![now.timestamp().into()],
            ))
            .await?;
        Ok(result.rows_affected())
    }
}
