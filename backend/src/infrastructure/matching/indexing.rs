//! Profile-to-chunk decomposition, embedding generation, and vector indexing.
use super::{age, normalize_gender, EmbeddingRecord, Provider, DEMO_DIM, MAX_CANDIDATES};
use crate::domain::entities::{Candidate, Profile};
use crate::domain::rag_chunks::{
    decompose_user_profile, Gender, HabitStatus, HardFilterMetadata, Intent, ProfileChunk,
    UserProfileInput,
};
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};
use serde_json::json;
use std::collections::HashMap;

pub(super) fn profile_source(p: &Profile) -> String {
    // Explicitly omit income/status, date of birth and birth chart from external retrieval context.
    format!(
        "{} {} {} {} {} {}",
        p.education,
        p.gender,
        p.occupation,
        p.hobbies.join(" "),
        p.preferences,
        p.country
    )
}

pub async fn embed_profile(profile: &Profile) -> Result<EmbeddingRecord, String> {
    let provider = Provider::from_env()?;
    let source = profile_source(profile);
    let mut vectors = provider.embeddings(std::slice::from_ref(&source)).await?;
    Ok(EmbeddingRecord {
        profile_id: profile.id.clone(),
        model: provider.embedding_model,
        source,
        vector: vectors.remove(0),
    })
}

pub async fn build_embeddings(
    profiles: &[Profile],
    cached: &[EmbeddingRecord],
) -> Result<Vec<EmbeddingRecord>, String> {
    let provider = Provider::from_env()?;
    let cached: HashMap<&str, &EmbeddingRecord> =
        cached.iter().map(|r| (r.profile_id.as_str(), r)).collect();
    let mut result = Vec::new();
    let mut missing = Vec::new();
    for p in profiles.iter().take(MAX_CANDIDATES) {
        let source = profile_source(p);
        if let Some(record) = cached.get(p.id.as_str()).filter(|r| {
            r.model == provider.embedding_model
                && r.source == source
                && validate_vector(&r.vector, provider.dimensions).is_ok()
        }) {
            result.push((*record).clone());
        } else {
            missing.push((p.id.clone(), source));
        }
    }
    for batch in missing.chunks(64) {
        let vectors = provider
            .embeddings(&batch.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>())
            .await?;
        for ((id, source), vector) in batch.iter().zip(vectors) {
            result.push(EmbeddingRecord {
                profile_id: id.clone(),
                model: provider.embedding_model.clone(),
                source: source.clone(),
                vector,
            });
        }
    }
    Ok(result)
}

pub fn profile_to_chunks(p: &Profile) -> Vec<ProfileChunk> {
    let age_val = age(&p.birth_date).unwrap_or(25) as u8;
    let gender_val = match normalize_gender(&p.gender).as_str() {
        "female" => Gender::Female,
        "male" => Gender::Male,
        _ => Gender::NonBinary,
    };
    let pref_lower = p.preferences.to_lowercase();
    let smoking = if pref_lower.contains("non-smoker")
        || pref_lower.contains("no smoking")
        || pref_lower.contains("ไม่สูบ")
    {
        Some(HabitStatus::Never)
    } else if pref_lower.contains("smoker") || pref_lower.contains("สูบบุหรี่") {
        Some(HabitStatus::Regularly)
    } else {
        None
    };
    let drinking = if pref_lower.contains("non-drinker")
        || pref_lower.contains("no alcohol")
        || pref_lower.contains("ไม่ดื่ม")
    {
        Some(HabitStatus::Never)
    } else if pref_lower.contains("social drinker") || pref_lower.contains("ดื่มเข้าสังคม")
    {
        Some(HabitStatus::Socially)
    } else {
        None
    };
    let intent = if pref_lower.contains("serious")
        || pref_lower.contains("จริงจัง")
        || pref_lower.contains("marriage")
    {
        Some(Intent::SeriousRelationship)
    } else if pref_lower.contains("dating") || pref_lower.contains("เดท") {
        Some(Intent::Dating)
    } else if pref_lower.contains("friend") || pref_lower.contains("เพื่อน") {
        Some(Intent::Friendship)
    } else {
        None
    };

    let metadata = HardFilterMetadata {
        target_gender: None,
        min_age: None,
        max_age: None,
        location: if p.country.is_empty() {
            None
        } else {
            Some(p.country.clone())
        },
        max_distance_km: None,
        intent,
        smoking,
        drinking,
        ..Default::default()
    };

    let lifestyle_hobbies = if p.hobbies.is_empty() {
        p.occupation.clone()
    } else {
        format!("{}. {}", p.hobbies.join(", "), p.occupation)
    };

    let personality_values = format!(
        "Education: {}. Status: {}. Bio: {}",
        p.education, p.status, p.preferences
    );

    let input = UserProfileInput {
        user_id: p.id.clone(),
        display_name: p.display_name.clone(),
        age: age_val,
        gender: gender_val,
        location: p.country.clone(),
        lifestyle_hobbies,
        personality_values,
        ideal_partner_criteria: p.preferences.clone(),
        tags: p.hobbies.clone(),
        metadata,
    };

    decompose_user_profile(&input)
}

