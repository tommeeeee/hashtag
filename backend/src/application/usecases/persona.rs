//! Two-prompt onboarding and reciprocal matching, depending only on domain and ports.
use crate::domain::{
    birth_chart::NatalChartInterpretation,
    match_spec::{MatchFacts, MatchSpec},
};
use crate::{
    application::{
        ports::Repository,
        services::persona::{PersonaRetrieval, PersonaServices},
        services::support::{retry_matching_invalidation, user},
    },
    domain::{
        error::{AppError, ErrorKind},
        match_history::MatchImpression,
        persona::{
            apply_identity_policy, contains_age, scalar_supported, score_pair_with_matcher,
            source_has, text_key, validate_persona_with_matcher, Criterion, HybridMatcher,
            JudgedMatcher, PairExclusion, Persona, ProfileIdentity, SelfProfile,
            SemanticComparisons, SemanticMatcher, UnresolvedComparisons,
        },
    },
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Bounded adaptive retrieval: 150, 300, then 600 neighbours per direction.
const MAX_DIRECTION_POOL: usize = 600;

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
const FACTS: &str = "match_facts";
const CHART: &str = "natal_chart";

pub async fn save_facts(
    service: &PersonaServices,
    uid: &str,
    facts: MatchFacts,
) -> Result<Value, AppError> {
    if !facts.valid() {
        return Err(invalid("ตรวจสอบข้อมูลลุค มหาวิทยาลัย และเงินเดือนอีกครั้ง"));
    }
    if service.index.get(uid).await?.is_none() {
        return Err(invalid("Create a persona first"));
    }
    service
        .repository
        .put(FACTS, uid, uid, "", json!(facts))
        .await?;
    Ok(json!({"saved":true}))
}

fn source_owner_hash(self_prompt: &str, partner_prompt: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("{self_prompt}\0{partner_prompt}").as_bytes())
    )
}

fn retain_owned_evidence(value: &mut Value, owner_prompt: &str) {
    match value {
        Value::Object(object) => {
            if let Some(evidence) = object.get("evidence") {
                let owned = match evidence {
                    Value::String(quote) => {
                        !quote.trim().is_empty() && source_has(owner_prompt, quote)
                    }
                    Value::Array(quotes) => {
                        !quotes.is_empty()
                            && quotes.iter().all(|quote| {
                                quote.as_str().is_some_and(|quote| {
                                    !quote.trim().is_empty() && source_has(owner_prompt, quote)
                                })
                            })
                    }
                    _ => false,
                };
                if !owned {
                    *value = Value::Null;
                    return;
                }
            }
            for child in object.values_mut() {
                retain_owned_evidence(child, owner_prompt);
            }
            object.retain(|_, child| !child.is_null());
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                retain_owned_evidence(item, owner_prompt);
            }
            items.retain(|item| {
                !item.is_null() && item.as_object().is_none_or(|object| !object.is_empty())
            });
        }
        _ => {}
    }
}

fn retain_owned_persona(persona: &mut Persona, self_prompt: &str, partner_prompt: &str) {
    let profile = &mut persona.self_profile;
    for (attribute, value) in [
        ("display_name", &mut profile.display_name),
        ("gender", &mut profile.gender),
        ("country", &mut profile.country),
        ("education", &mut profile.education),
        ("occupation", &mut profile.occupation),
        ("mbti", &mut profile.mbti),
    ] {
        if value
            .as_deref()
            .is_some_and(|value| !scalar_supported(attribute, value, self_prompt))
        {
            *value = None;
        }
    }
    if profile
        .age
        .is_some_and(|age| !contains_age(self_prompt, age))
    {
        profile.age = None;
    }

    let mut self_profile =
        serde_json::to_value(&persona.self_profile).expect("persona profile serializes");
    retain_owned_evidence(&mut self_profile, self_prompt);
    persona.self_profile =
        serde_json::from_value(self_profile).expect("owned persona profile remains valid");
    let mut partner_preferences =
        serde_json::to_value(&persona.partner_preferences).expect("preferences serialize");
    retain_owned_evidence(&mut partner_preferences, partner_prompt);
    persona.partner_preferences =
        serde_json::from_value(partner_preferences).expect("owned preferences remain valid");

    if let Some(analysis) = &mut persona.analysis {
        if analysis.source_owner_hash.as_deref()
            != Some(source_owner_hash(self_prompt, partner_prompt).as_str())
        {
            analysis.self_summary.clear();
            analysis.partner_summary.clear();
            analysis.unknowns.clear();
        }
        let mut owned = serde_json::to_value(&analysis.personality_observations)
            .expect("observations serialize");
        retain_owned_evidence(&mut owned, self_prompt);
        analysis.personality_observations =
            serde_json::from_value(owned).expect("owned observations remain valid");
    }
}

fn simple_preferences(spec: &MatchSpec) -> Option<crate::domain::persona::PartnerPreferences> {
    if !spec.active() {
        return None;
    }
    let mut prefs = crate::domain::persona::PartnerPreferences::default();
    let gender = match spec.remaining.trim() {
        "" | "คน" => return Some(prefs),
        "หนุ่ม" | "ผู้ชาย" => "male",
        "สาว" | "ผู้หญิง" => "female",
        _ => return None,
    };
    prefs.criteria.push(Criterion {
        attribute: "gender".into(),
        value: gender.into(),
        kind: "hard".into(),
        weight: 1.,
        evidence: spec.remaining.clone(),
        ..Default::default()
    });
    Some(prefs)
}

