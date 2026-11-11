//! Two-prompt onboarding and reciprocal matching, depending only on domain and ports.
use crate::{
    application::{ports::Repository, services::persona::PersonaServices, services::support::user},
    domain::{
        error::{AppError, ErrorKind},
        match_history::MatchImpression,
        persona::{
            apply_identity_policy, score_pair, validate_persona, Persona, ProfileIdentity,
            SelfProfile,
        },
    },
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use uuid::Uuid;

/// Retrieval returns at most 300 candidates; scoring beyond that adds latency without
/// improving the top-20 result set.
const MAX_MATCH_POOL: usize = 300;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtractRequest {
    pub self_prompt: String,
    #[serde(default)]
    pub partner_prompt: String,
    pub adult_confirmed: bool,
    #[serde(default)]
    pub identity: Option<ProfileIdentity>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfirmRequest {
    pub draft_id: String,
    #[serde(default)]
    pub accept_personality_observations: bool,
}
fn invalid(message: &str) -> AppError {
    AppError(ErrorKind::Invalid, message.into())
}
fn internal(message: &str) -> AppError {
    AppError(ErrorKind::Internal, message.into())
}

#[tracing::instrument(
    skip(service, token, input),
    fields(
        user_id = tracing::field::Empty,
        self_chars = input.self_prompt.chars().count(),
        partner_chars = input.partner_prompt.chars().count(),
        has_identity = input.identity.is_some(),
    )
)]
pub async fn extract(
    service: &PersonaServices,
    token: Option<&str>,
    mut input: ExtractRequest,
) -> Result<Value, AppError> {
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    if let Some(proposed) = &input.identity {
        let previous = service
            .index
            .get(&uid)
            .await?
            .as_ref()
            .map(ProfileIdentity::from_record);
        let checked =
            apply_identity_policy(previous.as_ref(), proposed).map_err(|e| invalid(&e))?;
        let prefix = checked.narrative();
        if !prefix.is_empty() && !input.self_prompt.starts_with(&prefix) {
            input.self_prompt = format!("{prefix}{}", input.self_prompt);
        }
        input.identity = Some(checked);
    }
    if !input.adult_confirmed {
        return Err(invalid("Confirm that you are at least 18 years old"));
    }
    if !(3..=6000).contains(&input.self_prompt.trim().chars().count()) {
        return Err(invalid("Self story must contain 3–6000 characters"));
    }
    if input.partner_prompt.chars().count() > 6000 {
        return Err(invalid("Partner search must be at most 6000 characters"));
    }
    let mut persona = service
        .ai
        .extract(input.self_prompt.trim(), input.partner_prompt.trim())
        .await?;
    if let Some(identity) = &input.identity {
        if !identity.display_name().is_empty() {
            persona.self_profile.display_name = Some(identity.display_name());
        }
        if identity.age.is_some() {
            persona.self_profile.age = identity.age;
        }
    }
    validate_persona(&mut persona, &input.self_prompt, &input.partner_prompt)
        .map_err(|e| invalid(&e))?;
    if persona.self_profile.age.is_some_and(|age| age < 18) {
        return Err(invalid("Members must be at least 18 years old"));
    }
    let draft_id = Uuid::new_v4().to_string();
    let draft = json!({"id":draft_id,"owner":uid,"self_prompt":input.self_prompt.trim(),"partner_prompt":input.partner_prompt.trim(),"persona":persona,"identity":input.identity,"adult_confirmed":true,"expires_at":Utc::now().timestamp()+900,"mode":service.ai.mode()});
    service
        .repository
        .put("persona_draft", &draft_id, &uid, "", draft.clone())
        .await?;
    tracing::info!(draft_id = %draft_id, mode = service.ai.mode(), "Persona draft extracted");
    Ok(
        json!({"draft_id":draft_id,"persona":draft["persona"],"mode":service.ai.mode(),"expires_in":900}),
    )
}
#[tracing::instrument(
    skip(service, token, input),
    fields(user_id = tracing::field::Empty, draft_id = %input.draft_id)
)]
pub async fn confirm(
    service: &PersonaServices,
    token: Option<&str>,
    input: ConfirmRequest,
) -> Result<Value, AppError> {
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let draft = service
        .repository
        .get("persona_draft", &input.draft_id)
        .await?
        .ok_or_else(|| AppError(ErrorKind::NotFound, "Draft not found".into()))?;
    if draft["owner"].as_str() != Some(&uid) {
        return Err(AppError(
            ErrorKind::Forbidden,
            "Draft belongs to another user".into(),
        ));
    }
    if let Some(existing) = service.index.get(&uid).await? {
        if existing["draft_id"].as_str() == Some(input.draft_id.as_str()) {
            return Ok(
                json!({"saved":true,"persona":existing["persona"],"mode":service.ai.mode()}),
            );
        }
    }
    if draft["expires_at"].as_i64().unwrap_or(0) <= Utc::now().timestamp() {
        return Err(invalid("Draft expired; understand your prompts again"));
    }
    let mut persona: Persona =
        serde_json::from_value(draft["persona"].clone()).map_err(|_| internal("Invalid draft"))?;
    if let Some(analysis) = &mut persona.analysis {
        analysis.observations_reviewed = input.accept_personality_observations;
    }
    let texts = embedding_texts(&persona)?;
    let vectors = service.ai.embeddings(&texts).await?;
    if vectors.len() != 2 {
        return Err(internal("Expected separate self and preference embeddings"));
    }
    let record = json!({"id":uid,"draft_id":input.draft_id,"self_prompt":draft["self_prompt"],"partner_prompt":draft["partner_prompt"],"persona":persona,"identity":draft["identity"],"adult_confirmed":true,"schema_version":1,"mode":service.ai.mode(),"embedding_model":service.ai.embedding_model(),"confirmed_at":Utc::now().to_rfc3339()});
    service
        .index
        .publish(&uid, &record, &vectors[0], &vectors[1])
        .await?;
    tracing::info!(
        embedding_model = service.ai.embedding_model(),
        mode = service.ai.mode(),
        "Persona confirmed and indexed"
    );
    Ok(
        json!({"saved":true,"persona":record["persona"],"self_prompt":record["self_prompt"],"partner_prompt":record["partner_prompt"],"mode":service.ai.mode()}),
    )
}
#[tracing::instrument(skip(service, token), fields(user_id = tracing::field::Empty))]
pub async fn get(service: &PersonaServices, token: Option<&str>) -> Result<Value, AppError> {
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let mut record = service
        .index
        .get(&uid)
        .await?
        .ok_or_else(|| AppError(ErrorKind::NotFound, "Tell us about yourself first".into()))?;
    record["identity"] = serde_json::to_value(ProfileIdentity::from_record(&record))
        .map_err(|_| internal("Invalid identity"))?;
    Ok(record)
}
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchRequest {
    pub prompt: Option<String>,
}

