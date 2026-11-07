//! Profile use cases: persisted forms plus the reviewed-persona bridge.

use super::super::services::{
    support::{compute_profile_fingerprint, invalid, missing, user},
    AppResult, Services,
};
use crate::domain::{
    entities::{Candidate, Profile},
    error::AppError,
};
use chrono::Utc;
use serde_json::{json, Value};

pub async fn profile_get(service: &Services, token: Option<&str>) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    store.get("profile", &uid).await?.ok_or_else(missing)
}

pub async fn profile_put(service: &Services, token: Option<&str>, mut p: Profile) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    p.validate(Utc::now().date_naive())?;
    p.id = uid.clone();

    let new_fingerprint = compute_profile_fingerprint(&p);
    let mut should_reindex = true;

    // Cost Bomb #3 Fix: Compare new profile searchable content against existing stored fingerprint
    if let Ok(Some(existing_val)) = store.get("profile", &uid).await {
        if let Ok(existing_profile) = serde_json::from_value::<Profile>(existing_val.clone()) {
            let existing_fingerprint = compute_profile_fingerprint(&existing_profile);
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
    }

    if should_reindex {
        service.matcher.index_profile(&p).await?;
    } else {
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
    Ok(value)
}

/// Bridge consent/chat to reviewed prompt profiles without manufacturing required form fields.
pub(crate) async fn social_profile(
    service: &Services,
    uid: &str,
) -> Result<Option<Value>, AppError> {
    let repo = service.repository.as_ref();
    if let Some(record) = repo.get("persona", uid).await? {
        let persona: crate::domain::persona::Persona =
            serde_json::from_value(record["persona"].clone())
                .map_err(|_| invalid("Invalid reviewed persona"))?;
        let p = persona.self_profile;
        return Ok(Some(json!({
            "id":uid,
            "display_name":p.display_name.unwrap_or_else(||format!("Member {}",uid.chars().take(6).collect::<String>())),
            "education":p.education.unwrap_or_default(),"occupation":p.occupation.unwrap_or_default(),
            "country":p.country.unwrap_or_default(),"gender":p.gender.unwrap_or_default(),
            "hobbies":p.traits.into_iter().map(|t|t.value).collect::<Vec<_>>()
        })));
    }
    if let Some(profile) = repo.get("profile", uid).await? {
        let p: Profile =
            serde_json::from_value(profile).map_err(|_| invalid("Invalid stored profile"))?;
        return serde_json::to_value(Candidate::from(&p))
            .map(Some)
            .map_err(|_| invalid("Invalid public profile"));
    }
    Ok(None)
}
