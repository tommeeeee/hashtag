//! Two-prompt onboarding and reciprocal matching, depending only on domain and ports.
use crate::domain::match_spec::{MatchFacts, MatchSpec};
use crate::{
    application::{
        ports::Repository,
        services::persona::{PersonaRetrieval, PersonaServices},
        services::support::user,
    },
    domain::{
        chart_generation::ChartRevision,
        compatibility::{
            self, CompatibilityParticipant, CompatibilityRequest, GateStatus, MutualConsent,
        },
        error::{AppError, ErrorKind},
        match_history::MatchImpression,
        persona::{
            apply_identity_policy, score_pair_with_matcher, validate_persona_with_matcher,
            Criterion, LexicalMatcher, PairExclusion, Persona, ProfileIdentity, SelfProfile,
        },
    },
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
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

fn strip_chart(persona: &mut Persona) {
    persona
        .self_profile
        .discovered_attributes
        .retain(|a| a.dimension != "birth_chart");
}

fn apply_matching_mbti(
    persona: &mut Persona,
    details_record: Option<&Value>,
) -> Result<(), AppError> {
    let details = details_record
        .map(|record| {
            serde_json::from_value::<crate::domain::profile_details::ProfileDetails>(record.clone())
                .map_err(|_| internal("Invalid saved profile details"))
        })
        .transpose()?;
    let mbti = details
        .filter(|details| details.mbti_matching_consent)
        .and_then(|details| details.mbti_type);
    persona.self_profile.mbti = mbti
        .map(|value| {
            let value =
                serde_json::to_value(value).map_err(|_| internal("Invalid saved MBTI type"))?;
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| internal("Invalid saved MBTI type"))
        })
        .transpose()?;
    persona
        .self_profile
        .traits
        .retain(|trait_value| !trait_value.attribute.to_ascii_lowercase().contains("mbti"));
    persona
        .self_profile
        .discovered_attributes
        .retain(|attribute| {
            !attribute.dimension.to_ascii_lowercase().contains("mbti")
                && !attribute.label.to_ascii_lowercase().contains("mbti")
                && !attribute
                    .ontology_path
                    .as_deref()
                    .is_some_and(|path| path.to_ascii_lowercase().contains("mbti"))
        });
    Ok(())
}

