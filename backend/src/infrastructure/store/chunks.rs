//! Multi-aspect profile chunks and pgvector similarity search operations.
use super::{Store, StoreError};
use crate::domain::rag_chunks::{ChunkAspect, HardFilterMetadata, ProfileChunk};
use sea_orm::{ConnectionTrait, Statement, TransactionTrait};

impl Store {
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

pub(super) fn without_sql_comments(sql: &str) -> String {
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