fn invalid(message: &str) -> AppError {
    AppError(ErrorKind::Invalid, message.into())
}
fn internal(message: &str) -> AppError {
    AppError(ErrorKind::Internal, message.into())
}
fn unavailable(message: &str) -> AppError {
    AppError(ErrorKind::Unavailable, message.into())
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
    let spec = MatchSpec::parse(&input.partner_prompt).map_err(invalid)?;
    let direct = simple_preferences(&spec);
    let semantic = if direct.is_some() {
        ""
    } else {
        spec.remaining.as_str()
    };
    let mut persona = service
        .ai
        .extract(input.self_prompt.trim(), semantic)
        .await?;
    if let Some(identity) = &input.identity {
        if !identity.display_name().is_empty() {
            persona.self_profile.display_name = Some(identity.display_name());
        }
        if identity.age.is_some() {
            persona.self_profile.age = identity.age;
        }
    }
    let matcher = service.ai.grounding_matcher(&persona).await;
    validate_persona_with_matcher(&mut persona, &input.self_prompt, semantic, matcher.as_ref())
        .map_err(|e| invalid(&e))?;
    if let Some(prefs) = direct {
        persona.partner_preferences = prefs;
    }
    if persona.self_profile.age.is_some_and(|age| age < 18) {
        return Err(invalid("Members must be at least 18 years old"));
    }
    if let Some(analysis) = &mut persona.analysis {
        analysis.source_owner_hash = Some(source_owner_hash(
            input.self_prompt.trim(),
            input.partner_prompt.trim(),
        ));
    }
    retain_owned_persona(
        &mut persona,
        input.self_prompt.trim(),
        input.partner_prompt.trim(),
    );
    crate::domain::persona::promote_gender_requirement(&mut persona.partner_preferences);
    let draft_id = Uuid::new_v4().to_string();
    let draft = json!({"structured_matching":spec.active(),"id":draft_id,"owner":uid,"self_prompt":input.self_prompt.trim(),"partner_prompt":input.partner_prompt.trim(),"persona":persona,"identity":input.identity,"adult_confirmed":true,"expires_at":Utc::now().timestamp()+900,"mode":service.ai.mode()});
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
    let self_prompt = draft["self_prompt"].as_str().unwrap_or("");
    let partner_prompt = draft["partner_prompt"].as_str().unwrap_or("");
    retain_owned_persona(&mut persona, self_prompt, partner_prompt);
    if let Some(analysis) = &mut persona.analysis {
        analysis.observations_reviewed = input.accept_personality_observations;
    }
    let texts = embedding_texts(&persona)?;
    let vectors = service.ai.embeddings(&texts).await?;
    if vectors.len() != 2 {
        return Err(internal("Expected separate self and preference embeddings"));
    }
    let record = json!({"structured_matching":draft["structured_matching"],"id":uid,"draft_id":input.draft_id,"self_prompt":draft["self_prompt"],"partner_prompt":draft["partner_prompt"],"persona":persona,"identity":draft["identity"],"adult_confirmed":true,"schema_version":1,"mode":service.ai.mode(),"embedding_model":service.ai.embedding_model(),"confirmed_at":Utc::now().to_rfc3339()});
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
    record["mode"] = json!(service.ai.mode());
    record["match_facts"] = service
        .repository
        .get(FACTS, &uid)
        .await?
        .unwrap_or_default();
    if let Some(chart) = service.repository.get(CHART, &uid).await? {
        record["birth_chart_summary"] = chart["summary_text"].clone();
        record["birth_chart"] = chart;
    }
    Ok(record)
}
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchRequest {
    pub prompt: Option<String>,
    /// Candidates the viewer has already been shown; they must not come back.
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// Guards the ANN query against an unbounded exclusion list from a long conversation.
const MAX_EXCLUDED_CANDIDATES: usize = 200;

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
    retry_matching_invalidation(
        service.repository.as_ref(),
        service.query_cache.as_deref(),
        Some(service.history.as_ref()),
        &uid,
    )
    .await?;
    let record = service
        .index
        .get(&uid)
        .await?
        .ok_or_else(|| invalid("Confirm your self story before matching"))?;
    let mut viewer: Persona = serde_json::from_value(record["persona"].clone())
        .map_err(|_| internal("Invalid stored persona"))?;
    let owner_self_prompt = record["self_prompt"].as_str().unwrap_or("");
    let owner_partner_prompt = record["partner_prompt"].as_str().unwrap_or("");
    retain_owned_persona(&mut viewer, owner_self_prompt, owner_partner_prompt);
    let mut spec = MatchSpec::parse(
        input
            .prompt
            .as_deref()
            .or(record["partner_prompt"].as_str())
            .unwrap_or(""),
    )
    .map_err(invalid)?;
    // Provider-only appearance queries keep their multilingual evidence scorer.
    if service.ai.mode() == "provider"
        && spec.look.is_some()
        && !spec.chula
        && spec.monthly_thb.is_none()
        && !spec.compatibility
        && spec.sun.is_none()
        && spec.interests.is_empty()
    {
        spec = MatchSpec {
            remaining: input
                .prompt
                .clone()
                .unwrap_or_else(|| record["partner_prompt"].as_str().unwrap_or("").to_owned()),
            ..Default::default()
        };
    }
    let viewer_chart_record = service.repository.get(CHART, &uid).await?;
    let viewer_profile = service.repository.get("profile", &uid).await?;
    let viewer_consented = viewer_profile
        .as_ref()
        .map(|profile| profile["astrology_consent"] == true)
        .unwrap_or_else(|| {
            viewer_chart_record
                .as_ref()
                .is_some_and(|chart| !chart.is_null())
        });
    let viewer_chart = viewer_chart_record
        .filter(|_| viewer_consented)
        .filter(|raw| !raw.is_null())
        .and_then(|raw| serde_json::from_value::<NatalChartInterpretation>(raw).ok())
        .filter(|chart| chart.validate().is_ok());
    if (spec.compatibility || spec.sun.is_some()) && viewer_chart.is_none() {
        return Err(invalid("เพิ่มรูป Birth Chart ในหน้าโปรไฟล์ก่อนค้นหาคนดวงเข้ากัน"));
    }
    let viewer_facts = service
        .repository
        .get(FACTS, &uid)
        .await?
        .and_then(|v| serde_json::from_value::<MatchFacts>(v).ok())
        .unwrap_or_default();
    let mut query_vector = vec![];
    let mut llm_retrieval = false;
    let interpreted_preferences;
    if let Some(prompt) = input.prompt.as_deref() {
        if !(3..=6000).contains(&prompt.trim().chars().count()) {
            return Err(invalid("Search prompt must contain 3–6000 characters"));
        }
        let self_prompt = record["self_prompt"]
            .as_str()
            .ok_or_else(|| internal("Missing self narrative"))?;
        viewer.partner_preferences = partner_preferences(service, self_prompt, &spec).await?;
        let mut owned_preferences =
            serde_json::to_value(&viewer.partner_preferences).expect("preferences serialize");
        retain_owned_evidence(&mut owned_preferences, prompt);
        viewer.partner_preferences = serde_json::from_value(owned_preferences)
            .map_err(|_| internal("Invalid prompt-owned preferences"))?;
        if record["embedding_model"].as_str() != Some(service.ai.embedding_model()) {
            return Err(invalid(
                "Embedding model changed; reconfirm your story before searching",
            ));
        }
        let texts = embedding_texts(&viewer)?;
        // Missing vectors must not rank by the old stored preference. Use a fresh bounded
        // candidate scan and LLM semantic judgments for the new spec instead.
        match service.ai.embeddings(&[texts[1].clone()]).await {
            Ok(mut vectors) if vectors.len() == 1 => query_vector = vectors.remove(0),
            Ok(_) => return Err(internal("Expected one search embedding")),
            Err(e) => {
                tracing::warn!(error = %e, "Query embedding unavailable; using fresh candidates and LLM semantics");
                llm_retrieval = true;
            }
        }
    }
    if input.prompt.is_none() {
        if let Some(prefs) = simple_preferences(&spec) {
            viewer.partner_preferences = prefs;
        }
    }
    // A concrete gender requirement must gate eligibility exactly, even when the extractor
    // emitted it as a discovered dealbreaker rather than a hard criterion. Promote it before
    // deriving required_gender so both the scoring hard gate and the retrieval gender filter
    // engage; otherwise opposite-gender candidates leak through the fuzzy dealbreaker path.
    crate::domain::persona::promote_gender_requirement(&mut viewer.partner_preferences);
    // Gender interest stored on the user record gates candidates by gender.
    // Seeded users default to opposite-gender; an explicit gender spec wins.
    // Reuses the existing categorical gender scorer (no hardcoded synonymy).
    if let Ok(uid_uuid) = Uuid::parse_str(&uid) {
        let interest = service
            .repository
            .get_user_interest(uid_uuid)
            .await
            .unwrap_or(None);
        if let Some(interest) = interest {
            if matches!(interest.as_str(), "male" | "female")
                && !viewer
                    .partner_preferences
                    .criteria
                    .iter()
                    .any(|c| c.attribute.eq_ignore_ascii_case("gender"))
            {
                viewer.partner_preferences.criteria.push(Criterion {
                    attribute: "gender".into(),
                    value: interest.clone(),
                    kind: "hard".into(),
                    weight: 1.0,
                    evidence: format!("Interested in {} partners", interest),
                    ..Default::default()
                });
            }
        }
    }
    interpreted_preferences = serde_json::to_value(&viewer.partner_preferences)
        .map_err(|_| internal("Invalid search preferences"))?;
    let mut exclude: Vec<String> = input
        .exclude
        .into_iter()
        .filter(|id| !id.trim().is_empty())
        .collect();
    if exclude.len() > MAX_EXCLUDED_CANDIDATES {
        // Keep the most recently shown candidates excluded; the oldest ones may reappear.
        exclude.drain(0..exclude.len() - MAX_EXCLUDED_CANDIDATES);
    }
    exclude.sort();
    exclude.dedup();
    let excluded = exclude.len();
    // Push the viewer's hard gender requirement into retrieval so the fixed ANN LIMIT ranks
    // only gender-eligible candidates, instead of being spent on hard-ineligible neighbours
    // that scoring would later exclude (false-empty). Soft gender preferences never hard-filter.
    let required_gender = viewer
        .partner_preferences
        .criteria
        .iter()
        .find(|c| c.attribute.eq_ignore_ascii_case("gender") && c.kind.eq_ignore_ascii_case("hard"))
        .map(|c| crate::domain::persona::normalize_value("gender", &c.value));
    let ages: Vec<_> = viewer
        .partner_preferences
        .criteria
        .iter()
        .filter(|c| c.attribute == "age" && c.kind == "hard")
        .collect();
    let min_age = ages
        .iter()
        .filter_map(|c| c.min.or_else(|| c.value.parse().ok()))
        .map(|n| n as u32)
        .max();
    let max_age = ages
        .iter()
        .filter_map(|c| c.max.or_else(|| c.value.parse().ok()))
        .map(|n| n as u32)
        .min();
    let blocked = blocked_peers(service.repository.as_ref(), &uid).await?;
    let mut budget = if llm_retrieval {
        MAX_DIRECTION_POOL
    } else {
        150
    };
    let (mut primary, mut also, exclusions, pool_size, search_limited) = loop {
        let options = PersonaRetrieval {
            required_gender: required_gender.clone(),
            min_age,
            max_age,
            per_direction_limit: budget,
            look: spec.look,
            monthly_thb: spec.monthly_thb,
            needs_chart: spec.compatibility || spec.sun.is_some(),
        };
        let mut pool = if llm_retrieval {
            service
                .index
                .retrieve_for_llm(&uid, &exclude, &options)
                .await?
        } else {
            service
                .index
                .retrieve(&uid, &[], &query_vector, &exclude, &options)
                .await?
        };
        let pool_size = pool.len();
        pool.retain(|(id, _)| id != &uid && !blocked.contains(id) && !exclude.contains(id));
        let (primary, also, exclusions) = score_pool(
            service,
            viewer.clone(),
            pool,
            &spec,
            viewer_chart.as_ref(),
            &viewer_facts,
        )
        .await?;
        let enough = primary.len() + also.len() >= 5;
        if enough || pool_size < budget || budget == MAX_DIRECTION_POOL {
            break (
                primary,
                also,
                exclusions,
                pool_size,
                !enough && pool_size >= budget,
            );
        }
        budget = (budget * 2).min(MAX_DIRECTION_POOL);
    };

    let order = |a: &Value, b: &Value| {
        b["match_percent"]
            .as_f64()
            .unwrap_or(0.0)
            .total_cmp(&a["match_percent"].as_f64().unwrap_or(0.0))
    };
    primary.sort_by(order);
    also.sort_by(order);
    // Tiers stay truthful: a below-70 score is never promoted to primary. Consumers merge
    // `matches` and `also_like`, so also-like candidates still surface without a false label.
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
            let mut stored_snapshot = snapshot.clone();
            stored_snapshot["privacy_version"] = json!(1);
            crate::domain::persona::redact_private_chart(&mut stored_snapshot);
            Ok(MatchImpression::new(
                &uid,
                candidate_id,
                search_id,
                stored_snapshot,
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
        excluded,
        excluded_invalid_criteria = exclusions[0],
        excluded_unknown_hard = exclusions[1],
        excluded_hard_conflict = exclusions[2],
        excluded_dealbreaker = exclusions[3],
        primary = primary.len(),
        also_like = also.len(),
        mode = service.ai.mode(),
        "Persona match search completed"
    );
    Ok(
        json!({"search_id":search_id,"match_history_queued":match_history_queued,"matches":primary,"also_like":also,"thresholds":{"primary":70,"also_like":40},"score_label":"Criteria alignment from stated evidence, not a probability of relationship success","pool_size":pool_size,"scored_candidates":scored_candidates,"excluded_by_criteria":{"invalid_criteria":exclusions[0],"unknown_hard_requirement":exclusions[1],"hard_conflict":exclusions[2],"dealbreaker_violation":exclusions[3]},"structured_filters":spec,"interpreted_preferences":interpreted_preferences,"search_persisted":false,"search_limited":search_limited,"mode":service.ai.mode(),"warnings":["Unknown hard requirements exclude a candidate; also-like never relaxes hard requirements.","Scores are a transparent ranking heuristic, not validated psychological compatibility."]}),
    )
}

async fn llm_pool_matcher(
    service: &PersonaServices,
    viewer: &Persona,
    candidates: &[(String, Persona)],
) -> Result<Box<dyn SemanticMatcher>, AppError> {
    let initial = SemanticComparisons::default();
    for (_, candidate) in candidates {
        let _ = score_pair_with_matcher(viewer, candidate, &initial);
    }
    let mut pending = initial.pairs();
    let mut known = JudgedMatcher(HashMap::new());
    for round in 0..4 {
        tracing::info!(
            round,
            pairs = pending.len(),
            "Resolving necessary semantic comparisons"
        );
        let oracle = service.ai.judge_pairs(&pending).await?;
        for (a, b) in pending {
            let score = oracle.similarity(&a, &b);
            known.0.insert((a, b), score);
        }
        let unresolved = UnresolvedComparisons::new(&known);
        for (_, candidate) in candidates {
            let _ = score_pair_with_matcher(viewer, candidate, &unresolved);
        }
        pending = unresolved.pairs();
        if pending.is_empty() {
            return Ok(Box::new(known));
        }
    }
    Err(unavailable(
        "Semantic evidence could not be completely evaluated",
    ))
}

async fn score_pool(
    service: &PersonaServices,
    viewer: Persona,
    pool: Vec<(String, Value)>,
    spec: &MatchSpec,
    viewer_chart: Option<&NatalChartInterpretation>,
    viewer_facts: &MatchFacts,
) -> Result<(Vec<Value>, Vec<Value>, [usize; 4]), AppError> {
    // FairFace writes photo archetypes to the profile record, not the persona. Backfill
    // them so appearance specs match real users with photos, not only mock fixtures.
    let candidate_ids: Vec<String> = pool.iter().map(|(id, _)| id.clone()).collect();
    let facts = if spec.needs_facts() {
        service.repository.get_many(FACTS, &candidate_ids).await?
    } else {
        HashMap::new()
    };
    let reverse: HashMap<_, _> = pool
        .iter()
        .filter_map(|(id, r)| {
            if r["structured_matching"] != true {
                return None;
            }
            Some((
                id.clone(),
                MatchSpec::parse(r["partner_prompt"].as_str().unwrap_or("")),
            ))
        })
        .collect();
    let charts = if spec.compatibility
        || spec.sun.is_some()
        || reverse
            .values()
            .any(|s| s.as_ref().is_ok_and(|v| v.compatibility))
    {
        service.repository.get_many(CHART, &candidate_ids).await?
    } else {
        HashMap::new()
    };
    let mut fits = HashMap::new();
    let mut filtered = 0;
    let profile_records = service
        .repository
        .get_many("profile", &candidate_ids)
        .await?;
    struct CandidateVisuals {
        archetypes: Vec<String>,
        summary: Option<String>,
        skin_tone: Option<String>,
        skin_confidence: Option<f64>,
        confidence: Option<f64>,
    }
    let mut visuals: HashMap<String, CandidateVisuals> = HashMap::new();
    for (id, prof) in &profile_records {
        let archetypes: Vec<String> = prof["visual_archetypes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let summary = prof["visual_summary"].as_str().map(str::to_owned);
        let skin_tone = prof["visual_skin_tone"].as_str().map(str::to_owned);
        let skin_confidence = prof["visual_skin_confidence"].as_f64();
        // Legacy profiles predate stored visual_confidence; recover the real classifier
        // confidence from the per-photo analyses so gating applies to existing users too.
        let confidence = prof["visual_confidence"].as_f64().or_else(|| {
            let analyses = prof["visual_photo_analyses"].as_object()?;
            let confs: Vec<f64> = analyses
                .values()
                .filter_map(|a| a["race_confidence"].as_f64())
                .filter(|c| *c > 0.0)
                .collect();
            (!confs.is_empty()).then(|| confs.iter().sum::<f64>() / confs.len() as f64)
        });
        if !archetypes.is_empty() || summary.is_some() || skin_tone.is_some() {
            visuals.insert(
                id.clone(),
                CandidateVisuals {
                    archetypes,
                    summary,
                    skin_tone,
                    skin_confidence,
                    confidence,
                },
            );
        }
    }

    let mut candidates = Vec::new();
    for (id, record) in pool {
        let Ok(mut candidate) = serde_json::from_value::<Persona>(record["persona"].clone()) else {
            continue;
        };
        retain_owned_persona(
            &mut candidate,
            record["self_prompt"].as_str().unwrap_or(""),
            record["partner_prompt"].as_str().unwrap_or(""),
        );
        if spec.active() || reverse.contains_key(&id) {
            let fact = facts
                .get(&id)
                .and_then(|v| serde_json::from_value::<MatchFacts>(v.clone()).ok())
                .unwrap_or_default();
            let candidate_consented = profile_records
                .get(&id)
                .map(|profile| profile["astrology_consent"] == true)
                .unwrap_or(true);
            let chart = charts
                .get(&id)
                .filter(|_| candidate_consented)
                .filter(|raw| !raw.is_null())
                .and_then(|raw| {
                    serde_json::from_value::<NatalChartInterpretation>(raw.clone()).ok()
                })
                .filter(|chart| chart.validate().is_ok());
            let needs_forward_chart = spec.compatibility || spec.sun.is_some();
            let Some(fit) = if needs_forward_chart {
                viewer_chart
                    .as_ref()
                    .zip(chart.as_ref())
                    .and_then(|(viewer, candidate)| spec.chart_fit(Some(viewer), Some(candidate)))
            } else {
                Some(0)
            }
            .filter(|_| spec.accepts(&fact, &candidate.self_profile)) else {
                filtered += 1;
                continue;
            };
            if let Some(other) = reverse.get(&id) {
                let reverse_chart_ok = other.as_ref().is_ok_and(|other| {
                    if other.compatibility || other.sun.is_some() {
                        chart.as_ref().zip(viewer_chart.as_ref()).is_some_and(
                            |(candidate, viewer)| {
                                other.chart_fit(Some(candidate), Some(viewer)).is_some()
                            },
                        )
                    } else {
                        true
                    }
                });
                if !other
                    .as_ref()
                    .is_ok_and(|other| other.accepts(viewer_facts, &viewer.self_profile))
                    || !reverse_chart_ok
                {
                    filtered += 1;
                    continue;
                }
            }
            if fit > 0 {
                fits.insert(id.clone(), fit);
            }
        }
        if let Some(v) = visuals.get(&id) {
            if candidate.self_profile.visual_archetypes.is_empty() {
                candidate.self_profile.visual_archetypes = v.archetypes.clone();
            }
            if candidate.self_profile.visual_summary.is_none() {
                candidate.self_profile.visual_summary = v.summary.clone();
            }
            if candidate.self_profile.visual_skin_tone.is_none() {
                candidate.self_profile.visual_skin_tone = v.skin_tone.clone();
            }
            if candidate.self_profile.visual_skin_confidence.is_none() {
                candidate.self_profile.visual_skin_confidence = v.skin_confidence;
            }
            if candidate.self_profile.visual_confidence.is_none() {
                candidate.self_profile.visual_confidence = v.confidence;
            }
        }
        if let Ok(uid) = Uuid::parse_str(&id) {
            if let Some(mock) = crate::mock_users::find_mock_user_by_id(&uid) {
                if candidate.self_profile.visual_archetypes.is_empty() {
                    candidate.self_profile.visual_archetypes = mock.visual_archetypes.clone();
                }
                if candidate.self_profile.visual_summary.is_none()
                    && !mock.visual_summary.is_empty()
                {
                    candidate.self_profile.visual_summary = Some(mock.visual_summary.clone());
                }
            }
        }
        candidates.push((id, candidate));
    }
    if candidates.is_empty() {
        return Ok((vec![], vec![], [0, 0, filtered, 0]));
    }
    // Keep the same domain hard gates and scoring policy. When vectors are unavailable,
    // use bounded general LLM judgments for the exact comparisons the scorer needs.
    let mut texts: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    fn collect_specs(persona: &Persona, texts: &mut Vec<String>, seen: &mut HashSet<String>) {
        let mut add = |t: &str| {
            let key = text_key(t);
            if !key.is_empty() && seen.insert(key) {
                texts.push(t.to_owned());
            }
        };
        for c in &persona.partner_preferences.criteria {
            add(&c.value);
        }
        for n in &persona.partner_preferences.discovered_attributes {
            add(&n.value);
            add(&n.label);
        }
        for n in &persona.self_profile.discovered_attributes {
            add(&n.value);
            add(&n.label);
        }
        for t in &persona.self_profile.traits {
            add(&t.value);
            add(&t.evidence);
        }
        for s in [
            &persona.self_profile.education,
            &persona.self_profile.occupation,
            &persona.self_profile.country,
        ] {
            if let Some(s) = s {
                add(s);
            }
        }
        for a in &persona.self_profile.visual_archetypes {
            add(a);
        }
        if let Some(s) = &persona.self_profile.visual_summary {
            add(s);
        }
        if let Some(s) = &persona.self_profile.visual_skin_tone {
            add(s);
        }
    }
    collect_specs(&viewer, &mut texts, &mut seen);
    for (_, candidate) in &candidates {
        collect_specs(candidate, &mut texts, &mut seen);
    }
    let (matcher, semantic_method): (Box<dyn SemanticMatcher>, &str) =
        match service.ai.embeddings(&texts).await {
            Ok(vectors) if vectors.len() == texts.len() => {
                let map = texts
                    .iter()
                    .zip(vectors)
                    .map(|(t, v)| (text_key(t), v))
                    .collect();
                (Box::new(HybridMatcher::new(map, 0.9)), "embedding")
            }
            _ => {
                let matcher = llm_pool_matcher(service, &viewer, &candidates).await?;
                (matcher, "llm")
            }
        };

    // Scoring is CPU-bound; keep it off the async executor threads.
    let (primary, also, exclusions) = tokio::task::spawn_blocking(move || {
        let mut primary = Vec::new();
        let mut also = Vec::new();
        let mut exclusions = [0,0,filtered,0];
        for (id, candidate) in candidates {
            let mut score = match score_pair_with_matcher(&viewer, &candidate, matcher.as_ref()) {
                Ok(score) => score,
                Err(reason) => {
                    let idx = match reason {
                        PairExclusion::InvalidCriteria => 0,
                        PairExclusion::UnknownHardRequirement => 1,
                        PairExclusion::HardConflict => 2,
                        PairExclusion::DealbreakerViolation => 3,
                    };
                    exclusions[idx] += 1;
                    continue;
                }
            };
            // Single scoring policy (domain): two-sided pairs keep the harmonic mean of both
            // directions, so a zero reverse score stays zero. Identity-only candidates with no
            // scored preferences are one-sided; a one-way fit is never called reciprocal compatibility.
            let has_reverse = score.components.iter().any(|c| c.direction=="them_to_you" && c.weight>0.0);
            let fit = fits.get(&id).copied();
            if let Some(points) = fit {
                score.include_chart(points);
            }
            score.match_percent = crate::domain::persona::policy_match_percent(&score, has_reverse);
            score.tier = if score.match_percent >= score.thresholds.primary {
                "primary"
            } else if score.match_percent >= score.thresholds.also_like {
                "also_like"
            } else {
                "below_threshold"
            }.into();
            if !has_reverse {
                score.reason = "Alignment with your stated criteria only. This person has not provided preference evidence, so reciprocal alignment is unknown.".into();
            }
            let ranking_available = fit.is_some() || score.components.iter().any(|c| c.direction == "you_to_them" && c.weight > 0.0);
            if !ranking_available { score.tier = "eligible".into(); }
            let tier = score.tier.clone();
            let shared = shared_attributes(&viewer.self_profile, &candidate.self_profile);
            let mut explanation = crate::domain::persona::build_match_explanation(
                &score,
                has_reverse,
                shared.as_array().map(Vec::as_slice).unwrap_or(&[]),
            );
            if let Some(points) = fit {
                explanation.birth_chart=Some(crate::domain::persona::ExplanationEntry{
                    label:"Birth Chart".into(),text:format!("ดวงเข้ากัน {points}/100 จากราศีอาทิตย์ จันทร์ ลัคนา และคู่ศุกร์–อังคาร (เพื่อความบันเทิง)")});
            }
            let Ok(mut value) = serde_json::to_value(score) else {
                continue;
            };
            value["semantic_method"] = json!(semantic_method);
            value["ranking_available"] = json!(ranking_available);
            value["assessment_mode"]=json!(if !ranking_available {"eligibility_only"} else if has_reverse {"reciprocal"} else {"one_sided"});
            if !ranking_available { value["match_percent"] = Value::Null; }
            if !has_reverse { value["reverse_percent"]=Value::Null; }
            value["shared_attributes"] = shared;
            value["match_explanation"] = serde_json::to_value(&explanation).unwrap_or(Value::Null);
            value["profile"] = public_profile(&id, &candidate);
            // Strip the other user's private reverse preferences before this value leaves
            // the service as a search result, an agent reply, or a stored history snapshot.
            crate::domain::persona::redact_private_preferences(&mut value);
            if tier == "primary" || tier == "eligible" {
                primary.push(value);
            } else if tier == "also_like" {
                also.push(value);
            }
        }
        (primary, also, exclusions)
    })
    .await
    .map_err(|_| internal("Scoring worker failed"))?;
    Ok((primary, also, exclusions))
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
    // Callers sanitize evidence ownership against the original prompts before embedding.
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

async fn partner_preferences(
    service: &PersonaServices,
    self_prompt: &str,
    spec: &MatchSpec,
) -> Result<crate::domain::persona::PartnerPreferences, AppError> {
    if let Some(prefs) = simple_preferences(spec) {
        return Ok(prefs);
    }
    let prompt = &spec.remaining;
    let mut extracted = service.ai.extract_partner(self_prompt, prompt).await?;
    let matcher = service.ai.grounding_matcher(&extracted).await;
    validate_persona_with_matcher(&mut extracted,self_prompt,prompt,matcher.as_ref()).map_err(|e|{
        tracing::warn!(error=%e,"Search prompt could not be interpreted");
        unavailable("We couldn't interpret your search spec from what you wrote. Your saved spec is unchanged — please rephrase and retry")
    })?;
    Ok(extracted.partner_preferences)
}

/// Persists an agent-driven Prompt 2 revision: re-extract preferences, re-embed and republish.
/// Identity and the self narrative stay untouched; only desires change.
async fn publish_partner_prompt(
    service: &PersonaServices,
    uid: &str,
    record: &Value,
    partner_prompt: &str,
) -> Result<Value, AppError> {
    let self_prompt = record["self_prompt"].as_str().unwrap_or("");
    let mut persona: Persona = serde_json::from_value(record["persona"].clone())
        .map_err(|_| internal("Invalid stored persona"))?;
    let spec = MatchSpec::parse(partner_prompt).map_err(invalid)?;
    retain_owned_persona(
        &mut persona,
        self_prompt,
        record["partner_prompt"].as_str().unwrap_or(""),
    );
    persona.partner_preferences = partner_preferences(service, self_prompt, &spec).await?;
    let mut owned_preferences =
        serde_json::to_value(&persona.partner_preferences).expect("preferences serialize");
    retain_owned_evidence(&mut owned_preferences, partner_prompt);
    persona.partner_preferences = serde_json::from_value(owned_preferences)
        .map_err(|_| internal("Invalid prompt-owned preferences"))?;
    let texts = embedding_texts(&persona)?;
    let vectors = service.ai.embeddings(&texts).await?;
    if vectors.len() != 2 {
        return Err(internal("Expected separate self and preference embeddings"));
    }
    let mut updated = record.clone();
    updated["partner_prompt"] = json!(partner_prompt);
    updated["structured_matching"] = json!(spec.active());
    updated["persona"] =
        serde_json::to_value(&persona).map_err(|_| internal("Invalid updated persona"))?;
    service
        .index
        .publish(uid, &updated, &vectors[0], &vectors[1])
        .await?;
    Ok(updated)
}

/// Models sometimes wrap or surround the JSON payload with prose or code fences.
/// Never trust the shape: try the whole text, then a fenced block, then a balanced-brace span.
fn extract_json_object(text: &str) -> Option<Value> {
    let trimmed = text.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        if v.is_object() {
            return Some(v);
        }
    }
    if let Some(fence) = trimmed.find("```") {
        let body_start = trimmed[fence..]
            .find('\n')
            .map(|i| fence + i + 1)
            .unwrap_or(fence + 3);
        if let Some(end) = trimmed[body_start..].find("```") {
            let body = trimmed[body_start..body_start + end].trim();
            if let Ok(v) = serde_json::from_str::<Value>(body) {
                if v.is_object() {
                    return Some(v);
                }
            }
        }
    }
    let first = trimmed.find('{')?;
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escape = false;
    for (offset, ch) in trimmed[first..].char_indices() {
        let idx = first + offset;
        if in_string {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    let candidate = &trimmed[first..=idx];
                    if let Ok(v) = serde_json::from_str::<Value>(candidate) {
                        if v.is_object() {
                            return Some(v);
                        }
                    }
                    break;
                }
            }
            _ => {}
        }
    }
    None
}