fn simple_preferences(spec: &MatchSpec) -> Option<crate::domain::persona::PartnerPreferences> {
    if !spec.active() {
        return None;
    }
    let mut prefs = crate::domain::persona::PartnerPreferences::default();
    let gender = spec.gender.or_else(|| match spec.remaining.trim() {
        "หนุ่ม" | "ผู้ชาย" => Some("male"),
        "สาว" | "ผู้หญิง" => Some("female"),
        _ => None,
    });
    if gender.is_none() && !matches!(spec.remaining.trim(), "" | "คน") {
        return None;
    }
    if let Some(gender) = gender {
        prefs.criteria.push(Criterion {
            attribute: "gender".into(),
            value: gender.into(),
            kind: "hard".into(),
            weight: 1.,
            evidence: spec.remaining.clone(),
            ..Default::default()
        });
    }
    if let Some((min_age, max_age)) = spec.age {
        prefs.criteria.push(Criterion {
            attribute: "age".into(),
            value: String::new(),
            kind: "hard".into(),
            weight: 1.,
            min: Some(f64::from(min_age)),
            max: Some(f64::from(max_age)),
            evidence: spec.remaining.clone(),
            ..Default::default()
        });
    }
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
    let details = service
        .repository
        .get("profile_details", &uid)
        .await?
        .ok_or_else(|| invalid("Save an exact birth date to verify 18+ eligibility"))?;
    let details: crate::domain::profile_details::ProfileDetails =
        serde_json::from_value(details).map_err(|_| internal("Invalid saved profile details"))?;
    if !details.age_eligible(Utc::now().date_naive()) {
        return Err(invalid(
            "An exact birth date showing an age from 18 through 120 is required",
        ));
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
    let record = service
        .index
        .get(&uid)
        .await?
        .ok_or_else(|| invalid("Confirm your self story before matching"))?;
    let mut viewer: Persona = serde_json::from_value(record["persona"].clone())
        .map_err(|_| internal("Invalid stored persona"))?;
    let viewer_details = service.repository.get("profile_details", &uid).await?;
    apply_matching_mbti(&mut viewer, viewer_details.as_ref())?;
    strip_chart(&mut viewer);
    let mut spec = MatchSpec::parse(
        input
            .prompt
            .as_deref()
            .or(record["partner_prompt"].as_str())
            .unwrap_or(""),
    )
    .map_err(invalid)?;
    let require_chart_match = true;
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
    let viewer_facts_record = service.repository.get(FACTS, &uid).await?;
    let viewer_facts = viewer_facts_record
        .as_ref()
        .and_then(|value| serde_json::from_value::<MatchFacts>(value.clone()).ok())
        .unwrap_or_default();
    let interpreted_preferences;
    if let Some(prompt) = input.prompt.as_deref() {
        if !(3..=6000).contains(&prompt.trim().chars().count()) {
            return Err(invalid("Search prompt must contain 3–6000 characters"));
        }
    }
    if input.prompt.is_none() {
        if let Some(prefs) = simple_preferences(&spec) {
            viewer.partner_preferences = prefs;
        }
    }
    if let Some(gender) = spec.gender {
        if !viewer
            .partner_preferences
            .criteria
            .iter()
            .any(|criterion| criterion.attribute.eq_ignore_ascii_case("gender"))
        {
            viewer.partner_preferences.criteria.push(Criterion {
                attribute: "gender".into(),
                value: gender.into(),
                kind: "hard".into(),
                weight: 1.0,
                evidence: "Explicit match prompt".into(),
                ..Default::default()
            });
        }
    }
    if let Some((min_age, max_age)) = spec.age {
        viewer.partner_preferences.criteria.push(Criterion {
            attribute: "age".into(),
            value: String::new(),
            kind: "hard".into(),
            weight: 1.0,
            min: Some(f64::from(min_age)),
            max: Some(f64::from(max_age)),
            evidence: "Explicit match prompt".into(),
            ..Default::default()
        });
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
    let mut budget = MAX_DIRECTION_POOL;
    let (mut primary, mut also, exclusions, pool_size, search_limited) = loop {
        let options = PersonaRetrieval {
            required_gender: required_gender.clone(),
            min_age,
            max_age,
            per_direction_limit: budget,
            look: spec.look,
            monthly_thb: spec.monthly_thb,
            needs_chart: require_chart_match || spec.compatibility || spec.sun.is_some(),
        };
        let mut pool = if require_chart_match {
            service
                .index
                .retrieve_for_llm(&uid, &exclude, &options)
                .await?
        } else {
            service
                .index
                .retrieve(&uid, &[], &[], &exclude, &options)
                .await?
        };
        let pool_size = pool.len();
        pool.retain(|(id, _)| id != &uid && !blocked.contains(id) && !exclude.contains(id));
        let (primary, also, exclusions) = score_pool(
            service,
            &uid,
            viewer.clone(),
            pool,
            &spec,
            &viewer_facts,
            viewer_details.as_ref(),
            viewer_facts_record.as_ref(),
            require_chart_match,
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
            Ok(MatchImpression::new(
                &uid,
                candidate_id,
                search_id,
                snapshot.clone(),
                matched_at,
            ))
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let public_candidate_ids: Vec<String> = primary
        .iter()
        .chain(also.iter())
        .filter_map(|item| item["profile"]["id"].as_str().map(str::to_owned))
        .collect();
    let public_details = service
        .repository
        .get_many("profile_details", &public_candidate_ids)
        .await?;
    for item in primary.iter_mut().chain(also.iter_mut()) {
        let Some(id) = item["profile"]["id"].as_str() else {
            continue;
        };
        let Some(details) = public_details.get(id) else {
            continue;
        };
        if details["mbti_display_consent"].as_bool() != Some(true) {
            continue;
        }
        match serde_json::from_value::<crate::domain::profile_details::MbtiType>(
            details["mbti_type"].clone(),
        ) {
            Ok(mbti) => item["profile"]["mbti_type"] = json!(mbti),
            Err(_) if !details["mbti_type"].is_null() => {
                tracing::warn!(candidate_id = %id, "Ignoring invalid owner-consented MBTI projection");
            }
            Err(_) => {}
        }
    }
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
        json!({"search_id":search_id,"match_history_queued":match_history_queued,"matches":primary,"also_like":also,"thresholds":{"primary":70,"also_like":40},"score_label":"0–100 symbolic Western+BaZi index; Matrix pair evidence is unscored, and no three-system score is available. Not a probability of relationship success.","pool_size":pool_size,"scored_candidates":scored_candidates,"excluded_by_criteria":{"invalid_criteria":exclusions[0],"unknown_hard_requirement":exclusions[1],"hard_conflict":exclusions[2],"dealbreaker_violation":exclusions[3]},"structured_filters":spec,"interpreted_preferences":interpreted_preferences,"search_persisted":false,"search_limited":search_limited,"mode":service.ai.mode(),"warnings":["Unknown hard requirements exclude a candidate; also-like never relaxes hard requirements.","Profile, embedding, and LLM scores are not used for recommendation ranking.","Missing, stale, unconfirmed, or unconsented chart data excludes a candidate.","The displayed numeric chart index covers Western and BaZi only; Matrix has no supported numeric pair formula."]}),
    )
}

async fn score_pool(
    service: &PersonaServices,
    viewer_id: &str,
    viewer: Persona,
    pool: Vec<(String, Value)>,
    spec: &MatchSpec,
    viewer_facts: &MatchFacts,
    viewer_details: Option<&Value>,
    viewer_facts_record: Option<&Value>,
    require_chart_match: bool,
) -> Result<(Vec<Value>, Vec<Value>, [usize; 4]), AppError> {
    // FairFace writes photo archetypes to the profile record, not the persona. Backfill
    // them so appearance specs match real users with photos, not only mock fixtures.
    let candidate_ids: Vec<String> = pool.iter().map(|(id, _)| id.clone()).collect();
    let matching_details = service
        .repository
        .get_many("profile_details", &candidate_ids)
        .await?;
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
    let has_saved_pair_preferences = !viewer.partner_preferences.criteria.is_empty()
        || pool.iter().any(|(_, record)| {
            record["persona"]["partner_preferences"]["criteria"]
                .as_array()
                .is_some_and(|criteria| !criteria.is_empty())
        });
    let needs_pair_preferences = has_saved_pair_preferences
        || spec.compatibility
        || spec.mbti.is_some()
        || reverse.values().any(|value| {
            value
                .as_ref()
                .is_ok_and(|parsed| parsed.compatibility || parsed.mbti.is_some())
        });
    let facts = if spec.needs_facts() || needs_pair_preferences {
        service.repository.get_many(FACTS, &candidate_ids).await?
    } else {
        HashMap::new()
    };
    let needs_compatibility = require_chart_match
        || spec.compatibility
        || reverse
            .values()
            .any(|value| value.as_ref().is_ok_and(|parsed| parsed.compatibility));
    let chart_revisions = if needs_compatibility {
        let mut owners = candidate_ids.clone();
        owners.push(viewer_id.to_owned());
        service
            .repository
            .list_by_owners("birth_chart_revision", &owners)
            .await?
    } else {
        HashMap::new()
    };
    let mut fits = HashMap::new();
    let mut chart_compatibilities = HashMap::new();
    let mut criteria_alignments = HashMap::new();
    let mut filtered = 0;
    let mut unknown_hard_requirements = 0;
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
        apply_matching_mbti(&mut candidate, matching_details.get(&id))?;
        strip_chart(&mut candidate);
        let candidate_spec = reverse.get(&id).and_then(|value| value.as_ref().ok());
        if reverse.contains_key(&id) && candidate_spec.is_none() {
            filtered += 1;
            continue;
        }
        let fact = facts
            .get(&id)
            .and_then(|v| serde_json::from_value::<MatchFacts>(v.clone()).ok())
            .unwrap_or_default();
        let mut chart_report = None;
        if needs_compatibility {
            let first = participant_charts(chart_revisions.get(viewer_id), viewer_id);
            let second = participant_charts(chart_revisions.get(&id), &id);
            if let (Some((first_western, first_bazi)), Some((second_western, second_bazi))) =
                (first, second)
            {
                if !current_chart_inputs_match(viewer_details, &first_western, &first_bazi)
                    || !matching_details.get(&id).is_some_and(|details| {
                        current_chart_inputs_match(Some(details), &second_western, &second_bazi)
                    })
                {
                    filtered += 1;
                    continue;
                }
                let report = compatibility::evaluate(CompatibilityRequest {
                    first: CompatibilityParticipant {
                        expected_western_revision: first_western.revision,
                        expected_bazi_revision: first_bazi.revision,
                        western: &first_western,
                        bazi: &first_bazi,
                    },
                    second: CompatibilityParticipant {
                        expected_western_revision: second_western.revision,
                        expected_bazi_revision: second_bazi.revision,
                        western: &second_western,
                        bazi: &second_bazi,
                    },
                    mutual_consent: MutualConsent {
                        first: viewer_details.is_some_and(|details| {
                            details["astrology_consent"] == true
                                && details["birth_chart_matching_consent"] == true
                        }),
                        second: matching_details.get(&id).is_some_and(|details| {
                            details["astrology_consent"] == true
                                && details["birth_chart_matching_consent"] == true
                        }),
                    },
                });
                if require_chart_match && report.gate != GateStatus::Ready {
                    filtered += 1;
                    continue;
                }
                chart_report = Some(report);
            } else if require_chart_match {
                filtered += 1;
                continue;
            }
        }
        if require_chart_match || spec.active() || reverse.contains_key(&id) {
            let chart_fit = if require_chart_match || spec.compatibility {
                chart_report.as_ref().and_then(|report| report.index)
            } else {
                None
            };
            let Some(fit) = chart_fit.filter(|_| spec.accepts(&fact, &candidate.self_profile))
            else {
                filtered += 1;
                continue;
            };
            if let Some(other) = candidate_spec {
                if !other.accepts(viewer_facts, &viewer.self_profile)
                    || (other.compatibility
                        && !chart_report
                            .as_ref()
                            .is_some_and(|report| report.gate == GateStatus::Ready))
                {
                    filtered += 1;
                    continue;
                }
            }
            let preferences = pair_preferences_for(
                &viewer,
                Some(&candidate),
                spec,
                candidate_spec,
                needs_compatibility,
            );
            let needs_pair_score =
                has_pair_preferences(&preferences.0) || has_pair_preferences(&preferences.1);
            if needs_pair_score {
                let requester_facts = viewer_facts_record
                    .and_then(|value| serde_json::from_value::<MatchFacts>(value.clone()).ok());
                let candidate_facts = facts
                    .get(&id)
                    .and_then(|value| serde_json::from_value::<MatchFacts>(value.clone()).ok());
                let requester = pair_match_profile(
                    &viewer,
                    requester_facts.as_ref(),
                    viewer_details,
                    &preferences.0,
                );
                let other = pair_match_profile(
                    &candidate,
                    candidate_facts.as_ref(),
                    matching_details.get(&id),
                    &preferences.1,
                );
                let evidence = chart_report
                    .as_ref()
                    .map(pair_chart_evidence)
                    .unwrap_or_default();
                let pair =
                    crate::domain::pair_preferences::score_pair(&requester, &other, &evidence)
                        .map_err(|_| internal("Invalid deterministic match preferences"))?;
                if !pair.eligible {
                    if has_unknown_hard_failure(&pair) {
                        unknown_hard_requirements += 1;
                    } else {
                        filtered += 1;
                    }
                    continue;
                }
                criteria_alignments.insert(
                    id.clone(),
                    criteria_alignment_summary(&pair, chart_report.as_ref()),
                );
            }
            if require_chart_match || fit > 0.0 || spec.compatibility {
                fits.insert(id.clone(), fit);
            }
            if require_chart_match || spec.compatibility {
                if let Some(report) = chart_report.as_ref() {
                    chart_compatibilities.insert(id.clone(), compatibility_summary(report));
                }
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
        return Ok((vec![], vec![], [0, unknown_hard_requirements, filtered, 0]));
    }
    let matcher = LexicalMatcher;

    // Scoring is CPU-bound; keep it off the async executor threads.
    let (primary, also, exclusions) = tokio::task::spawn_blocking(move || {
        let mut primary = Vec::new();
        let mut also = Vec::new();
        let mut exclusions = [0, unknown_hard_requirements, filtered, 0];
        for (id, candidate) in candidates {
            let mut score = match score_pair_with_matcher(&viewer, &candidate, &matcher) {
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
                score.match_percent = points;
                score.forward_percent = points;
                score.reverse_percent = points;
                score.coverage = chart_compatibilities
                    .get(&id)
                    .and_then(|report| report["evidence_coverage_percent"].as_f64())
                    .unwrap_or_default();
                score.components.clear();
                score.reason = "Chart evidence alignment from current, confirmed, mutually consented revisions; not a relationship-success probability.".into();
                score.tier = if points >= score.thresholds.primary {
                    "primary"
                } else if points >= score.thresholds.also_like {
                    "also_like"
                } else {
                    "eligible"
                }
                .into();
            } else {
                score.match_percent = crate::domain::persona::policy_match_percent(&score, has_reverse);
                score.tier = if score.match_percent >= score.thresholds.primary {
                    "primary"
                } else if score.match_percent >= score.thresholds.also_like {
                    "also_like"
                } else {
                    "below_threshold"
                }
                .into();
            }
            if fit.is_none() {
                continue;
            }
            let ranking_available = fit.is_some() || score.components.iter().any(|c| c.direction == "you_to_them" && c.weight > 0.0);
            if !ranking_available { score.tier = "eligible".into(); }
            let tier = score.tier.clone();
            let shared = if fit.is_some() {
                json!([])
            } else {
                shared_attributes(&viewer.self_profile, &candidate.self_profile)
            };
            let explanation = if fit.is_some() {
                json!({
                    "summary":"Ranked only from current, confirmed, mutually consented chart evidence.",
                    "score_note":"A 0–100 symbolic alignment index, not a probability of relationship success.",
                    "shared":[],
                    "you_to_them":[],
                    "them_to_you":[],
                    "differences":[],
                    "unknowns":[],
                    "birth_chart":{"label":"Chart evidence","text":"See aggregate scores, coverage, and evidence counts; chart facts are not disclosed without explicit disclosure consent."}
                })
            } else {
                serde_json::to_value(crate::domain::persona::build_match_explanation(
                    &score,
                    has_reverse,
                    shared.as_array().map(Vec::as_slice).unwrap_or(&[]),
                ))
                .unwrap_or(Value::Null)
            };
            let Ok(mut value) = serde_json::to_value(score) else {
                continue;
            };
            value["semantic_method"] = json!("chart_rules");
            value["ranking_available"] = json!(ranking_available);
            value["assessment_mode"]=json!(if fit.is_some() {"chart_only"} else if !ranking_available {"eligibility_only"} else if has_reverse {"reciprocal"} else {"one_sided"});
            if !ranking_available { value["match_percent"] = Value::Null; }
            if fit.is_none() && !has_reverse { value["reverse_percent"]=Value::Null; }
            value["shared_attributes"] = shared;
            value["match_explanation"] = explanation;
            value["profile"] = public_profile(&id, &candidate);
            if let Some(compatibility) = chart_compatibilities.get(&id) {
                value["chart_compatibility"] = compatibility.clone();
            }
            if let Some(alignment) = criteria_alignments.get(&id) {
                value["criteria_alignment"] = alignment.clone();
            }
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

fn participant_charts(
    revisions: Option<&Vec<Value>>,
    owner: &str,
) -> Option<(ChartRevision, ChartRevision)> {
    let revisions = revisions?;
    let latest = |system: &str| -> Option<ChartRevision> {
        let matches: Vec<_> = revisions
            .iter()
            .filter(|value| value["system"].as_str() == Some(system))
            .collect();
        let latest_revision = matches
            .iter()
            .filter_map(|value| value["revision"].as_u64())
            .max()?;
        let mut latest = matches
            .into_iter()
            .filter(|value| value["revision"].as_u64() == Some(latest_revision));
        let value = latest.next()?.clone();
        if latest.next().is_some() || latest_revision == 0 {
            return None;
        }
        serde_json::from_value(value).ok()
    };
    let western = latest("western.natal")?;
    let bazi = latest("bazi.four-pillars")?;
    (western.subject_ref == owner && bazi.subject_ref == owner).then_some((western, bazi))
}

fn current_chart_inputs_match(
    details: Option<&Value>,
    western: &ChartRevision,
    bazi: &ChartRevision,
) -> bool {
    let Some(details) = details else {
        return false;
    };
    if details["astrology_consent"] != true
        || details["birth_chart_matching_consent"] != true
        || details["birth_date_precision"] != "exact"
    {
        return false;
    }

    [western, bazi].iter().all(|chart| {
        chart.source["birth_date"] == details["birth_date"]
            && chart.source["birth_date_precision"] == details["birth_date_precision"]
            && chart.source["birth_time_local"] == details["birth_time_local"]
            && chart.source["birth_time_precision"] == details["birth_time_precision"]
            && chart.source["birth_calendar"] == details["birth_calendar"]
            && chart.source["birth_place"]["id"] == details["birth_place"]["id"]
            && chart.source["birth_place"]["city"] == details["birth_place"]["city"]
            && chart.source["birth_place"]["country"] == details["birth_place"]["country"]
            && chart.source["birth_place"]["latitude"] == details["birth_place"]["latitude"]
            && chart.source["birth_place"]["longitude"] == details["birth_place"]["longitude"]
            && chart.source["timezone"] == details["birth_place"]["time_zone"]
            && chart.context["utc_offset_seconds"] == details["birth_utc_offset_seconds"]
    })
}

fn pair_preferences_for(
    requester_persona: &Persona,
    other_persona: Option<&Persona>,
    requester_spec: &MatchSpec,
    other: Option<&MatchSpec>,
    needs_compatibility: bool,
) -> (
    crate::domain::pair_preferences::MatchPreferences,
    crate::domain::pair_preferences::MatchPreferences,
) {
    use crate::domain::pair_preferences::{ChartPreference, MatchPreferences, MbtiPreference};

    fn for_prompt(prompt: Option<&MatchSpec>, needs_compatibility: bool) -> MatchPreferences {
        let mut preferences = MatchPreferences::default();
        if needs_compatibility && prompt.is_some_and(|spec| spec.compatibility) {
            preferences.natal_synastry = Some(ChartPreference {
                weight_bps: 6_000,
                ..Default::default()
            });
            preferences.bazi = Some(ChartPreference {
                weight_bps: 4_000,
                ..Default::default()
            });
        }
        if let Some(value) = prompt.and_then(|spec| spec.mbti.as_deref()) {
            if let Some(mbti) = pair_mbti(value) {
                preferences.mbti = Some(MbtiPreference {
                    preferred_types: vec![mbti],
                    required: true,
                    weight_bps: 10_000,
                });
            }
        }
        preferences
    }

    let mut requester_preferences = for_prompt(Some(requester_spec), needs_compatibility);
    add_persona_preferences(
        &mut requester_preferences,
        &requester_persona.partner_preferences,
    );
    let mut other_preferences = for_prompt(other, needs_compatibility);
    if let Some(persona) = other_persona {
        add_persona_preferences(&mut other_preferences, &persona.partner_preferences);
    }
    (requester_preferences, other_preferences)
}

fn has_pair_preferences(preferences: &crate::domain::pair_preferences::MatchPreferences) -> bool {
    preferences.age.is_some()
        || preferences.income.is_some()
        || preferences.country.is_some()
        || preferences.occupation.is_some()
        || preferences.university.is_some()
        || preferences.interests.is_some()
        || preferences.goals.is_some()
        || preferences.explicit_styles.is_some()
        || preferences.other.is_some()
        || preferences.mbti.is_some()
        || preferences.natal_synastry.is_some()
        || preferences.bazi.is_some()
}

fn has_unknown_hard_failure(pair: &crate::domain::pair_preferences::PairScore) -> bool {
    [&pair.a_to_b, &pair.b_to_a].into_iter().any(|direction| {
        direction
            .dimensions
            .iter()
            .any(|dimension| dimension.hard_passed == Some(false) && dimension.coverage_bps == 0)
    })
}

#[derive(Clone, Copy)]
enum AlignmentGroup {
    Natal,
    BaZi,
    Mbti,
    StatedPreferences,
    Overall,
}

fn criteria_alignment_summary(
    pair: &crate::domain::pair_preferences::PairScore,
    report: Option<&compatibility::CompatibilityReport>,
) -> Value {
    json!({
        "measure": "Criteria alignment from consented evidence, not a probability of relationship success.",
        "percent": bps_percent(pair.score_bps),
        "evidence_coverage_percent": bps_percent(pair.coverage_bps),
        "directions": {
            "requester_to_candidate": alignment_direction(&pair.a_to_b, AlignmentGroup::Overall, report),
            "candidate_to_requester": alignment_direction(&pair.b_to_a, AlignmentGroup::Overall, report),
        },
        "natal": {
            "requester_to_candidate": alignment_direction(&pair.a_to_b, AlignmentGroup::Natal, report),
            "candidate_to_requester": alignment_direction(&pair.b_to_a, AlignmentGroup::Natal, report),
        },
        "bazi": {
            "requester_to_candidate": alignment_direction(&pair.a_to_b, AlignmentGroup::BaZi, report),
            "candidate_to_requester": alignment_direction(&pair.b_to_a, AlignmentGroup::BaZi, report),
        },
        "mbti": {
            "requester_to_candidate": alignment_direction(&pair.a_to_b, AlignmentGroup::Mbti, report),
            "candidate_to_requester": alignment_direction(&pair.b_to_a, AlignmentGroup::Mbti, report),
        },
        "stated_preferences": {
            "requester_to_candidate": alignment_direction(&pair.a_to_b, AlignmentGroup::StatedPreferences, report),
            "candidate_to_requester": alignment_direction(&pair.b_to_a, AlignmentGroup::StatedPreferences, report),
        },
        "unknown_chart_fact_keys": report.map(|value| {
            value.unknowns.iter().map(|unknown| unknown.fact_key.clone()).collect::<BTreeSet<_>>()
        }).unwrap_or_default(),
        "interpretation": "Scores summarize evidence coverage and stated preference fit; they are not validated compatibility measures or probabilities of relationship success.",
    })
}

fn bps_percent(value: u16) -> f64 {
    f64::from(value) / 100.0
}

fn alignment_direction(
    direction: &crate::domain::pair_preferences::DirectionalScore,
    group: AlignmentGroup,
    report: Option<&compatibility::CompatibilityReport>,
) -> Value {
    use crate::domain::pair_preferences::Criterion as PairCriterion;

    let dimensions = direction
        .dimensions
        .iter()
        .filter(|dimension| match group {
            AlignmentGroup::Natal => dimension.criterion == PairCriterion::NatalSynastry,
            AlignmentGroup::BaZi => dimension.criterion == PairCriterion::BaZi,
            AlignmentGroup::Mbti => dimension.criterion == PairCriterion::Mbti,
            AlignmentGroup::StatedPreferences => !matches!(
                dimension.criterion,
                PairCriterion::NatalSynastry | PairCriterion::BaZi | PairCriterion::Mbti
            ),
            AlignmentGroup::Overall => true,
        })
        .collect::<Vec<_>>();
    let total_weight = dimensions
        .iter()
        .map(|dimension| u64::from(dimension.weight_bps))
        .sum::<u64>();
    let weighted_score = dimensions
        .iter()
        .map(|dimension| {
            u64::from(dimension.weight_bps)
                * u64::from(dimension.score_bps)
                * u64::from(dimension.coverage_bps)
        })
        .sum::<u64>();
    let weighted_coverage = dimensions
        .iter()
        .map(|dimension| u64::from(dimension.weight_bps) * u64::from(dimension.coverage_bps))
        .sum::<u64>();
    let denominator = total_weight * 10_000;
    let score_percent = (denominator > 0).then(|| {
        let score_bps = (weighted_score + denominator / 2) / denominator;
        score_bps as f64 / 100.0
    });
    let coverage_percent = (total_weight > 0).then(|| {
        let coverage_bps = (weighted_coverage + total_weight / 2) / total_weight;
        coverage_bps as f64 / 100.0
    });
    let coverage = dimensions
        .iter()
        .any(|dimension| dimension.coverage_bps > 0);
    let mut evidence_fact_keys = BTreeSet::new();
    if coverage {
        match group {
            AlignmentGroup::Natal | AlignmentGroup::BaZi => {
                if let Some(report) = report {
                    for rule in &report.rules {
                        let in_group = match group {
                            AlignmentGroup::Natal => {
                                rule.domain == compatibility::RuleDomain::WesternSynastry
                            }
                            AlignmentGroup::BaZi => matches!(
                                rule.domain,
                                compatibility::RuleDomain::BaziDayMaster
                                    | compatibility::RuleDomain::BaziBranchElements
                                    | compatibility::RuleDomain::BaziBranchInteraction
                            ),
                            _ => false,
                        };
                        if in_group {
                            evidence_fact_keys.extend(
                                rule.evidence
                                    .iter()
                                    .map(|evidence| evidence.fact_key.clone()),
                            );
                        }
                    }
                }
            }
            AlignmentGroup::Mbti => {
                evidence_fact_keys.insert("mbti_type".into());
            }
            AlignmentGroup::StatedPreferences => {
                for dimension in &dimensions {
                    if dimension.coverage_bps > 0 {
                        evidence_fact_keys.extend(
                            criterion_fact_keys(dimension.criterion)
                                .iter()
                                .map(|key| (*key).to_owned()),
                        );
                    }
                }
            }
            AlignmentGroup::Overall => {
                for dimension in &dimensions {
                    if dimension.coverage_bps > 0 {
                        evidence_fact_keys.extend(
                            criterion_fact_keys(dimension.criterion)
                                .iter()
                                .map(|key| (*key).to_owned()),
                        );
                    }
                }
                if let Some(report) = report {
                    for rule in &report.rules {
                        evidence_fact_keys.extend(
                            rule.evidence
                                .iter()
                                .map(|evidence| evidence.fact_key.clone()),
                        );
                    }
                }
            }
        }
    }
    let hard_passed = dimensions
        .iter()
        .filter_map(|dimension| dimension.hard_passed)
        .all(|passed| passed);
    json!({
        "percent": score_percent,
        "evidence_coverage_percent": coverage_percent,
        "hard_requirements_passed": dimensions.iter().any(|dimension| dimension.hard_passed.is_some()).then_some(hard_passed),
        "evidence_fact_keys": evidence_fact_keys,
    })
}

fn criterion_fact_keys(
    criterion: crate::domain::pair_preferences::Criterion,
) -> &'static [&'static str] {
    use crate::domain::pair_preferences::Criterion;
    match criterion {
        Criterion::Age => &["age_years"],
        Criterion::Income => &["monthly_income_thb"],
        Criterion::Country => &["country"],
        Criterion::Occupation => &["occupation"],
        Criterion::University => &["university"],
        Criterion::Interests => &["interests"],
        Criterion::Goals => &["goals"],
        Criterion::ExplicitStyles => &["explicit_styles"],
        Criterion::OtherPreferences => &["other_preferences"],
        Criterion::Mbti => &["mbti_type"],
        Criterion::NatalSynastry => &[],
        Criterion::BaZi => &[],
    }
}

fn pair_match_profile(
    persona: &Persona,
    facts: Option<&MatchFacts>,
    details: Option<&Value>,
    preferences: &crate::domain::pair_preferences::MatchPreferences,
) -> crate::domain::pair_preferences::MatchProfile {
    use crate::domain::pair_preferences::{MatchProfile, MatchingConsent};

    let consent = MatchingConsent {
        mbti: details.is_some_and(|value| value["mbti_matching_consent"] == true),
        natal_synastry: details.is_some_and(|value| value["birth_chart_matching_consent"] == true),
        bazi: details.is_some_and(|value| value["birth_chart_matching_consent"] == true),
    };
    let mbti = if consent.mbti {
        details
            .and_then(|value| value["mbti_type"].as_str())
            .and_then(pair_mbti)
    } else {
        None
    };
    let explicit_university = facts
        .map(|value| value.university.trim())
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    MatchProfile {
        age_years: persona
            .self_profile
            .age
            .and_then(|value| u8::try_from(value).ok()),
        monthly_income_thb: facts.and_then(|value| value.monthly_thb),
        // The visible, consented ProfileFact integration is not present on this branch.
        country: None,
        occupation: None,
        university: explicit_university,
        interests: facts.map(|value| value.interests.clone()),
        explicit_styles: facts
            .map(|value| value.look.trim())
            .filter(|value| !value.is_empty())
            .map(|value| vec![value.to_owned()]),
        mbti,
        consent,
        preferences: preferences.clone(),
        ..Default::default()
    }
}

fn pair_mbti(value: &str) -> Option<crate::domain::pair_preferences::MbtiType> {
    use crate::domain::pair_preferences::MbtiType::*;
    match value.trim().to_ascii_uppercase().as_str() {
        "INTJ" => Some(Intj),
        "INTP" => Some(Intp),
        "ENTJ" => Some(Entj),
        "ENTP" => Some(Entp),
        "INFJ" => Some(Infj),
        "INFP" => Some(Infp),
        "ENFJ" => Some(Enfj),
        "ENFP" => Some(Enfp),
        "ISTJ" => Some(Istj),
        "ISFJ" => Some(Isfj),
        "ESTJ" => Some(Estj),
        "ESFJ" => Some(Esfj),
        "ISTP" => Some(Istp),
        "ISFP" => Some(Isfp),
        "ESTP" => Some(Estp),
        "ESFP" => Some(Esfp),
        _ => None,
    }
}

fn add_persona_preferences(
    target: &mut crate::domain::pair_preferences::MatchPreferences,
    source: &crate::domain::persona::PartnerPreferences,
) {
    use crate::domain::pair_preferences::{
        AgePreference, IncomePreference, SetPreference, TextPreference, UniversityPreference,
    };

    fn weight(value: f64) -> u32 {
        if value.is_finite() && (0.0..=1.0).contains(&value) {
            (value * 10_000.0).round() as u32
        } else {
            0
        }
    }
    fn integer(value: Option<f64>) -> Option<u32> {
        value
            .filter(|value| value.is_finite() && *value >= 0.0 && value.fract() == 0.0)
            .and_then(|value| u32::try_from(value as u64).ok())
    }
    fn hard(kind: &str) -> bool {
        matches!(
            kind.trim().to_ascii_lowercase().as_str(),
            "hard" | "dealbreaker" | "required"
        )
    }
    fn add_set(
        target: &mut Option<SetPreference>,
        value: &str,
        is_required: bool,
        weight_bps: u32,
    ) {
        if value.trim().is_empty() {
            return;
        }
        let preference = target.get_or_insert_with(SetPreference::default);
        let values = if is_required {
            &mut preference.required
        } else {
            &mut preference.preferred
        };
        if !values
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(value.trim()))
        {
            values.push(value.trim().to_owned());
        }
        preference.weight_bps = preference.weight_bps.max(weight_bps);
    }

    for criterion in &source.criteria {
        let attribute = criterion.attribute.trim().to_ascii_lowercase();
        let is_required = hard(&criterion.kind);
        let weight_bps = weight(criterion.weight);
        match attribute.as_str() {
            "age" => {
                if !is_required {
                    continue;
                }
                let min_years = integer(criterion.min)
                    .or_else(|| criterion.value.trim().parse::<u32>().ok())
                    .and_then(|value| u8::try_from(value).ok());
                let max_years = integer(criterion.max).and_then(|value| u8::try_from(value).ok());
                if min_years.is_some() || max_years.is_some() {
                    let preference = target.age.get_or_insert_with(AgePreference::default);
                    preference.min_years = match (preference.min_years, min_years) {
                        (Some(current), Some(next)) => Some(current.max(next)),
                        (current, next) => current.or(next),
                    };
                    preference.max_years = match (preference.max_years, max_years) {
                        (Some(current), Some(next)) => Some(current.min(next)),
                        (current, next) => current.or(next),
                    };
                    preference.required = true;
                    preference.weight_bps = preference.weight_bps.max(weight_bps);
                }
            }
            "income" | "income_range" | "salary" | "salary_range" | "monthly_income"
            | "monthly_salary" => {
                let min_monthly_thb =
                    integer(criterion.min).or_else(|| criterion.value.trim().parse::<u32>().ok());
                let max_monthly_thb = integer(criterion.max);
                if min_monthly_thb.is_some() || max_monthly_thb.is_some() {
                    let preference = target.income.get_or_insert_with(IncomePreference::default);
                    preference.min_monthly_thb = match (preference.min_monthly_thb, min_monthly_thb)
                    {
                        (Some(current), Some(next)) => Some(current.max(next)),
                        (current, next) => current.or(next),
                    };
                    preference.max_monthly_thb = match (preference.max_monthly_thb, max_monthly_thb)
                    {
                        (Some(current), Some(next)) => Some(current.min(next)),
                        (current, next) => current.or(next),
                    };
                    preference.required |= is_required;
                    preference.weight_bps = preference.weight_bps.max(weight_bps);
                }
            }
            "university" | "education" => {
                if criterion.value.trim().is_empty() {
                    continue;
                }
                let preference = target
                    .university
                    .get_or_insert_with(UniversityPreference::default);
                if is_required {
                    preference
                        .required
                        .get_or_insert_with(|| criterion.value.trim().into());
                } else {
                    preference
                        .preferred
                        .get_or_insert_with(|| criterion.value.trim().into());
                }
                preference.weight_bps = preference.weight_bps.max(weight_bps);
            }
            "country" | "location" => {
                if criterion.value.trim().is_empty() {
                    continue;
                }
                let preference = target.country.get_or_insert_with(TextPreference::default);
                if is_required {
                    preference
                        .required
                        .get_or_insert_with(|| criterion.value.trim().into());
                } else {
                    preference
                        .preferred
                        .get_or_insert_with(|| criterion.value.trim().into());
                }
                preference.weight_bps = preference.weight_bps.max(weight_bps);
            }
            "occupation" | "career" | "job" => {
                if criterion.value.trim().is_empty() {
                    continue;
                }
                let preference = target
                    .occupation
                    .get_or_insert_with(TextPreference::default);
                if is_required {
                    preference
                        .required
                        .get_or_insert_with(|| criterion.value.trim().into());
                } else {
                    preference
                        .preferred
                        .get_or_insert_with(|| criterion.value.trim().into());
                }
                preference.weight_bps = preference.weight_bps.max(weight_bps);
            }
            "interest" | "hobby" | "pet_affinity" => {
                add_set(
                    &mut target.interests,
                    &criterion.value,
                    is_required,
                    weight_bps,
                );
            }
            "goal" | "relationship_goal" | "life_goal" => {
                add_set(&mut target.goals, &criterion.value, is_required, weight_bps);
            }
            "style" | "look" | "appearance_style" => {
                add_set(
                    &mut target.explicit_styles,
                    &criterion.value,
                    is_required,
                    weight_bps,
                );
            }
            _ => {}
        }
    }
}

fn pair_chart_evidence(
    report: &compatibility::CompatibilityReport,
) -> crate::domain::pair_preferences::PairEvidence {
    use crate::domain::pair_preferences::ChartEvidence;

    let bazi_contribution = report
        .rules
        .iter()
        .filter(|rule| {
            matches!(
                rule.domain,
                compatibility::RuleDomain::BaziDayMaster
                    | compatibility::RuleDomain::BaziBranchElements
                    | compatibility::RuleDomain::BaziBranchInteraction
            )
        })
        .map(|rule| rule.contribution)
        .sum::<f64>();
    let evidence = |contribution: f64, available: f64, coverage: f64| {
        (available > 0.0).then(|| ChartEvidence {
            score_bps: ((50.0 + 50.0 * contribution / available).clamp(0.0, 100.0) * 100.0).round()
                as u16,
            coverage_bps: (coverage.clamp(0.0, 100.0) * 100.0).round() as u16,
        })
    };
    crate::domain::pair_preferences::PairEvidence {
        natal_synastry: evidence(
            report
                .rules
                .iter()
                .filter(|rule| rule.domain == compatibility::RuleDomain::WesternSynastry)
                .map(|rule| rule.contribution)
                .sum(),
            report.coverage.western_synastry.available_weight,
            report.coverage.western_synastry.percent,
        ),
        bazi: evidence(
            bazi_contribution,
            report.coverage.bazi.available_weight,
            report.coverage.bazi.percent,
        ),
    }
}

fn compatibility_summary(report: &compatibility::CompatibilityReport) -> Value {
    let round_percent = |value: f64| (value * 100.0).round() / 100.0;
    let system_index = |domain: compatibility::RuleDomain, available: f64| {
        if available <= 0.0 {
            return None;
        }
        let contribution = report
            .rules
            .iter()
            .filter(|rule| rule.domain == domain)
            .map(|rule| rule.contribution)
            .sum::<f64>();
        Some(round_percent(
            (50.0 + 50.0 * contribution / available).clamp(0.0, 100.0),
        ))
    };
    let bazi_contribution = report
        .rules
        .iter()
        .filter(|rule| {
            matches!(
                rule.domain,
                compatibility::RuleDomain::BaziDayMaster
                    | compatibility::RuleDomain::BaziBranchElements
                    | compatibility::RuleDomain::BaziBranchInteraction
            )
        })
        .map(|rule| rule.contribution)
        .sum::<f64>();
    let bazi = (report.coverage.bazi.available_weight > 0.0).then(|| {
        round_percent(
            (50.0 + 50.0 * bazi_contribution / report.coverage.bazi.available_weight)
                .clamp(0.0, 100.0),
        )
    });
    let strengths = report
        .rules
        .iter()
        .filter(|rule| rule.contribution > 0.0)
        .count();
    let conflicts = report
        .rules
        .iter()
        .filter(|rule| rule.contribution < 0.0)
        .count();
    json!({
        "percent": report.index.map(round_percent),
        "percent_scope": "western_bazi_only",
        "overall_three_system_percent": null,
        "overall_score_status": "unavailable_without_validated_matrix_pair_formula",
        "western_natal": {
            "percent": system_index(
                compatibility::RuleDomain::WesternSynastry,
                report.coverage.western_synastry.available_weight,
            ),
            "evidence_coverage_percent": round_percent(report.coverage.western_synastry.percent),
        },
        "bazi": {
            "percent": bazi,
            "evidence_coverage_percent": round_percent(report.coverage.bazi.percent),
        },
        "matrix": {
            "percent": null,
            "evidence_coverage_percent": 0.0,
            "scoring_coverage_percent": 0.0,
            "scoring_status": "unavailable_without_validated_pair_formula",
        },
        "evidence_coverage_percent": round_percent(report.coverage.overall.percent),
        "western_bazi_evidence_completeness_percent": round_percent(report.coverage.overall.percent),
        "confidence": {
            "calibrated": false,
            "basis": "available chart evidence coverage only",
        },
        "strengths": {"evidence_count": strengths},
        "conflicts": {"evidence_count": conflicts},
        "evidence": {
            "rule_count": report.rules.len(),
            "unknown_count": report.unknowns.len(),
            "counterpart_details_disclosed": false,
        },
        "unknown_evidence_count": report.unknowns.len(),
        "missing_data": {"unknown_fact_count": report.unknowns.len()},
        "algorithm_version": compatibility::COMPATIBILITY_ALGORITHM_VERSION,
        "interpretation_version": compatibility::COMPATIBILITY_INTERPRETATION_VERSION,
        "chart_calculation_versions": report.schools.iter().map(|school| {
            json!({"chart_system":school.chart_system,"version":school.calculation_version})
        }).collect::<Vec<_>>(),
        "interpretation": report.method.interpretation,
    })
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
    strip_chart(&mut persona);
    persona.partner_preferences = partner_preferences(service, self_prompt, &spec).await?;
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
    fn location_and_occupation_preferences_do_not_use_unconsented_extracted_facts() {
        use crate::domain::pair_preferences::{score_pair, PairEvidence};
        use crate::domain::persona::{Criterion, PartnerPreferences};

        let preference = |attribute: &str, value: &str, kind: &str| Criterion {
            attribute: attribute.into(),
            value: value.into(),
            kind: kind.into(),
            weight: 1.0,
            ..Default::default()
        };
        let requester = Persona {
            self_profile: SelfProfile {
                country: Some("LLM-extracted guess".into()),
                occupation: Some("LLM-extracted guess".into()),
                ..Default::default()
            },
            partner_preferences: PartnerPreferences {
                criteria: vec![
                    preference("location", "Japan", "hard"),
                    preference("occupation", "Architect", "soft"),
                ],
                ..Default::default()
            },
            ..Default::default()
        };
        let candidate = Persona {
            self_profile: SelfProfile {
                country: Some("Japan".into()),
                occupation: Some("Architect".into()),
                ..Default::default()
            },
            partner_preferences: PartnerPreferences {
                criteria: vec![
                    preference("country", "Thailand", "soft"),
                    preference("job", "Designer", "hard"),
                ],
                ..Default::default()
            },
            ..Default::default()
        };
        let empty_spec = MatchSpec::parse("").unwrap();
        let (requester_preferences, candidate_preferences) =
            pair_preferences_for(&requester, Some(&candidate), &empty_spec, None, false);
        assert!(has_pair_preferences(&requester_preferences));
        assert!(has_pair_preferences(&candidate_preferences));
        let requester_profile = pair_match_profile(&requester, None, None, &requester_preferences);
        let candidate_profile = pair_match_profile(&candidate, None, None, &candidate_preferences);
        assert_eq!(requester_profile.country, None);
        assert_eq!(requester_profile.occupation, None);
        assert_eq!(candidate_profile.country, None);
        assert_eq!(candidate_profile.occupation, None);

        let (unknown_requester_preferences, unknown_candidate_preferences) =
            pair_preferences_for(&requester, Some(&candidate), &empty_spec, None, false);
        let unknown_requester =
            pair_match_profile(&requester, None, None, &unknown_requester_preferences);
        let extracted_only_candidate = Persona {
            self_profile: SelfProfile {
                country: Some("Japan".into()),
                occupation: Some("Architect".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let unknown_candidate_profile = pair_match_profile(
            &extracted_only_candidate,
            None,
            None,
            &unknown_candidate_preferences,
        );
        let unknown_pair = score_pair(
            &unknown_requester,
            &unknown_candidate_profile,
            &PairEvidence::default(),
        )
        .unwrap();
        assert!(!unknown_pair.eligible);
        assert!(has_unknown_hard_failure(&unknown_pair));
        assert!(unknown_pair
            .a_to_b
            .hard_failures
            .contains(&crate::domain::pair_preferences::Criterion::Country));
        assert!(unknown_pair
            .b_to_a
            .hard_failures
            .contains(&crate::domain::pair_preferences::Criterion::Occupation));
    }

    #[test]
    fn soft_income_range_scores_known_values_and_keeps_missing_coverage_unknown() {
        use crate::domain::pair_preferences::{score_pair, MatchPreferences, PairEvidence};
        use crate::domain::persona::{Criterion, PartnerPreferences};

        let requester = Persona {
            partner_preferences: PartnerPreferences {
                criteria: vec![Criterion {
                    attribute: "monthly_income".into(),
                    kind: "soft".into(),
                    min: Some(50_000.0),
                    max: Some(80_000.0),
                    weight: 0.7,
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        };
        let empty_spec = MatchSpec::parse("").unwrap();
        let (preferences, _) = pair_preferences_for(&requester, None, &empty_spec, None, false);
        let income_preference = preferences.income.as_ref().unwrap();
        assert_eq!(income_preference.min_monthly_thb, Some(50_000));
        assert_eq!(income_preference.max_monthly_thb, Some(80_000));
        assert_eq!(income_preference.weight_bps, 7_000);
        assert!(!income_preference.required);

        let requester_profile = pair_match_profile(&requester, None, None, &preferences);
        let candidate_facts = MatchFacts {
            monthly_thb: Some(65_000),
            ..Default::default()
        };
        let candidate_profile = pair_match_profile(
            &Persona::default(),
            Some(&candidate_facts),
            None,
            &MatchPreferences::default(),
        );
        let matched = score_pair(
            &requester_profile,
            &candidate_profile,
            &PairEvidence::default(),
        )
        .unwrap();
        assert!(matched.eligible);
        let income_score = matched
            .a_to_b
            .dimensions
            .iter()
            .find(|dimension| {
                dimension.criterion == crate::domain::pair_preferences::Criterion::Income
            })
            .unwrap();
        assert_eq!(income_score.score_bps, 10_000);
        assert_eq!(income_score.coverage_bps, 10_000);
        assert_eq!(income_score.hard_passed, None);

        let missing_candidate = pair_match_profile(
            &Persona::default(),
            Some(&MatchFacts::default()),
            None,
            &MatchPreferences::default(),
        );
        let missing = score_pair(
            &requester_profile,
            &missing_candidate,
            &PairEvidence::default(),
        )
        .unwrap();
        assert!(missing.eligible);
        let income_score = missing
            .a_to_b
            .dimensions
            .iter()
            .find(|dimension| {
                dimension.criterion == crate::domain::pair_preferences::Criterion::Income
            })
            .unwrap();
        assert_eq!(income_score.coverage_bps, 0);
        assert_eq!(income_score.hard_passed, None);
        assert!(!has_unknown_hard_failure(&missing));
    }

    #[test]
    fn matching_mbti_requires_owner_consent_and_uses_the_canonical_type() {
        let mut persona = Persona {
            self_profile: SelfProfile {
                mbti: Some("ENFP".into()),
                traits: vec![crate::domain::persona::EvidenceTrait {
                    attribute: "mbti".into(),
                    value: "ENFP".into(),
                    ..Default::default()
                }],
                discovered_attributes: vec![crate::domain::persona::DiscoveredAttribute {
                    dimension: "personality".into(),
                    label: "MBTI type".into(),
                    value: "ENFP".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        };
        apply_matching_mbti(
            &mut persona,
            Some(&json!({"mbti_type":"INFJ","mbti_matching_consent":false})),
        )
        .unwrap();
        assert!(persona.self_profile.mbti.is_none());
        assert!(persona.self_profile.traits.is_empty());
        assert!(persona.self_profile.discovered_attributes.is_empty());

        apply_matching_mbti(
            &mut persona,
            Some(&json!({"mbti_type":"INFJ","mbti_matching_consent":true})),
        )
        .unwrap();
        assert_eq!(persona.self_profile.mbti.as_deref(), Some("INFJ"));
    }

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
