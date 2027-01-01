//! Two-prompt persona HTTP handlers (v2 onboarding and reciprocal matching).

use super::super::{middleware::enforce_user_rate_limit, token, ApiResult, AppState, HttpError};
use crate::application::services::persona::PersonaServices;
use crate::application::services::support::user;
use crate::application::usecases::persona::{self, ConfirmRequest, ExtractRequest};
use crate::domain::error::{AppError, ErrorKind};
use axum::{extract::State, http::HeaderMap, Json};

fn persona_service(
    service: &crate::application::services::Services,
) -> Result<&PersonaServices, HttpError> {
    service.persona.as_deref().ok_or_else(|| {
        AppError(
            ErrorKind::Unavailable,
            "Matching provider is not configured".into(),
        )
        .into()
    })
}

pub(crate) async fn persona_get(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    Ok(Json(
        persona::get(persona_service(&service)?, token(&headers)).await?,
    ))
}

pub(crate) async fn persona_extract(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ExtractRequest>,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "persona_extract",
        60,
        10,
    )
    .await?;
    Ok(Json(
        persona::extract(persona_service(&service)?, token(&headers), input).await?,
    ))
}

pub(crate) async fn persona_confirm(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ConfirmRequest>,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "persona_confirm",
        60,
        10,
    )
    .await?;
    Ok(Json(
        persona::confirm(persona_service(&service)?, token(&headers), input).await?,
    ))
}

pub(crate) async fn persona_matches(
    State(service): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "persona_search",
        60,
        20,
    )
    .await?;
    Ok(Json(
        persona::search(
            persona_service(&service)?,
            token(&headers),
            if body.is_empty() {
                persona::MatchRequest::default()
            } else {
                serde_json::from_slice(&body)
                    .map_err(|_| AppError(ErrorKind::Invalid, "Invalid match search JSON".into()))?
            },
        )
        .await?,
    ))
}

pub(crate) async fn persona_agent_chat(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<persona::AgentChatRequest>,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "persona_agent_chat",
        60,
        10,
    )
    .await?;
    // Shared daily LLM budget for agent turns; a preference-revising turn also re-extracts
    // and re-embeds, so this caps runaway model spend per user.
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "persona_llm_daily",
        86_400,
        300,
    )
    .await?;
    Ok(Json(
        persona::agent_chat(persona_service(&service)?, token(&headers), input).await?,
    ))
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct BatchPublishItem {
    pub user_id: String,
    pub self_prompt: String,
    pub partner_prompt: String,
    pub persona: serde_json::Value,
    #[serde(default)]
    pub self_embedding: Vec<f32>,
    #[serde(default)]
    pub preference_embedding: Vec<f32>,
}

pub(crate) async fn persona_batch_publish(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(items): Json<Vec<BatchPublishItem>>,
) -> ApiResult {
    if !super::auth::is_admin_authorized(&headers) {
        return Err(HttpError::App(AppError(
            ErrorKind::Forbidden,
            "Admin authorization required to batch publish personas".into(),
        )));
    }
    let p_svc = persona_service(&service)?;
    let total = items.len();
    for item in items {
        let (self_emb, pref_emb) = if p_svc.ai.mode() != "local"
            && item.self_embedding.len() == 1536
            && item.preference_embedding.len() == 1536
        {
            (item.self_embedding, item.preference_embedding)
        } else {
            let mut vecs = p_svc
                .ai
                .embeddings(&[item.self_prompt.clone(), item.partner_prompt.clone()])
                .await?;
            if vecs.len() != 2 {
                return Err(HttpError::App(AppError(
                    ErrorKind::Internal,
                    "Expected 2 embeddings".into(),
                )));
            }
            let pref = vecs.pop().unwrap();
            let s = vecs.pop().unwrap();
            (s, pref)
        };

        let record = serde_json::json!({
            "id": item.user_id,
            "draft_id": uuid::Uuid::new_v4().to_string(),
            "self_prompt": item.self_prompt,
            "partner_prompt": item.partner_prompt,
            "persona": item.persona,
            "adult_confirmed": true,
            "schema_version": 1,
            "mode": p_svc.ai.mode(),
            "embedding_model": p_svc.ai.embedding_model(),
            "confirmed_at": chrono::Utc::now().to_rfc3339()
        });
        p_svc
            .index
            .publish(&item.user_id, &record, &self_emb, &pref_emb)
            .await?;
    }
    Ok(Json(serde_json::json!({ "published": total })))
}