/// Decomposes a Candidate into 4 multi-aspect chunks for fast Hybrid RAG explanation.
pub fn candidate_to_chunks(c: &Candidate) -> Vec<ProfileChunk> {
    let lifestyle_text = if c.hobbies.is_empty() {
        c.occupation.clone()
    } else {
        format!("{}. Occupation: {}", c.hobbies.join(", "), c.occupation)
    };
    let personality_text = format!("Education: {}. Occupation: {}", c.education, c.occupation);
    let criteria_text = format!("Location: {}", c.country);
    let gender = match normalize_gender(&c.gender).as_str() {
        "female" => Gender::Female,
        "male" => Gender::Male,
        _ => Gender::NonBinary,
    };

    let input = UserProfileInput {
        user_id: c.id.clone(),
        display_name: c.display_name.clone(),
        age: 25,
        gender,
        location: c.country.clone(),
        lifestyle_hobbies: lifestyle_text,
        personality_values: personality_text,
        ideal_partner_criteria: criteria_text,
        tags: c.hobbies.clone(),
        metadata: HardFilterMetadata {
            location: Some(c.country.clone()),
            ..Default::default()
        },
    };

    decompose_user_profile(&input)
}

pub(super) fn validate_vector(v: &[f32], dimensions: usize) -> Result<(), String> {
    if v.len() != dimensions || v.iter().any(|n| !n.is_finite()) || v.iter().all(|n| *n == 0.0) {
        return Err("Invalid embedding dimensions or values".into());
    }
    Ok(())
}

pub fn cosine(a: &[f32], b: &[f32]) -> f64 {
    if a.len() != b.len() {
        return 0.0;
    }
    let dot: f64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| f64::from(*x) * f64::from(*y))
        .sum();
    let norm_a: f64 = a.iter().map(|x| f64::from(*x).powi(2)).sum();
    let norm_b: f64 = b.iter().map(|x| f64::from(*x).powi(2)).sum();
    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot / (norm_a * norm_b).sqrt()
    }
}

pub(super) fn demo_embedding(input: &str) -> Vec<f32> {
    let text = input
        .to_lowercase()
        .replace("เดินป่า", " hiking ")
        .replace("กาแฟ", " coffee ")
        .replace("หนังสือ", " books ")
        .replace("ท่องเที่ยว", " travel ")
        .replace("ศิลปะ", " art ")
        .replace("ดนตรี", " music ")
        .replace("ทำอาหาร", " cooking ");
    let mut vector = vec![0.0; DEMO_DIM];
    for token in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
    {
        let hash = token.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        vector[hash as usize % DEMO_DIM] += 1.0;
    }
    if vector.iter().all(|v| *v == 0.0) {
        vector[0] = 1.0;
    }
    vector
}

/// Synchronous index publication keeps profile edits searchable without a lossy in-memory job.
pub async fn index_profile(
    store: &crate::infrastructure::store::Store,
    profile: &Profile,
) -> Result<(), String> {
    let record = embed_profile(profile).await?;
    if store.db.get_database_backend() == DatabaseBackend::Postgres {
        if record.vector.len() != 1536 {
            return Err("PostgreSQL schema requires 1536 embedding dimensions".into());
        }
        let literal = serde_json::to_string(&record.vector).map_err(|_| "Invalid embedding")?;

        // Extract criteria columns for optimal hybrid search indexing
        let tags_json = serde_json::to_string(&profile.hobbies).unwrap_or_else(|_| "[]".into());
        let intent = if profile.preferences.to_lowercase().contains("serious") {
            Some("serious_relationship")
        } else if profile.preferences.to_lowercase().contains("dating") {
            Some("dating")
        } else {
            None
        };
        let constraints_json = json!({
            "gender": profile.gender,
            "country": profile.country,
        })
        .to_string();

        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "INSERT INTO profile_vectors(profile_id, embedding, model, profile_fingerprint, tags, intent, exclusions, constraints) \
             VALUES ($1, $2::vector, $3, $4, string_to_array(trim(both '[]' from $5), ',')::text[], $6, '{}'::text[], $7::jsonb) \
             ON CONFLICT(profile_id) DO UPDATE SET \
                embedding = EXCLUDED.embedding, \
                model = EXCLUDED.model, \
                profile_fingerprint = EXCLUDED.profile_fingerprint, \
                tags = EXCLUDED.tags, \
                intent = EXCLUDED.intent, \
                exclusions = EXCLUDED.exclusions, \
                constraints = EXCLUDED.constraints, \
                updated_at = now()",
            vec![
                profile.id.clone().into(),
                literal.clone().into(),
                record.model.clone().into(),
                record.source.clone().into(),
                tags_json.into(),
                intent.into(),
                constraints_json.into(),
            ],
        );

        if let Err(e) = store.db.execute(stmt.clone()).await {
            tracing::warn!(error=%e, "Extended pgvector columns write failed; attempting fallback basic insert");
            store.db.execute(Statement::from_sql_and_values(DatabaseBackend::Postgres,
                "INSERT INTO profile_vectors(profile_id,embedding,model,profile_fingerprint) VALUES ($1,$2::vector,$3,$4) ON CONFLICT(profile_id) DO UPDATE SET embedding=EXCLUDED.embedding,model=EXCLUDED.model,profile_fingerprint=EXCLUDED.profile_fingerprint,updated_at=now()",
                vec![profile.id.clone().into(),literal.clone().into(),record.model.clone().into(),record.source.clone().into()]))
                .await.map_err(|_|"Cannot publish PostgreSQL vector index")?;
        }
        if let Some(ref vdb) = store.vector_db {
            let _ = vdb.execute(stmt).await;
        }
    }
    store
        .put(
            "embedding",
            &profile.id,
            &profile.id,
            "",
            serde_json::to_value(record).map_err(|_| "Cannot serialize embedding")?,
        )
        .await
        .map_err(|_| "Cannot publish embedding cache".to_owned())
}
