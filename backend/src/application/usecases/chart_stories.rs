use super::super::{
    ports::Repository,
    services::{support::user, AppResult, Services},
};
use crate::domain::{
    chart_generation::ChartRevision,
    chart_stories::{
        cache_key, calculated_fallback_from_evidence, parse_and_validate, required_topics,
        ChartStories, ChartStoriesContext, ChartStoryMode, ChartStoryProviderFailure,
        ChartStoryProviderFailureKind, ChartStoryProviderInput, STORIES_PROMPT_VERSION,
    },
    error::{AppError, ErrorKind},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, LazyLock, Mutex, Weak},
    time::{Duration, Instant},
};
use tokio::sync::Mutex as AsyncMutex;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerateChartStoriesInput {
    pub mode: ChartStoryMode,
    pub system: String,
    pub chart_revision_ids: Vec<String>,
    #[serde(default = "default_locale")]
    pub locale: String,
}

fn default_locale() -> String {
    "th".into()
}

struct PreparedStory {
    system: String,
    revision_ids: Vec<String>,
    charts: Vec<ChartRevision>,
    provider_evidence: Value,
    fact_keys: HashSet<String>,
    rule_ids: HashSet<String>,
    values: BTreeMap<String, Value>,
    fact_rules: BTreeMap<String, String>,
    required_topics: Vec<String>,
    sensitive_values: Vec<String>,
    consent_generation: String,
    owner_details_generation: String,
    rule_weight_version: Option<String>,
    external_provider_consent: bool,
    pair_participants: Vec<String>,
    pair_revision_owners: Vec<(String, String)>,
    pair_evidence_generation: Option<String>,
    participant_details_generation: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
struct StoryGenerationMetrics {
    latency_ms: u128,
    provider_usage: Option<crate::domain::chart_stories::ChartStoryTokenUsage>,
    estimated_cost_usd: Option<f64>,
    provider_failure: Option<ChartStoryProviderFailure>,
}

static STORY_LOCKS: LazyLock<Mutex<HashMap<String, Weak<AsyncMutex<()>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

async fn story_lock(key: &str) -> Arc<AsyncMutex<()>> {
    let mut locks = STORY_LOCKS.lock().expect("chart-story lock map poisoned");
    locks.retain(|_, lock| lock.strong_count() > 0);
    if let Some(lock) = locks.get(key).and_then(Weak::upgrade) {
        return lock;
    }
    let lock = Arc::new(AsyncMutex::new(()));
    locks.insert(key.to_owned(), Arc::downgrade(&lock));
    lock
}

pub async fn generate(
    service: &Services,
    token: Option<&str>,
    input: GenerateChartStoriesInput,
) -> AppResult {
    if !matches!(input.locale.as_str(), "th" | "en") {
        return Err(AppError(
            ErrorKind::Invalid,
            "Chart story locale must be th or en".into(),
        ));
    }
    if input.chart_revision_ids.is_empty()
        || input.chart_revision_ids.len() > 4
        || input
            .chart_revision_ids
            .iter()
            .collect::<HashSet<_>>()
            .len()
            != input.chart_revision_ids.len()
    {
        return Err(AppError(
            ErrorKind::Invalid,
            "Provide one to four distinct chart revision IDs".into(),
        ));
    }
    match input.mode {
        ChartStoryMode::Personal if input.chart_revision_ids.len() != 1 => {
            return Err(AppError(
                ErrorKind::Invalid,
                "Personal stories require exactly one chart revision".into(),
            ))
        }
        ChartStoryMode::Synthesis if input.chart_revision_ids.len() < 2 => {
            return Err(AppError(
                ErrorKind::Invalid,
                "Synthesis requires at least two revisions from one system".into(),
            ))
        }
        ChartStoryMode::Pair if input.chart_revision_ids.len() != 2 => {
            return Err(AppError(
                ErrorKind::Invalid,
                "Pair stories require two chart revision IDs".into(),
            ))
        }
        _ => {}
    }
    let owner = user(service.repository.as_ref(), token).await?;
    let details = service
        .repository
        .get("profile_details", &owner)
        .await?
        .ok_or_else(|| AppError(ErrorKind::NotFound, "Profile details are required".into()))?;
    if input.mode != ChartStoryMode::Pair && details["astrology_consent"].as_bool() != Some(true) {
        return Err(AppError(
            ErrorKind::Forbidden,
            "Chart consent is required before generating stories".into(),
        ));
    }

    let prepared = if input.mode == ChartStoryMode::Pair {
        prepare_pair_story(service.repository.as_ref(), &owner, &details, &input).await?
    } else {
        prepare_chart_story(service.repository.as_ref(), &owner, &details, &input).await?
    };
    let model = service
        .chart_stories
        .as_ref()
        .map(|provider| provider.model_id())
        .unwrap_or_else(|| "unconfigured".into());
    let key = cache_key(
        &owner,
        &prepared.revision_ids,
        &prepared.system,
        &input.locale,
        STORIES_PROMPT_VERSION,
        &model,
        &prepared.consent_generation,
        prepared.rule_weight_version.as_deref(),
    );
    let lock = story_lock(&key).await;
    let _guard = lock.lock().await;
    let context = ChartStoriesContext {
        mode: input.mode,
        system: &prepared.system,
        fact_keys: &prepared.fact_keys,
        rule_ids: &prepared.rule_ids,
        required_topics: &prepared.required_topics,
        sensitive_values: &prepared.sensitive_values,
    };

    let cache_kind = if input.mode == ChartStoryMode::Pair {
        "chart_story_pair"
    } else {
        "chart_story"
    };
    for record in service.repository.list(cache_kind, Some(&owner)).await? {
        if record["cache_key"].as_str() != Some(&key) {
            continue;
        }
        if let Ok(stories) = serde_json::from_value::<ChartStories>(record["story"].clone()) {
            if crate::domain::chart_stories::validate(&stories, &context).is_ok() {
                ensure_current(service.repository.as_ref(), &owner, &prepared, &input).await?;
                return Ok(json!({
                    "status":"cached",
                    "story":stories,
                    "cache_key":key,
                    "generation_metrics":record["generation_metrics"]
                }));
            }
        }
    }

    let (stories, fallback_reason, metrics) = if prepared.external_provider_consent {
        let request = ChartStoryProviderInput {
            mode: input.mode,
            system: prepared.system.clone(),
            locale: input.locale.clone(),
            required_topics: prepared.required_topics.clone(),
            evidence: prepared.provider_evidence.clone(),
        };
        interpret_with_fallback(
            service.chart_stories.as_deref(),
            request,
            &context,
            fallback(&input, &prepared),
            service
                .chart_stories
                .as_deref()
                .map(|provider| provider.request_timeout() + Duration::from_secs(3))
                .unwrap_or(Duration::from_secs(28)),
        )
        .await
    } else {
        (
            fallback(&input, &prepared),
            Some("external_provider_consent_missing"),
            None,
        )
    };
    ensure_current(service.repository.as_ref(), &owner, &prepared, &input).await?;
    if fallback_reason.is_none() {
        let topic_tags: Vec<String> = stories
            .chapters
            .iter()
            .map(|chapter| chapter.topic.clone())
            .collect();
        if input.mode == ChartStoryMode::Pair {
            for participant in &prepared.pair_participants {
                let participant_key = cache_key(
                    participant,
                    &prepared.revision_ids,
                    &prepared.system,
                    &input.locale,
                    STORIES_PROMPT_VERSION,
                    &model,
                    &prepared.consent_generation,
                    prepared.rule_weight_version.as_deref(),
                );
                let value = json!({
                    "cache_key": participant_key,
                    "mode": input.mode,
                    "system": prepared.system,
                    "revision_ids": prepared.revision_ids,
                    "consent_generation": prepared.consent_generation,
                    "topic_tags": topic_tags,
                    "generation_metrics": metrics,
                    "story": stories
                });
                service
                    .repository
                    .put("chart_story_pair", &participant_key, participant, "", value)
                    .await?;
            }
        } else {
            let value = json!({
                "cache_key": key,
                "mode": input.mode,
                "system": prepared.system,
                "revision_ids": prepared.revision_ids,
                "consent_generation": prepared.consent_generation,
                "topic_tags": topic_tags,
                "generation_metrics": metrics,
                "story": stories
            });
            service
                .repository
                .put("chart_story", &key, &owner, "", value)
                .await?;
        }
        return Ok(json!({
            "status":"generated",
            "story":stories,
            "cache_key":key,
            "generation_metrics":metrics
        }));
    }
    Ok(json!({
        "status":"calculated_fallback",
        "reason":fallback_reason.unwrap_or("provider_unavailable"),
        "story":stories,
        "cache_key":key,
        "generation_metrics":metrics
    }))
}

async fn interpret_with_fallback(
    provider: Option<&dyn crate::application::ports::ChartStoryInterpreter>,
    request: ChartStoryProviderInput,
    context: &ChartStoriesContext<'_>,
    fallback: ChartStories,
    timeout: Duration,
) -> (
    ChartStories,
    Option<&'static str>,
    Option<StoryGenerationMetrics>,
) {
    let Some(provider) = provider else {
        return (fallback, Some("provider_unconfigured"), None);
    };
    let started = Instant::now();
    match tokio::time::timeout(timeout, provider.interpret(request)).await {
        Ok(Ok(response)) => {
            let metrics = StoryGenerationMetrics {
                latency_ms: started.elapsed().as_millis(),
                provider_usage: response.usage.clone(),
                estimated_cost_usd: None,
                provider_failure: None,
            };
            match parse_and_validate(&response.content, context) {
                Ok(stories) => (stories, None, Some(metrics)),
                Err(_) => {
                    tracing::warn!(
                        system = %context.system,
                        failure_kind = "story_validation",
                        "Chart story response failed strict validation"
                    );
                    let metrics = StoryGenerationMetrics {
                        provider_failure: Some(ChartStoryProviderFailure::new(
                            ChartStoryProviderFailureKind::StoryValidation,
                        )),
                        ..metrics
                    };
                    (fallback, Some("invalid_stories_v1"), Some(metrics))
                }
            }
        }
        Ok(Err(error)) => {
            tracing::warn!(
                system = %context.system,
                failure_kind = error.failure.kind.as_str(),
                status_code = error.failure.status_code,
                "Chart story provider failed; using calculated fallback"
            );
            (
                fallback,
                Some("provider_error"),
                Some(StoryGenerationMetrics {
                    latency_ms: started.elapsed().as_millis(),
                    provider_usage: None,
                    estimated_cost_usd: None,
                    provider_failure: Some(error.failure),
                }),
            )
        }
        Err(_) => {
            tracing::warn!(
                system = %context.system,
                failure_kind = "timeout",
                "Chart story provider timed out; using calculated fallback"
            );
            (
                fallback,
                Some("timeout"),
                Some(StoryGenerationMetrics {
                    latency_ms: started.elapsed().as_millis(),
                    provider_usage: None,
                    estimated_cost_usd: None,
                    provider_failure: Some(ChartStoryProviderFailure::new(
                        ChartStoryProviderFailureKind::Timeout,
                    )),
                }),
            )
        }
    }
}

fn fallback(input: &GenerateChartStoriesInput, prepared: &PreparedStory) -> ChartStories {
    calculated_fallback_from_evidence(
        input.mode,
        &prepared.system,
        &prepared.required_topics,
        &prepared.fact_keys,
        &prepared.rule_ids,
        &prepared.values,
        &prepared.fact_rules,
        &input.locale,
    )
}

async fn prepare_chart_story(
    repo: &dyn Repository,
    owner: &str,
    details: &Value,
    input: &GenerateChartStoriesInput,
) -> Result<PreparedStory, AppError> {
    let revisions = repo.list("birth_chart_revision", Some(owner)).await?;
    let mut charts = Vec::with_capacity(input.chart_revision_ids.len());
    for id in &input.chart_revision_ids {
        let record = revisions
            .iter()
            .find(|record| chart_revision_ref(record).as_deref() == Some(id.as_str()))
            .ok_or_else(|| AppError(ErrorKind::NotFound, "Chart revision not found".into()))?;
        let chart: ChartRevision = serde_json::from_value(record.clone()).map_err(|_| {
            AppError(
                ErrorKind::Internal,
                "Stored chart revision is invalid".into(),
            )
        })?;
        if chart.system != input.system
            || chart.consent["astrology_consent"].as_bool() != Some(true)
        {
            return Err(AppError(
                ErrorKind::Forbidden,
                "Chart system or consent does not match the request".into(),
            ));
        }
        charts.push(chart);
    }
    let external_provider_consent =
        details["chart_story_external_provider_consent"].as_bool() == Some(true);
    let sensitive_values = sensitive_values(details, &repo.get("profile", owner).await?);
    prepared_from_charts(
        input.mode,
        &input.system,
        charts,
        sensitive_values,
        fingerprint(details),
        fingerprint(details),
        external_provider_consent,
    )
}

fn prepared_from_charts(
    mode: ChartStoryMode,
    system: &str,
    charts: Vec<ChartRevision>,
    sensitive_values: Vec<String>,
    consent_generation: String,
    owner_details_generation: String,
    external_provider_consent: bool,
) -> Result<PreparedStory, AppError> {
    let mut fact_keys = HashSet::new();
    let mut rule_ids = HashSet::new();
    let mut values = BTreeMap::new();
    let mut fact_rules = BTreeMap::new();
    for chart in &charts {
        for fact in &chart.facts {
            if let Some(value) = fact.value.as_ref().filter(|value| !value.is_null()) {
                fact_keys.insert(fact.key.clone());
                values.insert(fact.key.clone(), value.clone());
            }
        }
        for fact in &chart.derived {
            if let Some(value) = fact.value.as_ref().filter(|value| !value.is_null()) {
                fact_keys.insert(fact.key.clone());
                values.insert(fact.key.clone(), value.clone());
                rule_ids.insert(fact.rule_id.clone());
                fact_rules.insert(fact.key.clone(), fact.rule_id.clone());
            }
        }
    }
    let required_topics =
        required_topics(mode, system, &fact_keys.iter().cloned().collect::<Vec<_>>());
    if required_topics.is_empty() {
        return Err(AppError(
            ErrorKind::Invalid,
            "Unsupported chart story mode and system".into(),
        ));
    }
    let provider_evidence = json!({
        "system": system,
        "revisions": charts.iter().map(|chart| json!({
            "revision": chart.revision,
            "calculation_version": chart.calculation_version,
            "facts": chart.facts.iter().filter(|fact| fact.value.is_some()).map(|fact| json!({
                "key": fact.key,
                "type": fact.fact_type,
                "value": fact.value,
                "status": fact.status,
                "unit": fact.unit,
                "reason": fact.reason
            })).collect::<Vec<_>>(),
            "derived": chart.derived.iter().filter(|fact| fact.value.is_some()).map(|fact| json!({
                "key": fact.key,
                "type": fact.fact_type,
                "value": fact.value,
                "status": fact.status,
                "rule_id": fact.rule_id,
                "reason": fact.reason
            })).collect::<Vec<_>>(),
            "uncertainties": chart.uncertainties
        })).collect::<Vec<_>>(),
        "required_topics": required_topics
    });
    Ok(PreparedStory {
        system: system.into(),
        revision_ids: charts.iter().map(chart_revision_ref_chart).collect(),
        charts,
        provider_evidence,
        fact_keys,
        rule_ids,
        values,
        fact_rules,
        required_topics,
        sensitive_values,
        consent_generation,
        owner_details_generation,
        rule_weight_version: None,
        external_provider_consent,
        pair_participants: Vec::new(),
        pair_revision_owners: Vec::new(),
        pair_evidence_generation: None,
        participant_details_generation: None,
    })
}

fn chart_revision_ref(chart: &Value) -> Option<String> {
    Some(format!(
        "{}:{}",
        chart["chart_id"].as_str()?,
        chart["revision"].as_u64()?
    ))
}

fn chart_revision_ref_chart(chart: &ChartRevision) -> String {
    format!("{}:{}", chart.chart_id, chart.revision)
}

fn normalized_pair_revision_refs(
    record: &Value,
    participant_charts: &HashMap<String, Vec<Value>>,
) -> Vec<String> {
    let recorded: Vec<String> = record["chart_revision_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let participants: Vec<String> = record["participant_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    recorded
        .iter()
        .enumerate()
        .filter_map(|(index, recorded_id)| {
            participants
                .get(index)
                .and_then(|participant| participant_charts.get(participant))
                .and_then(|charts| {
                    charts.iter().find_map(|chart| {
                        if chart["chart_id"].as_str() == Some(recorded_id.as_str()) {
                            chart_revision_ref(chart)
                        } else {
                            let revision_ref = chart_revision_ref(chart);
                            (revision_ref.as_deref() == Some(recorded_id.as_str()))
                                .then_some(recorded_id.clone())
                        }
                    })
                })
        })
        .collect()
}

async fn prepare_pair_story(
    repo: &dyn Repository,
    owner: &str,
    details: &Value,
    input: &GenerateChartStoriesInput,
) -> Result<PreparedStory, AppError> {
    if input.system != "pair" {
        return Err(AppError(
            ErrorKind::Invalid,
            "Pair stories use system `pair`".into(),
        ));
    }
    let mut requested_ids = input.chart_revision_ids.clone();
    requested_ids.sort();
    let records = repo.list("pair_evidence", Some(owner)).await?;
    let mut selected_record: Option<&Value> = None;
    let mut selected_record_refs: Vec<String> = Vec::new();
    for record in &records {
        let participants: Vec<String> = record["participant_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        if participants.len() != 2 || !participants.iter().any(|participant| participant == owner) {
            continue;
        }
        let participant_charts = repo
            .list_by_owners("birth_chart_revision", &participants)
            .await?;
        let mut refs = normalized_pair_revision_refs(record, &participant_charts);
        refs.sort();
        if refs == requested_ids {
            selected_record = Some(record);
            selected_record_refs = refs;
            break;
        }
    }
    let record = selected_record.ok_or_else(|| {
        AppError(
            ErrorKind::NotFound,
            "Server-prepared pair evidence was not found".into(),
        )
    })?;
    let participants: Vec<String> = record["participant_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let recorded_revision_ids: Vec<String> = record["chart_revision_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    if participants.len() != 2
        || participants.iter().collect::<HashSet<_>>().len() != 2
        || recorded_revision_ids.len() != 2
        || !participants.iter().any(|participant| participant == owner)
    {
        return Err(AppError(
            ErrorKind::Forbidden,
            "Pair evidence is not available to this owner".into(),
        ));
    }
    let participant_charts = repo
        .list_by_owners("birth_chart_revision", &participants)
        .await?;
    for (participant, revision_id) in participants.iter().zip(&recorded_revision_ids) {
        if !participant_charts
            .get(participant)
            .into_iter()
            .flatten()
            .any(|chart| {
                let chart_ref = chart_revision_ref(chart);
                chart_ref.as_deref() == Some(revision_id.as_str())
                    || chart["chart_id"].as_str() == Some(revision_id.as_str())
            })
        {
            return Err(AppError(
                ErrorKind::Conflict,
                "Pair evidence references a missing chart revision".into(),
            ));
        }
    }
    let participant_details = repo.get_many("profile_details", &participants).await?;
    let mut consent_data = Vec::new();
    let mut sensitive = Vec::new();
    let mut provider_consent = true;
    for participant in &participants {
        let participant_details = participant_details.get(participant).ok_or_else(|| {
            AppError(
                ErrorKind::Conflict,
                "Pair participant consent is unavailable".into(),
            )
        })?;
        if participant_details["birth_chart_matching_consent"].as_bool() != Some(true) {
            return Err(AppError(
                ErrorKind::Forbidden,
                "Both participants must retain matching consent".into(),
            ));
        }
        provider_consent &=
            participant_details["chart_story_external_provider_consent"].as_bool() == Some(true);
        consent_data.push(json!({"owner":participant,"details":participant_details}));
        sensitive.extend(sensitive_values(
            participant_details,
            &repo.get("profile", participant).await?,
        ));
    }
    let evidence = record["pair_evidence"].clone();
    let mut fact_keys = HashSet::new();
    let mut rule_ids = HashSet::new();
    let mut values = BTreeMap::new();
    let mut fact_rules = BTreeMap::new();
    let mut safe_facts = Vec::new();
    for fact in evidence["facts"].as_array().into_iter().flatten() {
        if let (Some(key), Some(value)) = (fact["key"].as_str(), fact.get("value")) {
            if key.starts_with("pair.") && !value.is_null() {
                if value.to_string().chars().count() > 256
                    || contains_sensitive_value(value, &sensitive)
                {
                    return Err(AppError(
                        ErrorKind::Conflict,
                        "Pair evidence contains private or overlong fact data".into(),
                    ));
                }
                fact_keys.insert(key.to_owned());
                values.insert(key.to_owned(), value.clone());
                let rule = fact["rule_id"].as_str().map(str::to_owned);
                if let Some(rule) = rule.as_ref() {
                    fact_rules.insert(key.to_owned(), rule.clone());
                }
                safe_facts.push(json!({
                    "key": key,
                    "value": value,
                    "rule_id": rule
                }));
            }
        }
    }
    let mut safe_rule_catalog = Vec::new();
    for rule in evidence["rule_catalog"].as_array().into_iter().flatten() {
        if let Some(rule) = rule.as_str().or_else(|| rule["id"].as_str()) {
            rule_ids.insert(rule.to_owned());
            safe_rule_catalog.push(rule.to_owned());
        }
    }
    for rule in fact_rules.values() {
        if !rule_ids.contains(rule) {
            return Err(AppError(
                ErrorKind::Conflict,
                "Pair evidence references a rule absent from its catalog".into(),
            ));
        }
    }
    let required_topics = required_topics(
        input.mode,
        "pair",
        &fact_keys.iter().cloned().collect::<Vec<_>>(),
    );
    let provider_evidence = json!({
        "pair_evidence": {
            "facts": safe_facts,
            "rule_catalog": safe_rule_catalog,
            "coverage": {
                "fact_count": fact_keys.len(),
                "validated_rule_count": rule_ids.len()
            }
        },
        "required_topics": required_topics
    });
    consent_data.sort_by_key(|value| value["owner"].as_str().unwrap_or_default().to_owned());
    let consent_generation = fingerprint(&json!({
        "participants": consent_data,
        "pair_evidence": fingerprint(record)
    }));
    Ok(PreparedStory {
        system: "pair".into(),
        revision_ids: selected_record_refs,
        charts: Vec::new(),
        provider_evidence,
        fact_keys,
        rule_ids,
        values,
        fact_rules,
        required_topics,
        sensitive_values: sensitive,
        consent_generation,
        owner_details_generation: fingerprint(details),
        rule_weight_version: record["rule_weight_version"].as_str().map(str::to_owned),
        external_provider_consent: provider_consent
            && details["chart_story_external_provider_consent"].as_bool() == Some(true),
        pair_participants: participants.clone(),
        pair_evidence_generation: Some(fingerprint(record)),
        participant_details_generation: Some(fingerprint(&json!(consent_data))),
        pair_revision_owners: participants
            .iter()
            .cloned()
            .zip(recorded_revision_ids)
            .collect(),
    })
}

async fn ensure_current(
    repo: &dyn Repository,
    owner: &str,
    prepared: &PreparedStory,
    input: &GenerateChartStoriesInput,
) -> Result<(), AppError> {
    let details = repo.get("profile_details", owner).await?.ok_or_else(|| {
        AppError(
            ErrorKind::Conflict,
            "Chart consent changed during generation".into(),
        )
    })?;
    if fingerprint(&details) != prepared.owner_details_generation {
        return Err(AppError(
            ErrorKind::Conflict,
            "Chart consent or source data changed during story generation".into(),
        ));
    }
    if input.mode == ChartStoryMode::Pair {
        let participant_details = repo
            .get_many("profile_details", &prepared.pair_participants)
            .await?;
        let mut consent_data: Vec<Value> = prepared
            .pair_participants
            .iter()
            .map(|participant| {
                participant_details
                    .get(participant)
                    .map(|details| json!({"owner":participant,"details":details}))
                    .ok_or_else(|| {
                        AppError(
                            ErrorKind::Conflict,
                            "Pair participant consent changed during generation".into(),
                        )
                    })
            })
            .collect::<Result<_, _>>()?;
        consent_data.sort_by_key(|value| value["owner"].as_str().unwrap_or_default().to_owned());
        if Some(fingerprint(&json!(consent_data))) != prepared.participant_details_generation {
            return Err(AppError(
                ErrorKind::Conflict,
                "Pair participant consent changed during story generation".into(),
            ));
        }
        let participant_charts = repo
            .list_by_owners("birth_chart_revision", &prepared.pair_participants)
            .await?;
        let current_pair_records = repo.list("pair_evidence", Some(owner)).await?;
        let pair_is_current = current_pair_records.iter().any(|record| {
            let mut ids = normalized_pair_revision_refs(record, &participant_charts);
            ids.sort();
            ids == prepared.revision_ids
                && Some(fingerprint(record)) == prepared.pair_evidence_generation
        });
        if !pair_is_current {
            return Err(AppError(
                ErrorKind::Conflict,
                "Pair evidence changed during story generation".into(),
            ));
        }
        if prepared
            .pair_revision_owners
            .iter()
            .any(|(participant, revision)| {
                !participant_charts
                    .get(participant)
                    .into_iter()
                    .flatten()
                    .any(|chart| chart_revision_ref(chart).as_deref() == Some(revision.as_str()))
            })
        {
            return Err(AppError(
                ErrorKind::Conflict,
                "A pair chart revision changed during story generation".into(),
            ));
        }
    }
    let current_ids: HashSet<String> = if input.mode == ChartStoryMode::Pair {
        let participant_charts = repo
            .list_by_owners("birth_chart_revision", &prepared.pair_participants)
            .await?;
        repo.list("pair_evidence", Some(owner))
            .await?
            .iter()
            .flat_map(|record| normalized_pair_revision_refs(record, &participant_charts))
            .collect()
    } else {
        repo.list("birth_chart_revision", Some(owner))
            .await?
            .iter()
            .filter_map(chart_revision_ref)
            .collect()
    };
    if prepared
        .revision_ids
        .iter()
        .any(|revision| !current_ids.contains(revision))
    {
        return Err(AppError(
            ErrorKind::Conflict,
            "Chart revision changed during story generation".into(),
        ));
    }
    Ok(())
}

fn fingerprint(value: &Value) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(value).unwrap_or_default())
    )
}

