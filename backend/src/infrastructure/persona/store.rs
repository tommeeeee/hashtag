//! Atomic dual-vector persona persistence adapter for SQLite and PostgreSQL/pgvector.
use super::{unavailable, validate_vector, DIM};
use crate::domain::persona::{apply_identity_policy, ProfileIdentity};
use crate::{
    application::services::persona::PersonaIndex,
    domain::error::{AppError, ErrorKind},
    infrastructure::store::Store,
};
use async_trait::async_trait;
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::OnceCell;

/// Apply selective opt-in constraints before the neighbour limit. The domain
/// rechecks all facts after retrieval, including changes during the search.
fn fact_filter(
    pg: bool,
    options: &crate::application::services::persona::PersonaRetrieval,
    values: &mut Vec<sea_orm::Value>,
) -> String {
    let mut sql = String::new();
    if options.needs_chart {
        let legacy = if pg {
            "p.data::jsonb #>> '{birth_chart,sun_sign}'"
        } else {
            "json_extract(p.data,'$.birth_chart.sun_sign')"
        };
        sql.push_str(&format!(" AND (EXISTS (SELECT 1 FROM records c WHERE c.kind='birth_chart_revision' AND c.owner=p.owner) OR EXISTS (SELECT 1 FROM records c WHERE c.kind='natal_chart' AND c.id=p.owner AND c.data<>'null') OR ({legacy}) IS NOT NULL)"));
    }
    if options.look.is_some() || options.monthly_thb.is_some() {
        sql.push_str(
            " AND EXISTS (SELECT 1 FROM records f WHERE f.kind='match_facts' AND f.id=p.owner",
        );
        if let Some(look) = options.look {
            let expr = if pg {
                "f.data::jsonb ->> 'look'"
            } else {
                "json_extract(f.data,'$.look')"
            };
            values.push(look.to_owned().into());
            sql.push_str(&format!(" AND ({expr})=${}", values.len()));
        }
        if let Some((min, max)) = options.monthly_thb {
            let expr = if pg {
                "(f.data::jsonb ->> 'monthly_thb')::bigint"
            } else {
                "json_extract(f.data,'$.monthly_thb')"
            };
            values.push(i64::from(min).into());
            values.push(i64::from(max).into());
            sql.push_str(&format!(
                " AND ({expr}) BETWEEN ${} AND ${}",
                values.len() - 1,
                values.len()
            ));
        }
        sql.push(')');
    }
    sql
}