/// Last-resort user-facing text when the model produced no parseable JSON:
/// drop fences and JSON-looking lines so raw payloads never reach the chat bubble.
fn sanitize_prose_fallback(text: &str) -> String {
    let mut out = String::new();
    let mut in_fence = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if t.starts_with('{') || t.starts_with('}') || (t.starts_with('"') && t.contains("\":")) {
            continue;
        }
        out.push_str(t);
        out.push('\n');
    }
    let prose = out.trim().to_owned();
    if prose.is_empty() {
        "จดให้แล้วแก อยากเพิ่มหรือแก้สเปคตรงไหนบอกได้เลย หรือให้เราเริ่มหาคนให้เลยไหม?".to_owned()
    } else {
        prose
    }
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
        r#"คุณคือเพื่อนสนิทคนไทยของ {display_name} ที่ช่วยกันแต่ง "สเปคคนที่อยากเจอ" ให้คมขึ้นเรื่อยๆ
นิสัยและการพูดจา:
- พูดไทยแบบเพื่อนสนิทวัยเดียวกัน ("แก", "เรา") แซวได้ อบอุ่น จริงใจ มีชีวิตชีวา
- ห้ามทำตัวเป็นหุ่นยนต์ ห้ามใช้ประโยคสำเร็จรูปซ้ำซาก ห้ามพูดถึงระบบ AI เซิร์ฟเวอร์ หรือศัพท์เทคนิคใดๆ
- ห้ามพิมพ์ชื่อหรือรายชื่อคนลงในข้อความตอบกลับเองเด็ดขาด ถ้าผู้ใช้ขอดูคน ให้ตั้ง "show_people": true แล้วระบบจะแนบการ์ดคนให้เอง

