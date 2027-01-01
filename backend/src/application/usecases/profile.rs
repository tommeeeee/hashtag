//! Profile use cases: persisted forms plus the reviewed-persona bridge.

use super::super::services::{
    support::{compute_profile_fingerprint, invalid, missing, user},
    AppResult, Services,
};
use super::profile_details::require_astrology_consent;
use crate::domain::{
    chart_generation::{self, BirthRecordInput, ChartRevision},
    entities::{Candidate, Profile},
    error::AppError,
    profile_details::ProfileDetails,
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

pub async fn birth_charts_get(service: &Services, token: Option<&str>) -> AppResult {
    let uid = user(service.repository.as_ref(), token).await?;
    let revisions = service
        .repository
        .list("birth_chart_revision", Some(&uid))
        .await?;
    let latest = |system: &str| {
        revisions
            .iter()
            .filter(|value| value["system"].as_str() == Some(system))
            .max_by_key(|value| value["revision"].as_u64().unwrap_or_default())
            .cloned()
    };
    Ok(json!({
        "western": latest("western.natal"),
        "bazi": latest("bazi.four-pillars")
    }))
}

pub async fn birth_charts_generate(
    service: &Services,
    token: Option<&str>,
    input: BirthRecordInput,
) -> AppResult {
    let uid = user(service.repository.as_ref(), token).await?;
    let revisions = service
        .repository
        .list("birth_chart_revision", Some(&uid))
        .await?;
    let next_revision = |system: &str| {
        revisions
            .iter()
            .filter(|value| value["system"].as_str() == Some(system))
            .map(|value| value["revision"].as_u64().unwrap_or_default() as u32)
            .max()
            .unwrap_or_default()
            .saturating_add(1)
            .max(1)
    };
    let charts = chart_generation::generate(
        &input,
        &uid,
        next_revision("western.natal"),
        next_revision("bazi.four-pillars"),
    )
    .map_err(|message| AppError(crate::domain::error::ErrorKind::Invalid, message))?;
    persist_chart(service, &uid, &charts.western).await?;
    persist_chart(service, &uid, &charts.bazi).await?;
    Ok(json!({"western":charts.western,"bazi":charts.bazi}))
}

pub async fn birth_charts_clear(service: &Services, token: Option<&str>) -> AppResult {
    let uid = user(service.repository.as_ref(), token).await?;
    let revisions = service
        .repository
        .list("birth_chart_revision", Some(&uid))
        .await?;
    for revision in revisions {
        if let Some(id) = revision["chart_id"].as_str() {
            service
                .repository
                .delete_owned("birth_chart_revision", id, &uid)
                .await?;
        }
    }
    Ok(json!({"status":"deleted","charts":[]}))
}

async fn persist_chart(
    service: &Services,
    uid: &str,
    chart: &ChartRevision,
) -> Result<(), AppError> {
    let value = serde_json::to_value(chart).map_err(|_| invalid("Invalid generated chart"))?;
    service
        .repository
        .put("birth_chart_revision", &chart.chart_id, uid, "", value)
        .await
}

#[tracing::instrument(
    skip(service, token, p),
    fields(user_id = tracing::field::Empty, reindex = tracing::field::Empty)
)]
pub async fn profile_put(service: &Services, token: Option<&str>, mut p: Profile) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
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
    Ok(value)
}

/// Format a social profile from preloaded `persona` or `profile` records (used by single and batch lookups).
pub(crate) fn format_social_profile(
    uid: &str,
    persona_rec: Option<&Value>,
    profile_rec: Option<&Value>,
    details_rec: Option<&Value>,
) -> Result<Option<Value>, AppError> {
    let display_mbti = details_rec
        .map(|record| {
            serde_json::from_value::<ProfileDetails>(record.clone())
                .map_err(|_| invalid("Invalid saved profile details"))
        })
        .transpose()?
        .filter(|details| details.mbti_display_consent)
        .and_then(|details| details.mbti_type)
        .map(|value| serde_json::to_value(value).map_err(|_| invalid("Invalid MBTI type")))
        .transpose()?;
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

        let mut public = json!({
            "id": uid,
            "display_name": p.display_name.unwrap_or_else(|| format!("Member {}", uid.chars().take(6).collect::<String>())),
            "education": p.education.unwrap_or_default(),
            "occupation": p.occupation.unwrap_or_default(),
            "country": p.country.unwrap_or_default(),
            "gender": p.gender.unwrap_or_default(),
            "hobbies": p.traits.into_iter().map(|t| t.value).collect::<Vec<_>>(),
            "visual_archetypes": archetypes,
            "visual_summary": summary,
        });
        if let Some(mbti) = display_mbti {
            public["mbti_type"] = mbti;
        }
        return Ok(Some(public));
    }
    if let Some(profile) = profile_rec {
        let p: Profile = serde_json::from_value(profile.clone())
            .map_err(|_| invalid("Invalid stored profile"))?;
        let mut public = serde_json::to_value(Candidate::from(&p))
            .map_err(|_| invalid("Invalid public profile"))?;
        if let Some(mbti) = display_mbti {
            public["mbti_type"] = mbti;
        }
        return Ok(Some(public));
    }
    Ok(None)
}

/// Bridge consent/chat to reviewed prompt profiles without manufacturing required form fields.
pub(crate) async fn social_profile(
    service: &Services,
    uid: &str,
) -> Result<Option<Value>, AppError> {
    let repo = service.repository.as_ref();
    let details = repo.get("profile_details", uid).await?;
    let profile = repo.get("profile", uid).await?;
    if let Some(record) = repo.get("persona", uid).await? {
        return format_social_profile(uid, Some(&record), profile.as_ref(), details.as_ref());
    }
    if profile.is_some() {
        return format_social_profile(uid, None, profile.as_ref(), details.as_ref());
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
    require_astrology_consent(service.repository.as_ref(), &uid).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn profile_record() -> Value {
        json!({
            "id":"owner",
            "display_name":"Member",
            "status":"available",
            "education":"University",
            "birth_date":"1990-01-01",
            "gender":"woman",
            "occupation":"Designer",
            "hobbies":["reading"],
            "preferences":"kind",
            "country":"Thailand",
            "birth_chart":"private"
        })
    }

    #[test]
    fn public_mbti_requires_display_consent_not_matching_consent() {
        let profile = profile_record();
        let details = json!({
            "mbti_type":"INFJ",
            "mbti_display_consent":true,
            "mbti_matching_consent":false
        });
        let public = format_social_profile("owner", None, Some(&profile), Some(&details))
            .unwrap()
            .unwrap();
        assert_eq!(public["mbti_type"], "INFJ");
        for field in ["birth_date", "birth_chart", "status", "preferences"] {
            assert!(public.get(field).is_none());
        }

        let hidden = json!({
            "mbti_type":"INFJ",
            "mbti_display_consent":false,
            "mbti_matching_consent":true
        });
        let public = format_social_profile("owner", None, Some(&profile), Some(&hidden))
            .unwrap()
            .unwrap();
        assert!(public.get("mbti_type").is_none());
    }
}