fn sensitive_values(details: &Value, profile: &Option<Value>) -> Vec<String> {
    let mut values = Vec::new();
    collect_sensitive(details, &mut values);
    if let Some(profile) = profile {
        collect_sensitive(profile, &mut values);
    }
    values.sort();
    values.dedup();
    values
}

fn collect_sensitive(value: &Value, output: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let sensitive_key = [
                    "birth_date",
                    "birth_time",
                    "birth_place",
                    "salary",
                    "income",
                    "financial",
                    "preference",
                    "city",
                    "country",
                    "address",
                    "phone",
                    "name",
                ]
                .iter()
                .any(|needle| key.to_lowercase().contains(needle));
                if sensitive_key {
                    collect_strings(value, output);
                } else if value.is_object() || value.is_array() {
                    collect_sensitive(value, output);
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                collect_sensitive(value, output);
            }
        }
        _ => {}
    }
}

fn collect_strings(value: &Value, output: &mut Vec<String>) {
    match value {
        Value::String(text) if text.chars().count() >= 3 => output.push(text.clone()),
        Value::Number(number) => output.push(number.to_string()),
        Value::Array(values) => values
            .iter()
            .for_each(|value| collect_strings(value, output)),
        Value::Object(values) => values
            .values()
            .for_each(|value| collect_strings(value, output)),
        _ => {}
    }
}