pub(crate) async fn save_facts(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<crate::domain::match_spec::MatchFacts>,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "match_facts",
        60,
        10,
    )
    .await?;
    Ok(Json(
        persona::save_facts(persona_service(&service)?, &uid, input).await?,
    ))
}

pub(crate) async fn suggest_look(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    enforce_user_rate_limit(
        service.repository.as_ref(),
        service.rate_limiter.as_ref(),
        &uid,
        "suggest_look",
        60,
        3,
    )
    .await?;
    Ok(Json(
        crate::application::usecases::media::suggest_look(&service, &uid).await?,
    ))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChartInput {
    signs: [String; 5],
}

pub(crate) async fn save_chart(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ChartInput>,
) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    let reading = crate::domain::birth_chart::NatalChartInterpretation::from_signs(input.signs)
        .map_err(|e| AppError(ErrorKind::Invalid, e))?;
    crate::application::services::support::mark_matching_invalidation(
        service.repository.as_ref(),
        &uid,
    )
    .await?;
    service
        .repository
        .put("natal_chart", &uid, &uid, "", serde_json::json!(reading))
        .await?;
    sync_profile_birth_chart(
        service.repository.as_ref(),
        &uid,
        Some(reading.summary_text.as_str()),
    )
    .await?;
    crate::application::services::support::mark_matching_invalidation(
        service.repository.as_ref(),
        &uid,
    )
    .await?;
    retry_chart_invalidation(&service, &uid).await?;
    Ok(Json(
        serde_json::json!({"birth_chart":reading.summary_text}),
    ))
}
pub(crate) async fn clear_chart(State(service): State<AppState>, headers: HeaderMap) -> ApiResult {
    let uid = user(service.repository.as_ref(), token(&headers)).await?;
    crate::application::services::support::mark_matching_invalidation(
        service.repository.as_ref(),
        &uid,
    )
    .await?;
    // Revoke profile consent first so partial failures fail closed for V1 and V2.
    sync_profile_birth_chart(service.repository.as_ref(), &uid, None).await?;
    service
        .repository
        .put("natal_chart", &uid, &uid, "", serde_json::Value::Null)
        .await?;
    crate::application::services::support::mark_matching_invalidation(
        service.repository.as_ref(),
        &uid,
    )
    .await?;
    retry_chart_invalidation(&service, &uid).await?;
    Ok(Json(serde_json::json!({"cleared":true})))
}

async fn retry_chart_invalidation(
    service: &crate::application::services::Services,
    uid: &str,
) -> Result<(), crate::domain::error::AppError> {
    crate::application::services::support::retry_matching_invalidation(
        service.repository.as_ref(),
        service.query_cache.as_deref(),
        service
            .persona
            .as_ref()
            .map(|persona| persona.history.as_ref()),
        uid,
    )
    .await
}

async fn sync_profile_birth_chart(
    store: &dyn crate::application::ports::Repository,
    uid: &str,
    birth_chart: Option<&str>,
) -> Result<(), crate::domain::error::AppError> {
    if let Some(mut profile) = store.get("profile", uid).await? {
        if let Some(map) = profile.as_object_mut() {
            map.insert(
                "birth_chart".into(),
                birth_chart
                    .map(|value| serde_json::Value::String(value.to_string()))
                    .unwrap_or(serde_json::Value::Null),
            );
            map.insert(
                "astrology_consent".into(),
                serde_json::json!(birth_chart.is_some()),
            );
        }
        store.put("profile", uid, uid, "", profile).await?;
    }
    Ok(())
}