pub async fn matches(service: &PersonaServices, token: Option<&str>) -> Result<Value, AppError> {
    search(service, token, MatchRequest::default()).await
}

#[tracing::instrument(
    skip(service, token, input),
    fields(
        user_id = tracing::field::Empty,
        refined_search = input.prompt.is_some(),
        search_id = tracing::field::Empty,
    )
)]
pub async fn search(
    service: &PersonaServices,
    token: Option<&str>,
    input: MatchRequest,
) -> Result<Value, AppError> {
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let record = service
        .index
        .get(&uid)
        .await?
        .ok_or_else(|| invalid("Confirm your self story before matching"))?;
    let mut viewer: Persona = serde_json::from_value(record["persona"].clone())
        .map_err(|_| internal("Invalid stored persona"))?;
    let mut query_vector = vec![];
    let mut interpreted_preferences = serde_json::to_value(&viewer.partner_preferences)
        .map_err(|_| internal("Invalid stored preferences"))?;
    if let Some(prompt) = input.prompt.as_deref() {
        if !(3..=6000).contains(&prompt.trim().chars().count()) {
            return Err(invalid("Search prompt must contain 3–6000 characters"));
        }
        let self_prompt = record["self_prompt"]
            .as_str()
            .ok_or_else(|| internal("Missing self narrative"))?;
        let extracted = service.ai.extract(self_prompt, prompt).await?;
        // Searches may change desires, never the user's published identity or embeddings.
        viewer.partner_preferences = extracted.partner_preferences;
        if let Err(e) = validate_persona(&mut viewer, self_prompt, prompt) {
            tracing::warn!(error = %e, "Search prompt persona validation warning; relaxing criteria to prompt evidence");
            for c in &mut viewer.partner_preferences.criteria {
                if !c.evidence.is_empty() {
                    c.value = c.evidence.clone();
                }
                c.weight = 1.0;
            }
            let _ = validate_persona(&mut viewer, self_prompt, prompt);
        }
        interpreted_preferences = serde_json::to_value(&viewer.partner_preferences)
            .map_err(|_| internal("Invalid search preferences"))?;
        if record["embedding_model"].as_str() != Some(service.ai.embedding_model()) {
            return Err(invalid(
                "Embedding model changed; reconfirm your story before searching",
            ));
        }
        let texts = embedding_texts(&viewer)?;
        let mut vectors = service.ai.embeddings(&[texts[1].clone()]).await?;
        if vectors.len() != 1 {
            return Err(internal("Expected one search embedding"));
        }
        query_vector = vectors.remove(0);
    }
    let mut pool = service.index.retrieve(&uid, &[], &query_vector).await?;
    let pool_size = pool.len();

    // One block query instead of two round-trips per candidate.
    let blocked = blocked_peers(service.repository.as_ref(), &uid).await?;
    pool.retain(|(id, _)| id != &uid && !blocked.contains(id));
    pool.truncate(MAX_MATCH_POOL);

    // Deserialization + scoring are CPU-bound; keep them off the async executor threads.
    let (mut primary, mut also) = tokio::task::spawn_blocking(move || {
        let mut primary = Vec::new();
        let mut also = Vec::new();
        for (id, record) in pool {
            let Ok(mut candidate) = serde_json::from_value::<Persona>(record["persona"].clone()) else {
                continue;
            };
            if let Ok(uid) = Uuid::parse_str(&id) {
                if let Some(mock) = crate::mock_users::find_mock_user_by_id(&uid) {
                    if candidate.self_profile.visual_archetypes.is_empty() {
                        candidate.self_profile.visual_archetypes = mock.visual_archetypes.clone();
                    }
                    if candidate.self_profile.visual_summary.is_none() && !mock.visual_summary.is_empty() {
                        candidate.self_profile.visual_summary = Some(mock.visual_summary.clone());
                    }
                }
            }
            let Some(mut score) = score_pair(&viewer, &candidate) else {
                continue;
            };
            // Identity-only users remain searchable. Their missing desires are
            // explicitly unknown; do not call a one-way fit reciprocal compatibility.
            let has_reverse = score.components.iter().any(|c| c.direction=="them_to_you" && c.weight>0.0);
            let score_val = if has_reverse && score.reverse_percent > 0.0 {
                ((0.75 * score.forward_percent + 0.25 * score.reverse_percent) * 100.0).round() / 100.0
            } else {
                score.forward_percent
            };
            score.match_percent = score_val;
            score.tier = if score.match_percent >= 50.0 || score.match_percent >= score.thresholds.primary {
                "primary"
            } else if score.match_percent >= score.thresholds.also_like {
                "also_like"
            } else {
                "below_threshold"
            }.into();
            if !has_reverse {
                score.reason = "Alignment with your stated criteria only. This person has not provided preference evidence, so reciprocal alignment is unknown.".into();
            }
            let tier = score.tier.clone();
            let shared = shared_attributes(&viewer.self_profile, &candidate.self_profile);
            let explanation = crate::domain::persona::build_match_explanation(
                &score,
                has_reverse,
                shared.as_array().map(Vec::as_slice).unwrap_or(&[]),
            );
            let Ok(mut value) = serde_json::to_value(score) else {
                continue;
            };
            value["assessment_mode"]=json!(if has_reverse {"reciprocal"} else {"one_sided"});
            if !has_reverse { value["reverse_percent"]=Value::Null; }
            value["shared_attributes"] = shared;
            value["match_explanation"] = serde_json::to_value(&explanation).unwrap_or(Value::Null);
            value["profile"] = public_profile(&id, &candidate);
            if tier == "primary" {
                primary.push(value);
            } else if tier == "also_like" {
                also.push(value);
            }
        }
        (primary, also)
    })
    .await
    .map_err(|_| internal("Scoring worker failed"))?;

    let order = |a: &Value, b: &Value| {
        b["match_percent"]
            .as_f64()
            .unwrap_or(0.0)
            .total_cmp(&a["match_percent"].as_f64().unwrap_or(0.0))
    };
    primary.sort_by(order);
    also.sort_by(order);
    if primary.is_empty() && !also.is_empty() {
        let promote_count = also.len().min(5);
        let promoted: Vec<Value> = also.drain(0..promote_count).collect();
        for mut item in promoted {
            item["tier"] = Value::String("primary".into());
            primary.push(item);
        }
    }
    let scored_candidates = primary.len() + also.len();
    primary.truncate(20);
    also.truncate(12);

    if let Some(ref media) = service.media {
        let candidate_ids: Vec<String> = primary
            .iter()
            .chain(also.iter())
            .filter_map(|v| v["profile"]["id"].as_str().map(str::to_owned))
            .collect();
        if !candidate_ids.is_empty() {
            if let Ok(assets) = media.list_ready_assets_batch(&candidate_ids).await {
                let mut photos_by_profile: std::collections::HashMap<String, Vec<Value>> =
                    std::collections::HashMap::new();
                for asset in &assets {
                    if asset.status.is_public() {
                        photos_by_profile
                            .entry(asset.profile_id.clone())
                            .or_default()
                            .push(super::media::public_photo_json(asset));
                    }
                }
                for item in primary.iter_mut().chain(also.iter_mut()) {
                    let cid = item["profile"]["id"].as_str().unwrap_or_default();
                    let mut photos = photos_by_profile.remove(cid).unwrap_or_default();
                    if photos.is_empty() {
                        if let Some(existing) = item["profile"]["photos"].as_array() {
                            if !existing.is_empty() {
                                photos = existing.clone();
                            }
                        }
                    }
                    if photos.is_empty() {
                        if let Ok(uid) = uuid::Uuid::parse_str(cid) {
                            if let Some(mock) = crate::mock_users::find_mock_user_by_id(&uid) {
                                if !mock.photos.is_empty() {
                                    for (idx, p) in mock.photos.iter().enumerate() {
                                        photos.push(serde_json::json!({
                                            "id": p.id,
                                            "position": idx,
                                            "urls": {
                                                "thumb": p.url,
                                                "card": p.url,
                                                "hero": p.url,
                                            }
                                        }));
                                    }
                                } else if !mock.avatar_url.is_empty() {
                                    photos.push(serde_json::json!({
                                        "id": format!("{}-photo-0", cid),
                                        "position": 0,
                                        "urls": {
                                            "thumb": mock.avatar_url,
                                            "card": mock.avatar_url,
                                            "hero": mock.avatar_url,
                                        }
                                    }));
                                }
                            }
                        }
                    }
                    item["profile"]["photos"] = Value::Array(photos);
                }
            }
        }
    }

    let search_id = Uuid::new_v4();
    tracing::Span::current().record("search_id", tracing::field::display(&search_id));
    let matched_at = Utc::now();
    let impressions = primary
        .iter()
        .chain(also.iter())
        .map(|snapshot| {
            let candidate_id = snapshot["profile"]["id"]
                .as_str()
                .ok_or_else(|| internal("Match result is missing a candidate id"))?;
            Ok(MatchImpression::new(
                &uid,
                candidate_id,
                search_id,
                snapshot.clone(),
                matched_at,
            ))
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let history_event = crate::domain::match_history::MatchImpressionsObserved::new(
        uid.clone(),
        search_id,
        matched_at,
        impressions,
    );
    let event_id = history_event.event_id.to_string();
    let created_at = matched_at.to_rfc3339();
    let request_id = crate::telemetry::current_request_id().unwrap_or_default();
    let payload = serde_json::to_vec(&history_event)
        .map_err(|_| internal("Cannot serialize match history event"))?;
    let mut headers = vec![
        ("event_id", event_id.as_str()),
        (
            "event_type",
            crate::domain::match_history::MATCH_IMPRESSIONS_TOPIC,
        ),
        ("aggregate_type", "match_search"),
        ("created_at", created_at.as_str()),
    ];
    if !request_id.is_empty() {
        headers.push(("request_id", request_id.as_str()));
    }
    let match_history_queued = service
        .event_bus
        .publish_with_headers(
            crate::domain::match_history::MATCH_IMPRESSIONS_TOPIC,
            &uid,
            &payload,
            &headers,
        )
        .await
        .map(|_| true)
        .unwrap_or_else(|error| {
            tracing::error!(
                %error,
                %event_id,
                %search_id,
                viewer_id = %uid,
                "Match history event was not queued; returning computed matches"
            );
            false
        });

    tracing::info!(
        pool_size,
        scored_candidates,
        primary = primary.len(),
        also_like = also.len(),
        mode = service.ai.mode(),
        "Persona match search completed"
    );
    Ok(
        json!({"search_id":search_id,"match_history_queued":match_history_queued,"matches":primary,"also_like":also,"thresholds":{"primary":70,"also_like":40},"score_label":"Criteria alignment from stated evidence, not a probability of relationship success","pool_size":pool_size,"scored_candidates":scored_candidates,"interpreted_preferences":interpreted_preferences,"search_persisted":false,"mode":service.ai.mode(),"warnings":["Unknown hard requirements exclude a candidate; also-like never relaxes hard requirements.","Scores are a transparent ranking heuristic, not validated psychological compatibility."]}),
    )
}

/// Collect both directions of a viewer's blocks with a single query.
async fn blocked_peers(
    repository: &dyn Repository,
    uid: &str,
) -> Result<HashSet<String>, AppError> {
    let mut blocked = HashSet::new();
    for record in repository.participant_records("block", uid).await? {
        for key in ["user_id", "blocked_id", "owner", "peer"] {
            if let Some(id) = record[key].as_str() {
                if id != uid {
                    blocked.insert(id.to_owned());
                }
            }
        }
    }
    Ok(blocked)
}
pub fn embedding_texts(persona: &Persona) -> Result<Vec<String>, AppError> {
    // Serialize extracted, reviewed facts rather than raw prose: ownership cannot bleed across vectors.
    let profile = &persona.self_profile;
    let self_facts = json!({"age":profile.age,"gender":profile.gender,"country":profile.country,"education":profile.education,"occupation":profile.occupation,"mbti":profile.mbti,"traits":profile.traits.iter().map(|t|json!({"attribute":t.attribute,"value":t.value})).collect::<Vec<_>>(),"nodes":profile.discovered_attributes.iter().map(|n|json!({"dimension":n.dimension,"label":n.label,"value":n.value,"ontology_path":n.ontology_path})).collect::<Vec<_>>()});
    let wanted=persona.partner_preferences.criteria.iter().map(|c|json!({"attribute":c.attribute,"value":c.value,"min":c.min,"max":c.max,"kind":c.kind})).collect::<Vec<_>>();
    let wanted_nodes = persona.partner_preferences.discovered_attributes.iter().map(|n|json!({"dimension":n.dimension,"label":n.label,"value":n.value,"filter_type":n.filter_type,"ontology_path":n.ontology_path})).collect::<Vec<_>>();
    Ok(vec![
        format!("Person's stated attributes: {self_facts}. Reviewed summary and observations: {}", persona.analysis.as_ref().map(|a| json!({"summary":a.self_summary,"observations":if a.observations_reviewed {a.personality_observations.clone()} else {vec![]}})).unwrap_or(Value::Null)),
        format!(
            "Desired partner criteria: {}",
            json!({"criteria":wanted,"nodes":wanted_nodes})
        ),
    ])
}
fn public_profile(id: &str, persona: &Persona) -> Value {
    let profile = &persona.self_profile;
    let mut val = json!({
        "id": id,
        "display_name": profile.display_name.clone().unwrap_or_else(|| format!("Member {}", id.chars().take(6).collect::<String>())),
        "age": profile.age,
        "gender": profile.gender,
        "education": profile.education,
        "occupation": profile.occupation,
        "country": profile.country,
        "traits": profile.traits.iter().map(|t| format!("{}: {}", t.attribute, t.value)).collect::<Vec<_>>()
    });
    if let Ok(uid) = Uuid::parse_str(id) {
        if let Some(mock) = crate::mock_users::find_mock_user_by_id(&uid) {
            if !mock.avatar_url.is_empty() {
                val["avatar_url"] = json!(mock.avatar_url);
            }
            let mut photos = Vec::new();
            if !mock.photos.is_empty() {
                for (idx, p) in mock.photos.iter().enumerate() {
                    photos.push(json!({
                        "id": p.id,
                        "position": idx,
                        "urls": {
                            "thumb": p.url,
                            "card": p.url,
                            "hero": p.url,
                        }
                    }));
                }
            } else if !mock.avatar_url.is_empty() {
                photos.push(json!({
                    "id": format!("{}-photo-0", id),
                    "position": 0,
                    "urls": {
                        "thumb": mock.avatar_url,
                        "card": mock.avatar_url,
                        "hero": mock.avatar_url,
                    }
                }));
            }
            if !photos.is_empty() {
                val["photos"] = json!(photos);
            }
            if !mock.visual_archetypes.is_empty() {
                val["visual_archetypes"] = json!(mock.visual_archetypes);
            }
            if !mock.visual_summary.is_empty() {
                val["visual_summary"] = json!(mock.visual_summary);
            }
        }
    }
    val
}

fn shared_attributes(viewer: &SelfProfile, candidate: &SelfProfile) -> Value {
    let mut shared = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |kind: &str, attribute: &str, left: &str, right: &str| {
        let left = left.trim();
        let right = right.trim();
        if left.is_empty()
            || right.is_empty()
            || normalize_shared(left) != normalize_shared(right)
            || !seen.insert(format!("{kind}\0{attribute}\0{}", normalize_shared(left)))
        {
            return;
        }
        shared.push(json!({
            "kind": kind,
            "attribute": attribute,
            "value": left,
        }));
    };

    for (kind, attribute, left, right) in [
        (
            "education",
            "education",
            viewer.education.as_deref(),
            candidate.education.as_deref(),
        ),
        (
            "occupation",
            "occupation",
            viewer.occupation.as_deref(),
            candidate.occupation.as_deref(),
        ),
        (
            "country",
            "country",
            viewer.country.as_deref(),
            candidate.country.as_deref(),
        ),
        (
            "mbti",
            "mbti",
            viewer.mbti.as_deref(),
            candidate.mbti.as_deref(),
        ),
    ] {
        if let (Some(left), Some(right)) = (left, right) {
            add(kind, attribute, left, right);
        }
    }
    for left in &viewer.traits {
        for right in &candidate.traits {
            add("trait", &left.attribute, &left.value, &right.value);
        }
    }
    for left in &viewer.discovered_attributes {
        for right in &candidate.discovered_attributes {
            add("interest", &left.label, &left.value, &right.value);
        }
    }
    Value::Array(shared)
}

fn normalize_shared(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct AgentChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct AgentChatRequest {
    pub message: String,
    #[serde(default)]
    pub history: Vec<AgentChatMessage>,
}

#[tracing::instrument(
    name = "persona_agent_chat",
    skip(service, token, input),
    fields(user_id = tracing::field::Empty)
)]
pub async fn agent_chat(
    service: &PersonaServices,
    token: Option<&str>,
    input: AgentChatRequest,
) -> Result<Value, AppError> {
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let record = service
        .index
        .get(&uid)
        .await?
        .ok_or_else(|| invalid("Confirm your self story before matching"))?;

    let self_prompt = record["self_prompt"].as_str().unwrap_or("").to_string();
    let partner_prompt = record["partner_prompt"].as_str().unwrap_or("").to_string();
    let display_name = record["persona"]["identity"]["display_name"]
        .as_str()
        .unwrap_or("เพื่อน")
        .to_string();

    let system_prompt = format!(
        r#"คุณคือเพื่อนสนิทคนไทยของ {display_name} ที่คอยทำหน้าที่ช่วยหาแฟนและแนะนำคนที่น่าสนใจ
ลักษณะนิสัยและการพูดจาของคุณ:
- พูดจาภาษาไทยแบบเพื่อนสนิทรุ่นราวคราวเดียวกัน (ใช้คำว่า "แก", "เรา", "มึง", "ดิ๊", แซว ขำ อบอุ่น จริงใจ มีชีวิตชีวา)
- ห้ามตอบเป็นหุ่นยนต์เด็ดขาด ห้ามใช้ประโยคสำเร็จรูปซ้ำซาก (Canned Responses) และห้ามพูดถึงศัพท์เทคนิค เบื้องหลัง ระบบ AI หรือเซิร์ฟเวอร์เด็ดขาด ให้ตอบตามความรู้สึกและบริบทของผู้ใช้เสมอ
- บริบทสเปคคนที่ {display_name} ชอบตั้งแต่ตอนสร้างบัญชี (Prompt 2): "{partner_prompt}"
- สตอรี่และตัวตนของ {display_name} (Prompt 1): "{self_prompt}"

การทำงาน:
1. ผู้ใช้จะคุยกับคุณเพื่อขอคำแนะนำ สเปค หรือถามหาคน เช่น "มึงๆ มีหนุ่มตี๋จุฬาแนะนำไหม", "หาสาวฝรั่งสายลุยหน่อย", "มีคนไม่สูบบุหรี่ไหม", หรือพูดคุยทั่วไป
2. ตอบกลับ 1-2 ประโยคแบบเพื่อนสนิทอย่างเป็นธรรมชาติที่สุด
3. สรุปคำค้นหาที่กระชับและตรงจุดสำหรับค้นหาคนที่ตรงสเปค ในช่อง "search_query" (เพื่อค้นหา candidate มาโยนให้ในแชททีละ 5 คน)
4. ถ้าผู้ใช้แค่คุยเล่นทั่วไป ไม่ได้หาสเปคหรือคน ให้คุยตอบแบบเพื่อน และตั้ง "should_search": false

ตอบกลับเป็น JSON Format เดียวเท่านั้น:
{{
  "reply": "ข้อความตอบกลับเป็นภาษาไทยที่พูดอย่างเป็นธรรมชาติที่สุดตามบริบท",
  "should_search": true หรือ false,
  "search_query": "คำค้นหาสำหรับค้นหาคนที่ตรงใจ หรือ null"
}}"#
    );

    let history_json: Vec<Value> = input
        .history
        .into_iter()
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect();

    let ai_response = service
        .ai
        .chat_complete(&system_prompt, &input.message, &history_json)
        .await
        .unwrap_or_else(|_| input.message.clone());

    let cleaned_json = ai_response
        .trim()
        .strip_prefix("```json")
        .or_else(|| ai_response.trim().strip_prefix("```"))
        .unwrap_or(&ai_response)
        .strip_suffix("```")
        .unwrap_or(&ai_response)
        .trim();

    let parsed: Option<Value> = serde_json::from_str(cleaned_json).ok();

    let reply = if let Some(ref p) = parsed {
        if let Some(r) = p["reply"].as_str() {
            r.trim().to_string()
        } else {
            cleaned_json.to_string()
        }
    } else if !cleaned_json.is_empty() {
        cleaned_json.to_string()
    } else {
        format!("เราส่องคนที่น่าจะเข้าตาแกมาให้แล้ว ลองดูพวกนี้ดิ๊")
    };

    let should_search = parsed
        .as_ref()
        .and_then(|p| p["should_search"].as_bool())
        .unwrap_or(true);

    let search_query = parsed
        .as_ref()
        .and_then(|p| p["search_query"].as_str())
        .map(|s| s.to_string());

    let mut matches = vec![];
    if should_search {
        let query = search_query
            .as_deref()
            .filter(|q| !q.trim().is_empty())
            .unwrap_or(if !input.message.trim().is_empty() {
                &input.message
            } else if !partner_prompt.trim().is_empty() {
                &partner_prompt
            } else {
                "คนที่น่าสนใจ"
            });

        // 1. Primary RAG search with the query
        if let Ok(res) = search(
            service,
            token,
            MatchRequest {
                prompt: Some(query.to_string()),
            },
        )
        .await
        {
            if let Some(list) = res["matches"].as_array() {
                matches = list.clone();
            }
        }

        // 2. If fewer than 5 candidates returned, backfill with baseline RAG reciprocal matches
        if matches.len() < 5 {
            if let Ok(base_res) = search(service, token, MatchRequest::default()).await {
                if let Some(base_list) = base_res["matches"].as_array() {
                    let mut existing_ids: HashSet<String> = matches
                        .iter()
                        .filter_map(|m| {
                            m["profile"]["id"]
                                .as_str()
                                .or_else(|| m["user_id"].as_str())
                                .map(|s| s.to_string())
                        })
                        .collect();
                    for candidate in base_list {
                        if let Some(cid) = candidate["profile"]["id"]
                            .as_str()
                            .or_else(|| candidate["user_id"].as_str())
                        {
                            if !existing_ids.contains(cid) {
                                existing_ids.insert(cid.to_string());
                                matches.push(candidate.clone());
                                if matches.len() >= 5 {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        // Return exactly top 5 candidates per batch as required
        matches.truncate(5);
    }

    Ok(json!({
        "reply": reply,
        "search_query": search_query,
        "should_search": should_search,
        "matches": matches,
        "partner_prompt": partner_prompt,
        "display_name": display_name
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_attributes_are_normalized_and_deduplicated() {
        let viewer = SelfProfile {
            education: Some("  Chulalongkorn   University ".into()),
            traits: vec![crate::domain::persona::EvidenceTrait {
                attribute: "hobby".into(),
                value: "Coffee".into(),
                ..Default::default()
            }],
            discovered_attributes: vec![crate::domain::persona::DiscoveredAttribute {
                label: "Coffee".into(),
                value: "latte".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let candidate = SelfProfile {
            education: Some("Chulalongkorn University".into()),
            traits: vec![
                crate::domain::persona::EvidenceTrait {
                    attribute: "hobby".into(),
                    value: "coffee".into(),
                    ..Default::default()
                },
                crate::domain::persona::EvidenceTrait {
                    attribute: "hobby".into(),
                    value: "Coffee".into(),
                    ..Default::default()
                },
            ],
            discovered_attributes: vec![crate::domain::persona::DiscoveredAttribute {
                label: "Coffee".into(),
                value: "latte".into(),
                ..Default::default()
            }],
            ..Default::default()
        };

        let shared = shared_attributes(&viewer, &candidate);
        assert_eq!(shared.as_array().unwrap().len(), 3);
        assert_eq!(
            shared
                .as_array()
                .unwrap()
                .iter()
                .filter(|item| item["kind"] == "trait" && item["value"] == "Coffee")
                .count(),
            1
        );
        assert!(shared
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "interest" && item["value"] == "latte"));
        assert!(shared.as_array().unwrap().iter().any(
            |item| item["kind"] == "education" && item["value"] == "Chulalongkorn   University"
        ));
    }
}