#[derive(Clone)]
pub struct PersonaStore {
    store: Store,
    initialized: Arc<OnceCell<()>>,
}
impl PersonaStore {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            initialized: Arc::new(OnceCell::new()),
        }
    }
    pub async fn ensure_schema(&self) -> Result<(), AppError> {
        self.initialized.get_or_try_init(||async {
   let pg=self.store.db.get_database_backend()==DatabaseBackend::Postgres;
   let vector_type=if pg{"vector(1536)"}else{"TEXT"};
   if pg{self.execute("CREATE EXTENSION IF NOT EXISTS vector",vec![]).await?;}
   self.execute(&format!("CREATE TABLE IF NOT EXISTS persona_profiles(owner TEXT PRIMARY KEY,data TEXT NOT NULL,self_embedding {vector_type} NOT NULL,preference_embedding {vector_type} NOT NULL,embedding_model TEXT NOT NULL)"),vec![]).await?;
   self.execute("CREATE INDEX IF NOT EXISTS idx_persona_profiles_model ON persona_profiles(embedding_model)",vec![]).await?;
   if pg{self.execute("CREATE INDEX IF NOT EXISTS persona_self_hnsw ON persona_profiles USING hnsw(self_embedding vector_cosine_ops)",vec![]).await?;self.execute("CREATE INDEX IF NOT EXISTS persona_preference_hnsw ON persona_profiles USING hnsw(preference_embedding vector_cosine_ops)",vec![]).await?;}
   Ok::<(),AppError>(())
  }).await?;
        Ok(())
    }
    async fn execute(&self, sql: &str, values: Vec<sea_orm::Value>) -> Result<(), AppError> {
        self.store
            .db
            .execute(Statement::from_sql_and_values(
                self.store.db.get_database_backend(),
                sql,
                values,
            ))
            .await
            .map_err(|e| {
                tracing::error!(error=%e,"persona persistence failed");
                AppError(ErrorKind::Internal, "Persona persistence failed".into())
            })?;
        Ok(())
    }
}
#[async_trait]
impl PersonaIndex for PersonaStore {
    async fn publish(
        &self,
        owner: &str,
        record: &Value,
        self_vector: &[f32],
        preference_vector: &[f32],
    ) -> Result<(), AppError> {
        self.ensure_schema().await?;
        validate_vector(self_vector, DIM)?;
        validate_vector(preference_vector, DIM)?;
        let a = serde_json::to_string(self_vector).map_err(|_| unavailable("Invalid embedding"))?;
        let b = serde_json::to_string(preference_vector)
            .map_err(|_| unavailable("Invalid embedding"))?;
        let pg = self.store.db.get_database_backend() == DatabaseBackend::Postgres;
        let sql = if pg {
            "INSERT INTO persona_profiles(owner,data,self_embedding,preference_embedding,embedding_model) VALUES($1,$2,$3::vector,$4::vector,$5) ON CONFLICT(owner) DO UPDATE SET data=EXCLUDED.data,self_embedding=EXCLUDED.self_embedding,preference_embedding=EXCLUDED.preference_embedding,embedding_model=EXCLUDED.embedding_model WHERE persona_profiles.data=$6"
        } else {
            "INSERT INTO persona_profiles(owner,data,self_embedding,preference_embedding,embedding_model) VALUES(?,?,?,?,?) ON CONFLICT(owner) DO UPDATE SET data=excluded.data,self_embedding=excluded.self_embedding,preference_embedding=excluded.preference_embedding,embedding_model=excluded.embedding_model WHERE persona_profiles.data=?"
        };
        let model = record["embedding_model"]
            .as_str()
            .unwrap_or("unknown")
            .to_owned();
        let tx = self
            .store
            .db
            .begin()
            .await
            .map_err(|_| unavailable("Cannot begin persona publication"))?;
        let previous_row = tx
            .query_one(Statement::from_sql_and_values(
                self.store.db.get_database_backend(),
                if pg {
                    "SELECT data FROM persona_profiles WHERE owner=$1 FOR UPDATE"
                } else {
                    "SELECT data FROM persona_profiles WHERE owner=?"
                },
                vec![owner.to_owned().into()],
            ))
            .await
            .map_err(|_| unavailable("Cannot lock profile identity"))?;
        let previous_data: Option<String> = previous_row
            .map(|row| row.try_get("", "data"))
            .transpose()
            .map_err(|_| unavailable("Invalid profile identity record"))?;
        let previous: Option<Value> = previous_data
            .as_ref()
            .map(|data| serde_json::from_str(data))
            .transpose()
            .map_err(|_| unavailable("Invalid profile identity record"))?;
        let old_identity = previous.as_ref().map(ProfileIdentity::from_record);
        let proposed = ProfileIdentity::from_record(record);
        let identity = apply_identity_policy(old_identity.as_ref(), &proposed)
            .map_err(|message| AppError(ErrorKind::Conflict, message))?;
        let mut record = record.clone();
        record["identity"] =
            serde_json::to_value(identity).map_err(|_| unavailable("Invalid profile identity"))?;
        let write = tx
            .execute(Statement::from_sql_and_values(
                self.store.db.get_database_backend(),
                sql,
                vec![
                    owner.to_owned().into(),
                    record.to_string().into(),
                    a.clone().into(),
                    b.into(),
                    model.clone().into(),
                    previous_data.into(),
                ],
            ))
            .await
            .map_err(|e| {
                tracing::error!(error=%e,"atomic persona publication failed");
                unavailable("Cannot publish persona")
            })?;
        if write.rows_affected() != 1 {
            return Err(AppError(
                ErrorKind::Conflict,
                "Profile changed concurrently; reload before saving".into(),
            ));
        }
        // The record lookup is used by social authorization; publish it in the SAME transaction.
        tx.execute(Statement::from_sql_and_values(self.store.db.get_database_backend(),"INSERT INTO records(kind,id,owner,peer,data) VALUES('persona', $1,$1,'',$2) ON CONFLICT(kind,id) DO UPDATE SET data=excluded.data",vec![owner.to_owned().into(),record.to_string().into()])).await.map_err(|_|unavailable("Cannot publish persona lookup"))?;
        if pg {
            let _ = tx.execute(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "INSERT INTO profile_vectors(profile_id, embedding, model, profile_fingerprint) VALUES ($1, $2::vector, $3, $4) ON CONFLICT(profile_id) DO UPDATE SET embedding=EXCLUDED.embedding, model=EXCLUDED.model, profile_fingerprint=EXCLUDED.profile_fingerprint, updated_at=now()",
                vec![
                    owner.to_owned().into(),
                    a.into(),
                    model.into(),
                    record["self_prompt"].as_str().unwrap_or("").to_owned().into(),
                ],
            )).await;
        }
        tx.commit()
            .await
            .map_err(|_| unavailable("Cannot commit persona publication"))?;
        Ok(())
    }
    async fn get(&self, owner: &str) -> Result<Option<Value>, AppError> {
        self.ensure_schema().await?;
        let row = self
            .store
            .db
            .query_one(Statement::from_sql_and_values(
                self.store.db.get_database_backend(),
                "SELECT data FROM persona_profiles WHERE owner=$1",
                vec![owner.to_owned().into()],
            ))
            .await
            .map_err(|_| unavailable("Cannot read persona"))?;
        row.map(|r| {
            let s: String = r
                .try_get("", "data")
                .map_err(|_| unavailable("Invalid stored persona"))?;
            serde_json::from_str(&s).map_err(|_| unavailable("Invalid stored persona"))
        })
        .transpose()
    }
    async fn retrieve_for_llm(
        &self,
        owner: &str,
        exclude: &[String],
        options: &crate::application::services::persona::PersonaRetrieval,
    ) -> Result<Vec<(String, Value)>, AppError> {
        self.ensure_schema().await?;
        let backend = self.store.db.get_database_backend();
        let pg = backend == DatabaseBackend::Postgres;
        let gender = if pg {
            "p.data::jsonb #>> '{persona,self_profile,gender}'"
        } else {
            "json_extract(p.data, '$.persona.self_profile.gender')"
        };
        let age = if pg {
            "CASE WHEN (p.data::jsonb #>> '{persona,self_profile,age}') ~ '^[0-9]{1,3}$' THEN (p.data::jsonb #>> '{persona,self_profile,age}')::int ELSE NULL END"
        } else {
            "CAST(json_extract(p.data, '$.persona.self_profile.age') AS INTEGER)"
        };
        let mut values: Vec<sea_orm::Value> = vec![
            owner.to_owned().into(),
            options.required_gender.clone().into(),
            options.min_age.map(|x| x as i32).into(),
            options.max_age.map(|x| x as i32).into(),
            (options.per_direction_limit.min(600) as i64).into(),
        ];
        let seen = if exclude.is_empty() {
            String::new()
        } else {
            let marks: Vec<_> = exclude
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    values.push(id.clone().into());
                    format!("${}", i + 6)
                })
                .collect();
            format!(" AND p.owner NOT IN ({})", marks.join(","))
        };
        let facts = fact_filter(pg, options, &mut values);
        let gender_arg = if pg { "$2::text" } else { "$2" };
        let min_arg = if pg { "$3::int" } else { "$3" };
        let max_arg = if pg { "$4::int" } else { "$4" };
        let sql = format!("SELECT p.owner,p.data FROM persona_profiles p WHERE p.owner<>$1 AND p.embedding_model=(SELECT embedding_model FROM persona_profiles WHERE owner=$1) AND ({gender_arg} IS NULL OR ({gender})={gender_arg}) AND ({min_arg} IS NULL OR ({age})>={min_arg}) AND ({max_arg} IS NULL OR ({age})<={max_arg}){seen}{facts} AND NOT EXISTS (SELECT 1 FROM records b WHERE b.kind='block' AND ((b.owner=$1 AND b.peer=p.owner) OR (b.owner=p.owner AND b.peer=$1))) ORDER BY p.owner LIMIT $5");
        let rows = self
            .store
            .db
            .query_all(Statement::from_sql_and_values(backend, &sql, values))
            .await
            .map_err(|e| {
                tracing::error!(error=%e, "LLM candidate retrieval failed");
                unavailable("LLM candidate retrieval failed")
            })?;
        rows.into_iter()
            .map(|row| {
                let id: String = row
                    .try_get("", "owner")
                    .map_err(|_| unavailable("Invalid candidate id"))?;
                let data: String = row
                    .try_get("", "data")
                    .map_err(|_| unavailable("Invalid candidate data"))?;
                Ok((
                    id,
                    serde_json::from_str(&data)
                        .map_err(|_| unavailable("Invalid candidate persona"))?,
                ))
            })
            .collect()
    }
    async fn retrieve(
        &self,
        owner: &str,
        _self_vector: &[f32],
        preference_vector: &[f32],
        exclude: &[String],
        options: &crate::application::services::persona::PersonaRetrieval,
    ) -> Result<Vec<(String, Value)>, AppError> {
        self.ensure_schema().await?;
        let pg = self.store.db.get_database_backend() == DatabaseBackend::Postgres;
        let rows = if pg {
            // Both directions use independent nearest-neighbor retrieval. Blocks, model version,
            // already-seen candidates and the viewer's hard gender requirement are excluded BEFORE
            // each ANN limit, otherwise the fixed LIMIT is spent on people who can never match
            // (already shown, or hard-ineligible), producing a false-empty result.
            let preference_override = if preference_vector.is_empty() {
                None
            } else {
                validate_vector(preference_vector, DIM)?;
                Some(
                    serde_json::to_string(preference_vector)
                        .map_err(|_| unavailable("Invalid search vector"))?,
                )
            };
            let mut values: Vec<sea_orm::sea_query::Value> = vec![
                owner.to_owned().into(),
                preference_override.into(),
                options.required_gender.clone().into(),
                options.min_age.map(|n| n as i32).into(),
                options.max_age.map(|n| n as i32).into(),
                (options.per_direction_limit.clamp(1, 600) as i64).into(),
            ];
            let seen_filter = if exclude.is_empty() {
                String::new()
            } else {
                let placeholders: Vec<String> = exclude
                    .iter()
                    .enumerate()
                    .map(|(idx, id)| {
                        values.push(id.clone().into());
                        format!("${}", idx + 7)
                    })
                    .collect();
                format!(" AND p.owner NOT IN ({})", placeholders.join(","))
            };
            // Structured gender filter on the stored persona; NULL disables it. Applied inside
            // `eligible` so the ANN LIMIT ranks only gender-eligible candidates.
            let facts = fact_filter(true, options, &mut values);
            let gender_filter = " AND ($3::text IS NULL OR p.data::jsonb #>> '{persona,self_profile,gender}' = $3::text)";
            let age = "CASE WHEN (p.data::jsonb #>> '{persona,self_profile,age}') ~ '^[0-9]{1,3}$' THEN (p.data::jsonb #>> '{persona,self_profile,age}')::int ELSE NULL END";
            let age_filter = format!(" AND ($4::int IS NULL OR ({age}) >= $4::int) AND ($5::int IS NULL OR ({age}) <= $5::int)");
            let sql = format!(
                r#"WITH viewer AS (SELECT self_embedding,COALESCE($2::vector,preference_embedding) AS preference_embedding,embedding_model FROM persona_profiles WHERE owner=$1), eligible AS NOT MATERIALIZED (SELECT p.* FROM persona_profiles p,viewer v WHERE p.owner<>$1 AND p.embedding_model=v.embedding_model{gender_filter}{age_filter}{seen_filter}{facts} AND NOT EXISTS (SELECT 1 FROM records b WHERE b.kind='block' AND ((b.owner=$1 AND b.peer=p.owner) OR (b.owner=p.owner AND b.peer=$1)))), forward AS (SELECT p.owner FROM eligible p ORDER BY p.self_embedding <=> (SELECT preference_embedding FROM viewer) LIMIT $6), reverse AS (SELECT p.owner FROM eligible p ORDER BY p.preference_embedding <=> (SELECT self_embedding FROM viewer) LIMIT $6) SELECT p.owner,p.data FROM persona_profiles p JOIN (SELECT owner FROM forward UNION SELECT owner FROM reverse) c ON c.owner=p.owner"#
            );
            self.store
                .db
                .query_all(Statement::from_sql_and_values(
                    DatabaseBackend::Postgres,
                    &sql,
                    values,
                ))
                .await
                .map_err(|e| {
                    tracing::error!(error=%e,"dual vector retrieval failed");
                    unavailable("Dual vector retrieval failed")
                })?
        } else {
            // SQLite has no ANN index. Use the same bounded, filtered scan as fallback.
            return self.retrieve_for_llm(owner, exclude, options).await;
        };
        rows.into_iter()
            .map(|row| {
                let id: String = row
                    .try_get("", "owner")
                    .map_err(|_| unavailable("Invalid candidate"))?;
                let data: String = row
                    .try_get("", "data")
                    .map_err(|_| unavailable("Invalid candidate"))?;
                Ok((
                    id,
                    serde_json::from_str(&data)
                        .map_err(|_| unavailable("Invalid candidate persona"))?,
                ))
            })
            // SQLite has no ANN limit to protect, so the exclusion is applied after the fetch.
            .filter(|row: &Result<(String, Value), AppError>| {
                row.as_ref()
                    .map(|(id, _)| !exclude.contains(id))
                    .unwrap_or(true)
            })
            .collect()
    }
}
