//! Profile use cases: persisted forms plus the reviewed-persona bridge.

use super::super::services::{
    support::{
        compute_profile_fingerprint, invalid, mark_matching_invalidation, missing,
        retry_matching_invalidation, user,
    },
    AppResult, Services,
};
use crate::domain::{
    entities::{Candidate, Profile},
    error::AppError,
};
use chrono::Utc;
use serde_json::{json, Value};

#[tracing::instrument(skip(service, token), fields(user_id = tracing::field::Empty))]
pub async fn profile_get(service: &Services, token: Option<&str>) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    store.get("profile", &uid).await?.ok_or_else(missing)
}

#[tracing::instrument(
    skip(service, token, p),
    fields(user_id = tracing::field::Empty, reindex = tracing::field::Empty)
)]
pub async fn profile_put(service: &Services, token: Option<&str>, mut p: Profile) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    retry_matching_invalidation(
        store,
        service.query_cache.as_deref(),
        service
            .persona
            .as_ref()
            .map(|persona| persona.history.as_ref()),
        &uid,
    )
    .await?;
    p.validate(Utc::now().date_naive())?;
    p.id = uid.clone();

    let new_fingerprint = compute_profile_fingerprint(&p);
    let existing_val = store.get("profile", &uid).await?;
    let existing_profile = existing_val
        .as_ref()
        .and_then(|value| serde_json::from_value::<Profile>(value.clone()).ok());
    let invalidate_matching_data = existing_profile.as_ref().is_none_or(|old| {
        old.astrology_consent != p.astrology_consent
            || old.birth_date != p.birth_date
            || old.birth_chart != p.birth_chart
    });
    if invalidate_matching_data {
        mark_matching_invalidation(store, &uid).await?;
    }
    let mut should_reindex = true;

    // Cost Bomb #3 Fix: Compare new profile searchable content against existing stored fingerprint
    if let (Some(existing_val), Some(existing_profile)) =
        (existing_val.as_ref(), existing_profile.as_ref())
    {
        let existing_fingerprint = compute_profile_fingerprint(existing_profile);
        if existing_fingerprint == new_fingerprint {
            let emb_absent = match store.get("embedding", &uid).await {
                Ok(Some(_)) => false,
                Ok(None) => existing_val.get("profile_fingerprint").is_none(),
                Err(_) => false,
            };
            if !emb_absent {
                should_reindex = false;
            }
        }
    }

    if should_reindex {
        tracing::Span::current().record("reindex", true);
        service.matcher.index_profile(&p).await?;
    } else {
        tracing::Span::current().record("reindex", false);
        tracing::info!(
            profile_id = %uid,
            fingerprint = %new_fingerprint,
            "Skipping profile re-embedding: searchable content unchanged"
        );
    }

    let mut value = serde_json::to_value(&p).map_err(|_| invalid("Invalid profile"))?;
    if let Some(map) = value.as_object_mut() {
        map.insert("profile_fingerprint".into(), json!(new_fingerprint));
    }
    store.put("profile", &uid, &uid, "", value.clone()).await?;
    if invalidate_matching_data {
        mark_matching_invalidation(store, &uid).await?;
        retry_matching_invalidation(
            store,
            service.query_cache.as_deref(),
            service
                .persona
                .as_ref()
                .map(|persona| persona.history.as_ref()),
            &uid,
        )
        .await?;
    }
    Ok(value)
}

/// Format a social profile from preloaded `persona` or `profile` records (used by single and batch lookups).
pub(crate) fn format_social_profile(
    uid: &str,
    persona_rec: Option<&Value>,
    profile_rec: Option<&Value>,
) -> Result<Option<Value>, AppError> {
    if let Some(record) = persona_rec {
        let persona: crate::domain::persona::Persona =
            serde_json::from_value(record["persona"].clone())
                .map_err(|_| invalid("Invalid reviewed persona"))?;
        let p = persona.self_profile;
        let archetypes: Vec<String> = record
            .get("visual_archetypes")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .or_else(|| {
                profile_rec
                    .and_then(|pr| pr.get("visual_archetypes"))
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
            })
            .unwrap_or_default();
        let summary: Option<String> = record
            .get("visual_summary")
            .and_then(|v| v.as_str().map(String::from))
            .or_else(|| {
                profile_rec
                    .and_then(|pr| pr.get("visual_summary"))
                    .and_then(|v| v.as_str().map(String::from))
            });

        return Ok(Some(json!({
            "id": uid,
            "display_name": p.display_name.unwrap_or_else(|| format!("Member {}", uid.chars().take(6).collect::<String>())),
            "education": p.education.unwrap_or_default(),
            "occupation": p.occupation.unwrap_or_default(),
            "country": p.country.unwrap_or_default(),
            "gender": p.gender.unwrap_or_default(),
            "hobbies": p.traits.into_iter().map(|t| t.value).collect::<Vec<_>>(),
            "visual_archetypes": archetypes,
            "visual_summary": summary,
        })));
    }
    if let Some(profile) = profile_rec {
        let p: Profile = serde_json::from_value(profile.clone())
            .map_err(|_| invalid("Invalid stored profile"))?;
        return serde_json::to_value(Candidate::from(&p))
            .map(Some)
            .map_err(|_| invalid("Invalid public profile"));
    }
    Ok(None)
}

/// Bridge consent/chat to reviewed prompt profiles without manufacturing required form fields.
pub(crate) async fn social_profile(
    service: &Services,
    uid: &str,
) -> Result<Option<Value>, AppError> {
    let repo = service.repository.as_ref();
    if let Some(record) = repo.get("persona", uid).await? {
        return format_social_profile(uid, Some(&record), None);
    }
    if let Some(profile) = repo.get("profile", uid).await? {
        return format_social_profile(uid, None, Some(&profile));
    }
    Ok(None)
}

#[derive(serde::Deserialize)]
pub struct BirthChartImageInput {
    pub image_base64: String,
    pub birth_date: Option<String>,
    pub file_name: Option<String>,
}

/// Chart interpretation and profile persistence belong to the application layer.
#[tracing::instrument(
    skip(service, token, input),
    fields(user_id = tracing::field::Empty, image_base64_bytes = input.image_base64.len())
)]
pub async fn interpret_birth_chart(
    service: &Services,
    token: Option<&str>,
    input: BirthChartImageInput,
) -> AppResult {
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let existing = service.repository.get("profile", &uid).await?;
    let birth_date = input.birth_date.or_else(|| {
        existing
            .as_ref()
            .and_then(|p| p["birth_date"].as_str().map(str::to_owned))
    });
    let interpreter = service.birth_chart.as_ref().ok_or_else(|| {
        AppError(
            crate::domain::error::ErrorKind::Unavailable,
            "Birth chart interpretation is not configured".into(),
        )
    })?;
    let reading = interpreter
        .interpret(
            &input.image_base64,
            birth_date.as_deref(),
            input.file_name.as_deref(),
        )
        .await?;
    reading
        .validate()
        .map_err(|message| AppError(crate::domain::error::ErrorKind::Unavailable, message))?;

    if service
        .persona
        .as_ref()
        .is_some_and(|p| p.ai.mode() == "local")
    {
        return Ok(
            json!({"status":"preview","interpretation":reading,"birth_chart":reading.summary_text}),
        );
    }
    // Keep private placements out of general profile embeddings and public evidence.
    service
        .repository
        .put("natal_chart", &uid, &uid, "", json!(reading))
        .await?;

    Ok(json!({
        "status": "interpreted",
        "embedding_indexed": false,
        "interpretation": reading,
        "birth_chart": reading.summary_text
    }))
}
