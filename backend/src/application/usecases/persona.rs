//! Two-prompt onboarding and reciprocal matching, depending only on domain and ports.
use crate::{
    application::{ports::Repository, services::persona::PersonaServices, services::support::user},
    domain::{
        error::{AppError, ErrorKind},
        match_history::MatchImpression,
        persona::{score_pair, validate_persona, Persona, SelfProfile},
    },
};
use chrono::Utc;
use serde::Deserialize;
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
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfirmRequest {
    pub draft_id: String,
}
fn invalid(message: &str) -> AppError {
    AppError(ErrorKind::Invalid, message.into())
}
fn internal(message: &str) -> AppError {
    AppError(ErrorKind::Internal, message.into())
}

pub async fn extract(
    service: &PersonaServices,
    token: Option<&str>,
    input: ExtractRequest,
) -> Result<Value, AppError> {
    let uid = user(service.repository.as_ref(), token).await?;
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
    validate_persona(&mut persona, &input.self_prompt, &input.partner_prompt)
        .map_err(|e| invalid(&e))?;
    if persona.self_profile.age.is_some_and(|age| age < 18) {
        return Err(invalid("Members must be at least 18 years old"));
    }
    let draft_id = Uuid::new_v4().to_string();
    let draft = json!({"id":draft_id,"owner":uid,"self_prompt":input.self_prompt.trim(),"partner_prompt":input.partner_prompt.trim(),"persona":persona,"adult_confirmed":true,"expires_at":Utc::now().timestamp()+900,"mode":service.ai.mode()});
    service
        .repository
        .put("persona_draft", &draft_id, &uid, "", draft.clone())
        .await?;
    Ok(
        json!({"draft_id":draft_id,"persona":draft["persona"],"mode":service.ai.mode(),"expires_in":900}),
    )
}
pub async fn confirm(
    service: &PersonaServices,
    token: Option<&str>,
    input: ConfirmRequest,
) -> Result<Value, AppError> {
    let uid = user(service.repository.as_ref(), token).await?;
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
    let persona: Persona =
        serde_json::from_value(draft["persona"].clone()).map_err(|_| internal("Invalid draft"))?;
    let texts = embedding_texts(&persona)?;
    let vectors = service.ai.embeddings(&texts).await?;
    if vectors.len() != 2 {
        return Err(internal("Expected separate self and preference embeddings"));
    }
    let record = json!({"id":uid,"draft_id":input.draft_id,"self_prompt":draft["self_prompt"],"partner_prompt":draft["partner_prompt"],"persona":persona,"adult_confirmed":true,"schema_version":1,"mode":service.ai.mode(),"embedding_model":service.ai.embedding_model(),"confirmed_at":Utc::now().to_rfc3339()});
    service
        .index
        .publish(&uid, &record, &vectors[0], &vectors[1])
        .await?;
    Ok(json!({"saved":true,"persona":record["persona"],"mode":service.ai.mode()}))
}
pub async fn get(service: &PersonaServices, token: Option<&str>) -> Result<Value, AppError> {
    let uid = user(service.repository.as_ref(), token).await?;
    service
        .index
        .get(&uid)
        .await?
        .ok_or_else(|| AppError(ErrorKind::NotFound, "Tell us about yourself first".into()))
}
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchRequest {
    pub prompt: Option<String>,
}

pub async fn matches(service: &PersonaServices, token: Option<&str>) -> Result<Value, AppError> {
    search(service, token, MatchRequest::default()).await
}