fn contains_sensitive_value(value: &Value, sensitive_values: &[String]) -> bool {
    let normalized = value.to_string().to_lowercase();
    sensitive_values
        .iter()
        .filter(|sensitive| sensitive.trim().chars().count() >= 3)
        .any(|sensitive| normalized.contains(&sensitive.trim().to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        application::ports::ChartStoryInterpreter,
        domain::chart_stories::{
            ChartStoryProviderError, ChartStoryProviderFailureKind, ChartStoryProviderResponse,
        },
    };

    struct MockInterpreter {
        response: String,
        delay: Duration,
        usage: Option<crate::domain::chart_stories::ChartStoryTokenUsage>,
    }

    #[async_trait::async_trait]
    impl ChartStoryInterpreter for MockInterpreter {
        fn model_id(&self) -> String {
            "mock-v1".into()
        }

        async fn interpret(
            &self,
            _input: ChartStoryProviderInput,
        ) -> Result<ChartStoryProviderResponse, ChartStoryProviderError> {
            tokio::time::sleep(self.delay).await;
            Ok(ChartStoryProviderResponse {
                content: self.response.clone(),
                usage: self.usage.clone(),
            })
        }
    }

    fn context<'a>(
        facts: &'a HashSet<String>,
        rules: &'a HashSet<String>,
        required: &'a [String],
    ) -> ChartStoriesContext<'a> {
        ChartStoriesContext {
            mode: ChartStoryMode::Personal,
            system: "western.natal",
            fact_keys: facts,
            rule_ids: rules,
            required_topics: required,
            sensitive_values: &[],
        }
    }

    fn response(fact: &str, rule: &str) -> String {
        json!({
            "schema_version": "stories.v1",
            "mode": "personal",
            "system": "western.natal",
            "personality": ["A reflective theme grounded in the supplied Sun fact."],
            "strengths": ["No strength claim is made beyond calculated evidence."],
            "weaknesses": ["No weakness claim is made beyond calculated evidence."],
            "emotional_patterns": ["No emotional pattern is inferred."],
            "relationship_patterns": ["No relationship pattern is inferred."],
            "love_language": ["Not determined by the supplied chart facts."],
            "ideal_partner": ["No specific partner is predicted."],
            "compatible_characteristics": ["No compatibility conclusion is available."],
            "relationship_challenges": ["No relationship challenge is inferred."],
            "career": ["No career outcome is predicted."],
            "financial_tendencies": ["No income or wealth outcome is predicted."],
            "life_lessons": ["No life lesson is inferred."],
            "karmic_patterns": ["No karmic pattern is inferred."],
            "compatibility_features": ["Pair compatibility is unavailable for a personal chart."],
            "supporting_chart_facts": ["western.sun.sign"],
            "story_cards": [{
                "topic": "sun_identity",
                "headline": "Calculated Sun",
                "text": "The calculated Sun sign is Leo.",
                "fact_keys": [fact],
                "rule_ids": [rule],
                "limitations": ["This is not a prediction."]
            }],
            "confidence": "moderate",
            "limitations": ["Only the supplied calculated Sun fact is interpreted."],
            "chapters": [{
                "topic": "sun_identity",
                "headline": "Calculated Sun",
                "card_text": "The calculated Sun sign is Leo.",
                "detail": ["The calculated value is Leo.", "No additional interpretation is inferred."],
                "strength": "No interpretation is inferred.",
                "tension": "No challenge is inferred.",
                "scenario": "Reflect on the recorded value.",
                "action": "Review the calculation convention.",
                "fact_keys": [fact],
                "rule_ids": [rule],
                "limitations": ["This is not a prediction."]
            }],
            "unknown_topics": []
        })
        .to_string()
    }

    fn fallback_story() -> ChartStories {
        let facts = HashSet::from(["western.sun.sign".to_owned()]);
        let rules = HashSet::from(["western.tropical_longitude_to_sign.v1".to_owned()]);
        let values = BTreeMap::from([("western.sun.sign".to_owned(), json!("leo"))]);
        let fact_rules = BTreeMap::from([(
            "western.sun.sign".to_owned(),
            "western.tropical_longitude_to_sign.v1".to_owned(),
        )]);
        calculated_fallback_from_evidence(
            ChartStoryMode::Personal,
            "western.natal",
            &["sun_identity".into()],
            &facts,
            &rules,
            &values,
            &fact_rules,
            "en",
        )
    }

    fn assert_fallback_covers_sun(stories: &ChartStories) {
        assert!(stories
            .chapters
            .iter()
            .any(|chapter| chapter.topic == "sun_identity"));
        assert!(stories.unknown_topics.is_empty());
    }

    fn request() -> ChartStoryProviderInput {
        ChartStoryProviderInput {
            mode: ChartStoryMode::Personal,
            system: "western.natal".into(),
            locale: "en".into(),
            required_topics: vec!["sun_identity".into()],
            evidence: json!({}),
        }
    }

    #[tokio::test]
    async fn absent_provider_uses_calculated_fallback() {
        let facts = HashSet::from(["western.sun.sign".into()]);
        let rules = HashSet::from(["western.tropical_longitude_to_sign.v1".into()]);
        let required = vec!["sun_identity".into()];
        let (stories, reason, metrics) = interpret_with_fallback(
            None,
            request(),
            &context(&facts, &rules, &required),
            fallback_story(),
            Duration::from_secs(1),
        )
        .await;
        assert_eq!(reason, Some("provider_unconfigured"));
        assert!(metrics.is_none());
        assert_fallback_covers_sun(&stories);
    }

    #[tokio::test]
    async fn provider_timeout_uses_calculated_fallback() {
        let facts = HashSet::from(["western.sun.sign".into()]);
        let rules = HashSet::from(["western.tropical_longitude_to_sign.v1".into()]);
        let required = vec!["sun_identity".into()];
        let provider = MockInterpreter {
            response: response("western.sun.sign", "western.tropical_longitude_to_sign.v1"),
            delay: Duration::from_millis(20),
            usage: None,
        };
        let (stories, reason, metrics) = interpret_with_fallback(
            Some(&provider),
            request(),
            &context(&facts, &rules, &required),
            fallback_story(),
            Duration::from_millis(1),
        )
        .await;
        assert_eq!(reason, Some("timeout"));
        assert_eq!(
            metrics.as_ref().map(|value| value.estimated_cost_usd),
            Some(None)
        );
        assert_fallback_covers_sun(&stories);
    }

    #[tokio::test]
    async fn valid_story_preserves_provider_usage_without_guessing_cost() {
        let facts = HashSet::from(["western.sun.sign".into()]);
        let rules = HashSet::from(["western.tropical_longitude_to_sign.v1".into()]);
        let required = vec!["sun_identity".into()];
        let provider = MockInterpreter {
            response: response("western.sun.sign", "western.tropical_longitude_to_sign.v1"),
            delay: Duration::ZERO,
            usage: Some(crate::domain::chart_stories::ChartStoryTokenUsage {
                input_tokens: Some(240),
                output_tokens: Some(180),
                total_tokens: Some(420),
            }),
        };
        let (stories, reason, metrics) = interpret_with_fallback(
            Some(&provider),
            request(),
            &context(&facts, &rules, &required),
            fallback_story(),
            Duration::from_secs(1),
        )
        .await;
        assert_eq!(reason, None);
        assert_eq!(stories.chapters.len(), 1);
        let metrics = metrics.unwrap();
        assert_eq!(metrics.provider_usage.unwrap().total_tokens, Some(420));
        assert_eq!(metrics.estimated_cost_usd, None);
    }

    #[tokio::test]
    async fn invalid_json_and_untrusted_references_use_calculated_fallback() {
        let facts = HashSet::from(["western.sun.sign".into()]);
        let rules = HashSet::from(["western.tropical_longitude_to_sign.v1".into()]);
        let required = vec!["sun_identity".into()];
        for content in [
            "not json".to_owned(),
            response("bazi.year_pillar", "western.tropical_longitude_to_sign.v1"),
            response("western.sun.sign", "western.invented.v1"),
            response("western.sun.sign", "bazi.invented.v1"),
            response("", ""),
        ] {
            let provider = MockInterpreter {
                response: content,
                delay: Duration::ZERO,
                usage: None,
            };
            let (stories, reason, metrics) = interpret_with_fallback(
                Some(&provider),
                request(),
                &context(&facts, &rules, &required),
                fallback_story(),
                Duration::from_secs(1),
            )
            .await;
            assert_eq!(reason, Some("invalid_stories_v1"));
            assert_eq!(
                metrics.unwrap().provider_failure.unwrap().kind,
                ChartStoryProviderFailureKind::StoryValidation
            );
            assert_fallback_covers_sun(&stories);
        }
    }

    #[tokio::test]
    async fn provider_error_uses_calculated_fallback() {
        struct FailingInterpreter;

        #[async_trait::async_trait]
        impl ChartStoryInterpreter for FailingInterpreter {
            fn model_id(&self) -> String {
                "mock-error".into()
            }

            async fn interpret(
                &self,
                _input: ChartStoryProviderInput,
            ) -> Result<ChartStoryProviderResponse, ChartStoryProviderError> {
                Err(ChartStoryProviderError::new(
                    ChartStoryProviderFailureKind::Transport,
                ))
            }
        }

        let facts = HashSet::from(["western.sun.sign".into()]);
        let rules = HashSet::from(["western.tropical_longitude_to_sign.v1".into()]);
        let required = vec!["sun_identity".into()];
        let (stories, reason, metrics) = interpret_with_fallback(
            Some(&FailingInterpreter),
            request(),
            &context(&facts, &rules, &required),
            fallback_story(),
            Duration::from_secs(1),
        )
        .await;
        assert_eq!(reason, Some("provider_error"));
        let failure = metrics.unwrap().provider_failure.unwrap();
        assert_eq!(failure.kind, ChartStoryProviderFailureKind::Transport);
        assert_eq!(failure.status_code, None);
        assert_fallback_covers_sun(&stories);
    }
}