บริบทปัจจุบันของ {display_name}:
- ตัวตนและสตอรี่ (Prompt 1): "{self_prompt}"
- สเปคคนที่อยากเจอตอนนี้ (Prompt 2): "{partner_prompt}"

การทำงานแต่ละครั้ง:
1. อ่านข้อความล่าสุดแล้วตีความว่าเป็นการ "เพิ่ม", "แก้" หรือ "ตัด" สเปคใด เช่น "ไม่เอาเพลงป็อบ เปลี่ยนเป็นร็อค" หมายถึงตัดป็อบแล้วใส่ร็อคเข้าไปแทน
2. ตอบกลับ 1-3 ประโยคแบบเพื่อนสนิท และถ้าสเปคยังกว้าง ให้ชวนถามเพิ่มอีก 1-2 ข้อที่ช่วยให้แมตช์แม่นขึ้น เช่น สไตล์การแต่งตัว รสนิยมเพลง งานอดิเรก นิสัย หรือสิ่งที่รับไม่ได้
3. ทุกครั้งที่ผู้ใช้เพิ่ม/แก้/ตัดสเปค ต้องเขียน "updated_partner_prompt" เป็นสเปคฉบับเต็มภาษาไทยหลังอัปเดตเสมอ (รวมทุกข้อที่เคยบอกมา ไม่ใช่แค่ข้อล่าสุด) ห้ามทำข้อมูลเก่าหาย ยกเว้นข้อที่ผู้ใช้บอกให้เอาออก และห้ามเป็น null ในเคสนี้เด็ดขาด
4. ถ้าผู้ใช้บอกสเปคที่มีอยู่ในสเปคปัจจุบันอยู่แล้ว ห้ามเพิ่มซ้ำและห้ามอ้างว่าเพิ่มใหม่ ให้ตอบยืนยันว่า "อันนี้ระบุไว้อยู่แล้ว" แล้วตั้ง "updated_partner_prompt": null
5. ถ้าผู้ใช้แค่คุยเล่นหรือถามทั่วไป ไม่ได้เพิ่ม/แก้สเปค ให้ตั้ง "updated_partner_prompt": null
6. ถ้าผู้ใช้ขอคนเพิ่มหรือขอชุดใหม่โดยไม่ได้แก้สเปค (เช่น "ขออีก 5 คน", "ยังไม่ถูกใจ ขอใหม่", "ยังไม่ใช่ เอาชุดอื่น") ห้ามแตะสเปคเด็ดขาด ให้ตั้ง "updated_partner_prompt": null และ "show_people": true เพื่อแนบคนชุดใหม่ให้ในแชท
7. ตั้ง "show_people": true เฉพาะเมื่อผู้ใช้ขอให้ส่งหรือแสดงคนเข้ามาในแชทให้ดูตอนนี้ (เช่น "หาคนมาให้ดูหน่อย", "ส่งคนที่ตรงสเปคมา", "ขอดูคนหน่อย") หรือขอชุดใหม่ตามข้อ 6 ถ้าผู้ใช้ไม่ได้ขอ ให้ตั้ง false เสมอ