pub async fn search(
    service: &PersonaServices,
    token: Option<&str>,
    input: MatchRequest,
) -> Result<Value, AppError> {
    let uid = user(service.repository.as_ref(), token).await?;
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
        validate_persona(&mut viewer, self_prompt, prompt).map_err(|e| invalid(&e))?;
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
            let Ok(candidate) = serde_json::from_value::<Persona>(record["persona"].clone()) else {
                continue;
            };
            let Some(mut score) = score_pair(&viewer, &candidate) else {
                continue;
            };
            // Identity-only users remain searchable. Their missing desires are
            // explicitly unknown; do not call a one-way fit reciprocal compatibility.
            let has_reverse = score.components.iter().any(|c| c.direction=="them_to_you" && c.weight>0.0);
            if !has_reverse {
                score.match_percent=score.forward_percent;
                score.tier=if score.match_percent>=score.thresholds.primary {"primary"} else if score.match_percent>=score.thresholds.also_like {"also_like"} else {"below_threshold"}.into();
                score.reason="Alignment with your stated criteria only. This person has not provided preference evidence, so reciprocal alignment is unknown.".into();
            }
            let tier = score.tier.clone();
            let Ok(mut value) = serde_json::to_value(score) else {
                continue;
            };
            value["assessment_mode"]=json!(if has_reverse {"reciprocal"} else {"one_sided"});
            if !has_reverse { value["reverse_percent"]=Value::Null; }
            value["shared_attributes"] = shared_attributes(&viewer.self_profile, &candidate.self_profile);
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
    let scored_candidates = primary.len() + also.len();
    primary.truncate(20);
    also.truncate(12);

    let search_id = Uuid::new_v4();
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
    service.history.record(&impressions).await?;

    Ok(
        json!({"search_id":search_id,"match_history_saved":true,"matches":primary,"also_like":also,"thresholds":{"primary":70,"also_like":40},"score_label":"Criteria alignment from stated evidence, not a probability of relationship success","pool_size":pool_size,"scored_candidates":scored_candidates,"interpreted_preferences":interpreted_preferences,"search_persisted":false,"mode":service.ai.mode(),"warnings":["Unknown hard requirements exclude a candidate; also-like never relaxes hard requirements.","Scores are a transparent ranking heuristic, not validated psychological compatibility."]}),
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
fn embedding_texts(persona: &Persona) -> Result<Vec<String>, AppError> {
    // Serialize extracted, reviewed facts rather than raw prose: ownership cannot bleed across vectors.
    let profile = &persona.self_profile;
    let self_facts = json!({"age":profile.age,"gender":profile.gender,"country":profile.country,"education":profile.education,"occupation":profile.occupation,"mbti":profile.mbti,"traits":profile.traits.iter().map(|t|json!({"attribute":t.attribute,"value":t.value})).collect::<Vec<_>>(),"nodes":profile.discovered_attributes.iter().map(|n|json!({"dimension":n.dimension,"label":n.label,"value":n.value,"ontology_path":n.ontology_path})).collect::<Vec<_>>()});
    let wanted=persona.partner_preferences.criteria.iter().map(|c|json!({"attribute":c.attribute,"value":c.value,"min":c.min,"max":c.max,"kind":c.kind})).collect::<Vec<_>>();
    let wanted_nodes = persona.partner_preferences.discovered_attributes.iter().map(|n|json!({"dimension":n.dimension,"label":n.label,"value":n.value,"filter_type":n.filter_type,"ontology_path":n.ontology_path})).collect::<Vec<_>>();
    Ok(vec![
        format!("Person's stated attributes: {self_facts}"),
        format!(
            "Desired partner criteria: {}",
            json!({"criteria":wanted,"nodes":wanted_nodes})
        ),
    ])
}
fn public_profile(id: &str, persona: &Persona) -> Value {
    let profile = &persona.self_profile;
    json!({"id":id,"display_name":profile.display_name.clone().unwrap_or_else(||format!("Member {}",id.chars().take(6).collect::<String>())),"education":profile.education,"occupation":profile.occupation,"country":profile.country,"traits":profile.traits.iter().map(|t|format!("{}: {}",t.attribute,t.value)).collect::<Vec<_>>()})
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
        assert_eq!(shared.as_array().unwrap().len(), 2);
        assert!(shared.as_array().unwrap().iter().any(
            |item| item["kind"] == "education" && item["value"] == "Chulalongkorn   University"
        ));
    }
}