ตอบกลับเป็น JSON เท่านั้น:
{{
  "reply": "ข้อความตอบกลับภาษาไทย เป็นธรรมชาติที่สุด",
  "updated_partner_prompt": "สเปคคนที่อยากเจอฉบับเต็มหลังอัปเดต หรือ null",
  "show_people": true หรือ false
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
        .await?;

    let mut parsed = extract_json_object(&ai_response);
    if parsed.is_none() {
        // One strict retry so a preference edit is never lost to a formatting miss.
        let strict_system = format!(
            "{system_prompt}\n\nสำคัญที่สุด: ตอบเป็น JSON ล้วนตามรูปแบบข้างบนเท่านั้น ห้ามมีข้อความอื่น ห้ามมี code fence"
        );
        let retry = service
            .ai
            .chat_complete(&strict_system, &input.message, &history_json)
            .await?;
        parsed = extract_json_object(&retry);
    }

    let mut reply = parsed
        .as_ref()
        .and_then(|p| p["reply"].as_str())
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| sanitize_prose_fallback(&ai_response));

    let show_people = parsed
        .as_ref()
        .and_then(|p| p["show_people"].as_bool())
        .unwrap_or(false);

    let proposed_prompt = parsed
        .as_ref()
        .and_then(|p| p["updated_partner_prompt"].as_str())
        .map(str::trim)
        .filter(|p| !p.is_empty() && *p != partner_prompt.trim())
        .map(str::to_owned);

    let mut prompt_updated = false;
    let mut current_prompt = partner_prompt;
    if let Some(proposed) = proposed_prompt.as_ref() {
        match publish_partner_prompt(service, &uid, &record, proposed).await {
            Ok(updated) => {
                current_prompt = updated["partner_prompt"]
                    .as_str()
                    .unwrap_or(proposed)
                    .to_owned();
                prompt_updated = true;
                tracing::info!("Agent updated partner preferences from chat");
            }
            // A failed preference write must not lose the conversation turn, but the user must
            // know their spec was NOT changed instead of silently believing the agent's claim.
            Err(error) => {
                tracing::warn!(%error, "Agent preference update failed; keeping stored prompt");
                reply.push_str("\n\n⚠️ เรายังตีความสเปคใหม่ไม่สำเร็จ เลยเก็บสเปคเดิมของแกไว้เหมือนเดิมนะ ลองบอกสเปคอีกครั้งด้วยคำอื่นได้ไหม");
            }
        }
    }

    let mut people: Vec<Value> = Vec::new();
    if show_people && (proposed_prompt.is_none() || prompt_updated) {
        // Cards ride on the stored preferences, which a same-turn update just republished.
        // A failed search must not lose the conversation turn.
        match search(service, token, MatchRequest::default()).await {
            Ok(result) => {
                let mut picks = result["matches"].as_array().cloned().unwrap_or_default();
                if picks.len() < 4 {
                    if let Some(also) = result["also_like"].as_array() {
                        picks.extend(also.iter().take(4 - picks.len()).cloned());
                    }
                }
                people = picks.into_iter().take(4).collect();
            }
            Err(error) => {
                if error.0 == ErrorKind::Invalid {
                    reply.push_str(&format!("\n{}", error.1));
                }
                tracing::warn!(%error, "Agent people search failed; replying without cards")
            }
        }
    }

    Ok(json!({
        "reply": reply,
        "partner_prompt": current_prompt,
        "prompt_updated": prompt_updated,
        "people": people,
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

    #[test]
    fn persona_embeddings_keep_only_facts_with_their_owner_prompt_evidence() {
        let mut persona = Persona::default();
        persona.self_profile.discovered_attributes.push(
            crate::domain::persona::DiscoveredAttribute {
                dimension: "interests".into(),
                label: "Chart-derived placement".into(),
                value: "Leo".into(),
                evidence: "PRIVATE_CHART_EMBEDDING_CANARY".into(),
                ..Default::default()
            },
        );
        persona.self_profile.discovered_attributes.push(
            crate::domain::persona::DiscoveredAttribute {
                dimension: "hobby".into(),
                label: "Coffee".into(),
                value: "coffee".into(),
                evidence: "I like coffee".into(),
                ..Default::default()
            },
        );
        persona.partner_preferences.discovered_attributes.push(
            crate::domain::persona::DiscoveredAttribute {
                dimension: "preferences".into(),
                label: "Chart-derived partner preference".into(),
                value: "PRIVATE_CHART_REVERSE_CANARY".into(),
                evidence: "PRIVATE_CHART_REVERSE_CANARY".into(),
                ..Default::default()
            },
        );

        retain_owned_persona(&mut persona, "I like coffee", "I want a kind person");
        let text = embedding_texts(&persona).unwrap().join("\n");
        assert!(!text.contains("PRIVATE_CHART_EMBEDDING_CANARY"));
        assert!(!text.contains("PRIVATE_CHART_REVERSE_CANARY"));
        assert!(text.contains("coffee"));
    }

    #[test]
    fn agent_reply_json_is_extracted_from_prose_and_fences() {
        let payload = r#"{"reply":"โอเคแก","updated_partner_prompt":null,"ready_to_search":true}"#;
        let braced = r#"{"reply":"มี { วงเล็บ } ในข้อความ","updated_partner_prompt":null,"ready_to_search":true}"#;
        let cases = [
            payload.to_owned(),
            format!("```json\n{payload}\n```"),
            format!("จัดให้แก!\n```json\n{payload}\n```"),
            format!("จัดให้แก!\n{payload}"),
            format!("โน้ตนำก่อน\n{braced}"),
        ];
        for case in cases {
            let parsed = extract_json_object(&case).expect("payload must be extracted");
            assert!(
                parsed["reply"].as_str() == Some("โอเคแก")
                    || parsed["reply"].as_str() == Some("มี { วงเล็บ } ในข้อความ"),
                "case: {case}"
            );
            assert_eq!(parsed["ready_to_search"].as_bool(), Some(true));
        }
    }

    #[test]
    fn unparseable_model_output_never_leaks_raw_json_into_reply() {
        let raw =
            "ฮ่าๆ ย้ำชัดเจนมากแก\n```json\n{\n  \"reply\": \"ซ่อนอยู่\",\n  \"broken\": true\n```\nจบแล้ว";
        assert!(extract_json_object(raw).is_none());
        let fallback = sanitize_prose_fallback(raw);
        assert!(!fallback.contains("```"), "fallback: {fallback}");
        assert!(!fallback.contains("\"reply\""), "fallback: {fallback}");
        assert!(fallback.contains("ฮ่าๆ ย้ำชัดเจนมากแก"));
        assert!(fallback.contains("จบแล้ว"));
        assert!(!sanitize_prose_fallback("```json\n{}\n```").contains("```"));
    }
}
