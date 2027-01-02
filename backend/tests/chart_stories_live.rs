use async_trait::async_trait;
use futures_util::{stream, StreamExt};
use hastag_api::{
    application::{
        ports::{ChartStoryInterpreter, MatchResult, Matcher, Passwords, Repository},
        services::Services,
        usecases::chart_stories::{generate, GenerateChartStoriesInput},
    },
    domain::{
        chart_generation::{
            generate as calculate, BirthPlaceInput, BirthRecordInput, ChartRevision,
        },
        chart_stories::{
            ChartStories, ChartStoryMode, ChartStoryProviderInput, ChartStoryProviderResponse,
        },
        entities::{Profile, PromptCriteria},
        error::{AppError, ErrorKind},
    },
    infrastructure::matching::ProviderChartStories,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    env,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

const EXPLICIT_OPT_IN: &str = "CHART_STORIES_LIVE_TEST";
const SYNTHETIC_PROFILE_COUNT: usize = 10;
const MAX_REQUESTS: usize = 12;
const MAX_OUTPUT_TOKENS: u32 = 4096;

#[derive(Default)]
struct MemoryRepository {
    records: Mutex<HashMap<String, Value>>,
}

impl MemoryRepository {
    fn key(kind: &str, id: &str) -> String {
        format!("{kind}:{id}")
    }

    fn seed(&self, kind: &str, id: &str, owner: &str, mut value: Value) {
        value["owner"] = json!(owner);
        self.records
            .lock()
            .expect("test repository poisoned")
            .insert(Self::key(kind, id), value);
    }
}

#[async_trait]
impl Repository for MemoryRepository {
    async fn get(&self, kind: &str, id: &str) -> Result<Option<Value>, AppError> {
        Ok(self
            .records
            .lock()
            .expect("test repository poisoned")
            .get(&Self::key(kind, id))
            .cloned())
    }

    async fn list(&self, kind: &str, owner: Option<&str>) -> Result<Vec<Value>, AppError> {
        let prefix = format!("{kind}:");
        Ok(self
            .records
            .lock()
            .expect("test repository poisoned")
            .iter()
            .filter(|(key, value)| {
                key.starts_with(&prefix)
                    && owner.map_or(true, |owner| value["owner"].as_str() == Some(owner))
            })
            .map(|(_, value)| value.clone())
            .collect())
    }

    async fn participant_records(
        &self,
        _kind: &str,
        _participant: &str,
    ) -> Result<Vec<Value>, AppError> {
        Ok(Vec::new())
    }

    async fn put(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        _peer: &str,
        mut data: Value,
    ) -> Result<(), AppError> {
        data["owner"] = json!(owner);
        self.records
            .lock()
            .expect("test repository poisoned")
            .insert(Self::key(kind, id), data);
        Ok(())
    }

    async fn create(
        &self,
        kind: &str,
        id: &str,
        owner: &str,
        _peer: &str,
        mut data: Value,
    ) -> Result<bool, AppError> {
        let mut records = self.records.lock().expect("test repository poisoned");
        let key = Self::key(kind, id);
        if records.contains_key(&key) {
            return Ok(false);
        }
        data["owner"] = json!(owner);
        records.insert(key, data);
        Ok(true)
    }

    async fn replace_if(
        &self,
        kind: &str,
        id: &str,
        expected: Value,
        next: Value,
    ) -> Result<bool, AppError> {
        let mut records = self.records.lock().expect("test repository poisoned");
        let key = Self::key(kind, id);
        if records.get(&key) != Some(&expected) {
            return Ok(false);
        }
        records.insert(key, next);
        Ok(true)
    }

    async fn transition_with_notification(
        &self,
        id: &str,
        _sender: &str,
        _recipient: &str,
        _expected: Option<Value>,
        next: Value,
        _notification_owner: &str,
        _actor: &str,
        _notification: Value,
    ) -> Result<bool, AppError> {
        self.records
            .lock()
            .expect("test repository poisoned")
            .insert(Self::key("interest", id), next);
        Ok(true)
    }

    async fn delete(&self, kind: &str, id: &str) -> Result<bool, AppError> {
        Ok(self
            .records
            .lock()
            .expect("test repository poisoned")
            .remove(&Self::key(kind, id))
            .is_some())
    }
}

struct NoopMatcher;

#[async_trait]
impl Matcher for NoopMatcher {
    async fn index_profile(&self, _profile: &Profile) -> Result<(), AppError> {
        Ok(())
    }

    async fn search(&self, _prompt: &str, _user_id: &str) -> Result<Vec<MatchResult>, AppError> {
        Ok(Vec::new())
    }

    async fn search_with_criteria(
        &self,
        prompt: &str,
        _criteria: &PromptCriteria,
        user_id: &str,
    ) -> Result<Vec<MatchResult>, AppError> {
        self.search(prompt, user_id).await
    }
}

struct NoopPasswords;

#[async_trait]
impl Passwords for NoopPasswords {
    async fn hash(&self, _password: String) -> Result<String, AppError> {
        Err(AppError(
            ErrorKind::Unavailable,
            "not used by live test".into(),
        ))
    }

    async fn verify(&self, _password: String, _encoded: String) -> Result<bool, AppError> {
        Err(AppError(
            ErrorKind::Unavailable,
            "not used by live test".into(),
        ))
    }
}

struct AuditedGemini {
    inner: ProviderChartStories,
    calls: AtomicUsize,
    evidence: Mutex<Vec<Value>>,
    responses: Mutex<Vec<(ChartStoryProviderInput, String)>>,
    errors: Mutex<Vec<String>>,
}

#[async_trait]
impl ChartStoryInterpreter for AuditedGemini {
    fn model_id(&self) -> String {
        self.inner.model_id()
    }

    async fn interpret(
        &self,
        input: ChartStoryProviderInput,
    ) -> Result<ChartStoryProviderResponse, AppError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.evidence
            .lock()
            .expect("live audit poisoned")
            .push(input.evidence.clone());
        let response = match self.inner.interpret(input.clone()).await {
            Ok(response) => response,
            Err(error) => {
                self.errors
                    .lock()
                    .expect("live error audit poisoned")
                    .push(error.1.clone());
                return Err(error);
            }
        };
        self.responses
            .lock()
            .expect("live response audit poisoned")
            .push((input, response.content.clone()));
        Ok(response)
    }
}

#[derive(Clone)]
struct SyntheticCase {
    index: usize,
    owner: String,
    token: String,
    system: String,
    chart_revision_ref: String,
    birth_date: String,
    birth_time: Option<String>,
    timezone: &'static str,
    city: &'static str,
    mbti: &'static str,
}

fn sha256(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn env_usize(name: &str, default: usize) -> usize {
    env::var(name)
        .ok()
        .map(|value| {
            value
                .parse::<usize>()
                .unwrap_or_else(|_| panic!("{name} must be an integer"))
        })
        .unwrap_or(default)
}

fn provider_is_configured_for_gemini() -> bool {
    let base = env::var("AGENT_BASE_URL")
        .or_else(|_| env::var("AI_BASE_URL"))
        .unwrap_or_else(|_| "https://api.openai.com/v1".into());
    let model = env::var("AGENT_MODEL").unwrap_or_else(|_| "gemini-3.5-flash-lite".into());
    let has_key = ["AGENT_API_KEY", "AI_API_KEY", "GEMINI_API_KEY"]
        .iter()
        .any(|name| env::var(name).is_ok_and(|value| !value.trim().is_empty()));
    env::var("PERSONA_AI_MODE").as_deref() == Ok("provider")
        && base.contains("googleapis.com")
        && model.to_lowercase().starts_with("gemini")
        && has_key
}

fn validation_diagnostics(audit: &AuditedGemini) -> Vec<String> {
    audit
        .responses
        .lock()
        .expect("live response audit poisoned")
        .iter()
        .filter_map(|(input, content)| {
            let revisions = input.evidence["revisions"].as_array()?;
            let fact_keys: HashSet<String> = revisions
                .iter()
                .flat_map(|revision| {
                    ["facts", "derived"]
                        .into_iter()
                        .filter_map(|group| revision[group].as_array())
                        .flatten()
                        .filter_map(|fact| fact["key"].as_str().map(str::to_owned))
                })
                .collect();
            let rule_ids: HashSet<String> = revisions
                .iter()
                .filter_map(|revision| revision["derived"].as_array())
                .flatten()
                .filter_map(|fact| fact["rule_id"].as_str().map(str::to_owned))
                .collect();
            let context = hastag_api::domain::chart_stories::ChartStoriesContext {
                mode: input.mode,
                system: &input.system,
                fact_keys: &fact_keys,
                rule_ids: &rule_ids,
                required_topics: &input.required_topics,
                sensitive_values: &[],
            };
            hastag_api::domain::chart_stories::parse_and_validate(content, &context).err()
        })
        .collect()
}

fn synthetic_birth(index: usize) -> (String, Option<String>, &'static str, &'static str) {
    const BIRTHS: [(&str, Option<&str>, &str, &str); MAX_REQUESTS] = [
        ("1990-01-17", None, "Asia/Bangkok", "Bangkok"),
        ("1991-04-23", None, "Asia/Tokyo", "Tokyo"),
        ("1992-07-09", Some("06:40"), "Europe/London", "London"),
        ("1993-10-31", Some("21:15"), "America/New_York", "New York"),
        ("1994-02-14", Some("11:05"), "Asia/Kolkata", "Kolkata"),
        ("1995-05-28", Some("03:30"), "Australia/Sydney", "Sydney"),
        ("1996-08-12", None, "America/Los_Angeles", "Los Angeles"),
        ("1997-11-03", None, "Asia/Seoul", "Seoul"),
        ("1998-03-19", Some("18:20"), "Europe/Paris", "Paris"),
        ("1999-06-25", Some("09:10"), "America/Chicago", "Chicago"),
        ("2000-09-07", Some("14:55"), "Africa/Cairo", "Cairo"),
        (
            "2001-12-21",
            Some("00:25"),
            "America/Vancouver",
            "Vancouver",
        ),
    ];
    let (date, time, zone, city) = BIRTHS[index];
    (date.into(), time.map(str::to_owned), zone, city)
}

async fn seed_case(repo: &MemoryRepository, index: usize, system: &str) -> SyntheticCase {
    const MBTI: [&str; MAX_REQUESTS] = [
        "INTJ", "ENFP", "ISTJ", "INFJ", "ENTP", "ISFJ", "ESTP", "INFP", "ESFJ", "INTP", "ENTJ",
        "ISFP",
    ];
    let owner = format!("synthetic-owner-{index:02}");
    let token = format!("synthetic-session-token-{index:02}");
    let (birth_date, birth_time, timezone, city) = synthetic_birth(index);
    let birth_time_precision = if birth_time.is_some() {
        "exact"
    } else {
        "unknown"
    };
    let input = BirthRecordInput {
        birth_date: birth_date.clone(),
        birth_time: birth_time.clone(),
        timezone: timezone.into(),
        utc_offset_seconds: None,
        birth_date_entered: Some(birth_date.clone()),
        birth_date_precision: "exact".into(),
        birth_calendar: "gregorian".into(),
        birth_time_entered: birth_time.clone(),
        birth_time_precision: birth_time_precision.into(),
        birth_place: BirthPlaceInput {
            id: format!("synthetic-place-{index:02}"),
            city: city.into(),
            country: "synthetic".into(),
            latitude: 0.0,
            longitude: 0.0,
        },
        astrology_consent: true,
        birth_chart_matching_consent: true,
    };
    let charts = calculate(&input, &owner, 1, 1).expect("synthetic chart calculation");
    let selected: ChartRevision = if system == "western.natal" {
        charts.western
    } else {
        charts.bazi
    };
    let chart_revision_ref = format!("{}:{}", selected.chart_id, selected.revision);

    repo.seed(
        "session",
        &sha256(&token),
        &owner,
        json!({
            "user_id": owner,
            "expires_at": chrono::Utc::now().timestamp() + 3600
        }),
    );
    repo.seed(
        "profile_details",
        &owner,
        &owner,
        json!({
            "astrology_consent": true,
            "birth_chart_matching_consent": true,
            "chart_story_external_provider_consent": true,
            "chart_story_consent_generation": 0,
            "birth_date": birth_date,
            "birth_time_local": birth_time,
            "birth_time_precision": birth_time_precision,
            "birth_place": {"city": city, "country": "synthetic"},
            "mbti_type": MBTI[index],
            "mbti_display_consent": true,
            "mbti_matching_consent": true
        }),
    );
    repo.seed(
        "birth_chart_revision",
        &selected.chart_id,
        &owner,
        serde_json::to_value(selected.clone()).expect("serialize deterministic chart"),
    );
    SyntheticCase {
        index,
        owner,
        token,
        system: system.into(),
        chart_revision_ref,
        birth_date,
        birth_time,
        timezone,
        city,
        mbti: MBTI[index],
    }
}

fn story_input(case: &SyntheticCase) -> GenerateChartStoriesInput {
    GenerateChartStoriesInput {
        mode: ChartStoryMode::Personal,
        system: case.system.clone(),
        chart_revision_ids: vec![case.chart_revision_ref.clone()],
        locale: "th".into(),
    }
}

#[tokio::test]
#[ignore = "opt-in live Gemini calls; requires explicit consent, runtime .env, and bounded spend"]
async fn live_gemini_interpretation_pipeline_uses_synthetic_profiles_only() {
    assert_eq!(
        env::var(EXPLICIT_OPT_IN).as_deref(),
        Ok("1"),
        "explicitly set CHART_STORIES_LIVE_TEST=1 to enable live calls"
    );
    if dotenvy::from_path("/Users/nammon/dev/hastag/.env").is_err() {
        panic!("runtime provider config could not be loaded");
    }
    assert!(
        provider_is_configured_for_gemini(),
        "live test requires a configured Gemini endpoint, model, and key; no calls were made"
    );
    let diagnostic = env::var("CHART_STORIES_LIVE_DIAGNOSTIC").as_deref() == Ok("1");
    let profile_count = env_usize("CHART_STORIES_LIVE_REQUESTS", SYNTHETIC_PROFILE_COUNT);
    if diagnostic {
        assert!((1..=2).contains(&profile_count));
    } else {
        assert!((SYNTHETIC_PROFILE_COUNT..=MAX_REQUESTS).contains(&profile_count));
    }
    let concurrency = env_usize("CHART_STORIES_LIVE_CONCURRENCY", 2);
    assert!((1..=2).contains(&concurrency));
    let max_output_tokens = env_usize(
        "CHART_STORIES_MAX_OUTPUT_TOKENS",
        MAX_OUTPUT_TOKENS as usize,
    );
    assert!((512..=MAX_OUTPUT_TOKENS as usize).contains(&max_output_tokens));
    let output_token_budget = env_usize(
        "CHART_STORIES_LIVE_OUTPUT_TOKEN_BUDGET",
        profile_count * max_output_tokens,
    );
    assert!(output_token_budget <= MAX_REQUESTS * MAX_OUTPUT_TOKENS as usize);
    assert!(profile_count * max_output_tokens <= output_token_budget);
    assert!(
        env::var("CHART_STORIES_LIVE_MAX_COST_USD").is_err(),
        "cannot enforce a configured USD budget without verified current model pricing; no calls were made"
    );
    env::set_var(
        "CHART_STORIES_MAX_OUTPUT_TOKENS",
        max_output_tokens.to_string(),
    );

    let repo = Arc::new(MemoryRepository::default());
    let mut cases = Vec::with_capacity(profile_count);
    let audit = Arc::new(AuditedGemini {
        inner: ProviderChartStories,
        calls: AtomicUsize::new(0),
        evidence: Mutex::new(Vec::new()),
        responses: Mutex::new(Vec::new()),
        errors: Mutex::new(Vec::new()),
    });
    let systems = [
        "western.natal",
        "bazi.four-pillars",
        "western.natal",
        "bazi.four-pillars",
        "western.natal",
        "bazi.four-pillars",
        "western.natal",
        "bazi.four-pillars",
        "western.natal",
        "bazi.four-pillars",
        "western.natal",
        "bazi.four-pillars",
    ];
    for index in 0..profile_count {
        cases.push(seed_case(&repo, index, systems[index]).await);
    }
    let services = Arc::new(
        Services::new(repo.clone(), Arc::new(NoopMatcher), Arc::new(NoopPasswords))
            .with_chart_stories(audit.clone()),
    );

    let results: Vec<_> = stream::iter(cases.iter().cloned())
        .map(|case| {
            let services = services.clone();
            async move {
                let result = generate(&services, Some(&case.token), story_input(&case)).await;
                (case, result)
            }
        })
        .buffer_unordered(concurrency)
        .collect()
        .await;

    assert_eq!(audit.calls.load(Ordering::SeqCst), profile_count);
    assert_eq!(results.len(), profile_count);
    let mut cache_keys = HashSet::new();
    let mut total_input_tokens = Some(0u64);
    let mut total_output_tokens = Some(0u64);
    let mut total_reported_tokens = Some(0u64);
    let mut total_latency_ms = 0u128;
    let mut thai_sample = None;
    let mut unknown_topics_by_system: HashMap<String, usize> = HashMap::new();
    for (case, result) in &results {
        let response = result
            .as_ref()
            .expect("live Gemini pipeline returned an error");
        assert_eq!(
            response["status"],
            "generated",
            "fallback reason={:?}; generation metrics={:?}; provider errors={:?}; strict validation errors={:?}",
            response["reason"],
            response["generation_metrics"],
            audit.errors.lock().expect("live error audit poisoned"),
            validation_diagnostics(&audit)
        );
        let cache_key = response["cache_key"]
            .as_str()
            .expect("generated response has cache key");
        assert!(cache_keys.insert(cache_key.to_owned()));
        let story: ChartStories =
            serde_json::from_value(response["story"].clone()).expect("strict stories.v1 output");
        assert_eq!(story.mode, ChartStoryMode::Personal);
        assert_eq!(story.system, case.system);
        assert!(!story.chapters.is_empty());
        assert!(!story.supporting_chart_facts.is_empty());
        *unknown_topics_by_system
            .entry(case.system.clone())
            .or_default() += story.unknown_topics.len();
        for unknown in &story.unknown_topics {
            assert!(story
                .chapters
                .iter()
                .all(|chapter| chapter.topic != *unknown));
        }
        if case.birth_time.is_none() {
            if case.system == "western.natal" {
                assert!(story
                    .unknown_topics
                    .iter()
                    .any(|topic| topic == "ascendant"));
            } else {
                assert!(story
                    .unknown_topics
                    .iter()
                    .any(|topic| topic == "hour_pillar"));
            }
        }
        let metrics = &response["generation_metrics"];
        total_latency_ms += metrics["latency_ms"].as_u64().unwrap_or_default() as u128;
        if let Some(usage) = metrics
            .get("provider_usage")
            .filter(|value| !value.is_null())
        {
            if let Some(output_tokens) = usage["output_tokens"].as_u64() {
                assert!(output_tokens <= max_output_tokens as u64);
            }
            total_input_tokens = total_input_tokens
                .zip(usage["input_tokens"].as_u64())
                .map(|(sum, value)| sum + value);
            total_output_tokens = total_output_tokens
                .zip(usage["output_tokens"].as_u64())
                .map(|(sum, value)| sum + value);
            total_reported_tokens = total_reported_tokens
                .zip(usage["total_tokens"].as_u64())
                .map(|(sum, value)| sum + value);
        } else {
            total_input_tokens = None;
            total_output_tokens = None;
            total_reported_tokens = None;
        }
        assert!(metrics["estimated_cost_usd"].is_null());
        let persisted = repo
            .get("chart_story", cache_key)
            .await
            .expect("read cached story")
            .expect("successful story persisted");
        assert_eq!(persisted["owner"], case.owner);
        assert_eq!(persisted["story"], response["story"]);
        if thai_sample.is_none() {
            let sample = story.chapters[0].card_text.clone();
            assert!(sample
                .chars()
                .any(|character| ('\u{0E00}'..='\u{0E7F}').contains(&character)));
            assert!(!sample.contains(&case.birth_date));
            assert!(!case
                .birth_time
                .as_ref()
                .is_some_and(|time| sample.contains(time)));
            assert!(!sample.contains(case.city));
            thai_sample = Some(sample.chars().take(160).collect::<String>());
        }
    }
    if let Some(output_tokens) = total_output_tokens {
        assert!(output_tokens <= output_token_budget as u64);
    }

    let unknown_time_western = cases
        .iter()
        .any(|case| case.system == "western.natal" && case.birth_time.is_none());
    let unknown_time_bazi = cases
        .iter()
        .any(|case| case.system == "bazi.four-pillars" && case.birth_time.is_none());
    assert!(unknown_time_western && unknown_time_bazi);
    let evidence = audit.evidence.lock().expect("live audit poisoned").clone();
    assert_eq!(evidence.len(), profile_count);
    for input_evidence in &evidence {
        let encoded = input_evidence.to_string();
        for case in &cases {
            assert!(!encoded.contains(&case.birth_date));
            assert!(!case
                .birth_time
                .as_ref()
                .is_some_and(|time| encoded.contains(time)));
            assert!(!encoded.contains(case.city));
            assert!(!encoded.contains(case.mbti));
        }
        assert!(!encoded.to_lowercase().contains("birth_place"));
    }

    for (_, response) in &results {
        let story = &response.as_ref().expect("live result")["story"];
        let encoded = story.to_string();
        for case in &cases {
            assert!(!encoded.contains(&case.birth_date));
            assert!(!case
                .birth_time
                .as_ref()
                .is_some_and(|time| encoded.contains(time)));
            assert!(!encoded.contains(case.city));
            assert!(!encoded.contains(case.mbti));
        }
    }

    let (cache_case, cache_result) = &results[0];
    let cached = generate(&services, Some(&cache_case.token), story_input(cache_case))
        .await
        .expect("idempotent retry");
    assert_eq!(cached["status"], "cached");
    assert_eq!(audit.calls.load(Ordering::SeqCst), profile_count);

    let changed_birth_date = "2002-02-02".to_owned();
    let changed_birth_time = Some("12:34".to_owned());
    let changed_birth = BirthRecordInput {
        birth_date: changed_birth_date.clone(),
        birth_time: changed_birth_time.clone(),
        timezone: cache_case.timezone.into(),
        utc_offset_seconds: None,
        birth_date_entered: Some(changed_birth_date.clone()),
        birth_date_precision: "exact".into(),
        birth_calendar: "gregorian".into(),
        birth_time_entered: changed_birth_time.clone(),
        birth_time_precision: "exact".into(),
        birth_place: BirthPlaceInput {
            id: format!("synthetic-place-{:02}", cache_case.index),
            city: cache_case.city.into(),
            country: "synthetic".into(),
            latitude: 0.0,
            longitude: 0.0,
        },
        astrology_consent: true,
        birth_chart_matching_consent: true,
    };
    let changed_charts = calculate(&changed_birth, &cache_case.owner, 2, 2)
        .expect("recalculate changed synthetic birth data");
    let changed_revision = if cache_case.system == "western.natal" {
        changed_charts.western
    } else {
        changed_charts.bazi
    };
    let changed_revision_ref = format!(
        "{}:{}",
        changed_revision.chart_id, changed_revision.revision
    );
    repo.seed(
        "birth_chart_revision",
        &changed_revision.chart_id,
        &cache_case.owner,
        serde_json::to_value(changed_revision.clone()).expect("serialize changed chart"),
    );
    let mut details = repo
        .get("profile_details", &cache_case.owner)
        .await
        .expect("read synthetic details")
        .expect("synthetic details exist");
    details["chart_story_external_provider_consent"] = json!(false);
    details["chart_story_consent_generation"] = json!(1);
    details["birth_date"] = json!(changed_birth_date);
    details["birth_time_local"] = json!(changed_birth_time);
    repo.put(
        "profile_details",
        &cache_case.owner,
        &cache_case.owner,
        "",
        details,
    )
    .await
    .expect("rotate consent generation and change synthetic birth data");
    let mut changed_case = cache_case.clone();
    changed_case.chart_revision_ref = changed_revision_ref;
    let consent_fallback = generate(
        &services,
        Some(&changed_case.token),
        story_input(&changed_case),
    )
    .await
    .expect("changed revision and revoked-consent fallback");
    assert_eq!(consent_fallback["status"], "calculated_fallback");
    assert_eq!(
        consent_fallback["reason"],
        "external_provider_consent_missing"
    );
    assert_ne!(consent_fallback["cache_key"], cached["cache_key"]);
    assert_eq!(audit.calls.load(Ordering::SeqCst), profile_count);

    let (revision_case, _) = &results[1];
    let chart_id = revision_case
        .chart_revision_ref
        .split(':')
        .next()
        .expect("chart id in exact revision reference");
    assert!(repo
        .delete("birth_chart_revision", chart_id)
        .await
        .expect("remove synthetic revision"));
    assert!(generate(
        &services,
        Some(&revision_case.token),
        story_input(revision_case)
    )
    .await
    .is_err());
    assert_eq!(audit.calls.load(Ordering::SeqCst), profile_count);

    println!(
        "Live chart-story run: requests={profile_count}, concurrency={concurrency}, systems={:?}, output_token_cap_per_request={max_output_tokens}, output_token_budget={output_token_budget}, input_tokens={total_input_tokens:?}, output_tokens={total_output_tokens:?}, total_tokens={total_reported_tokens:?}, summed_latency_ms={total_latency_ms}, estimated_cost_usd=unavailable (model price not verified), persisted={profile_count}, cache_retry=1, consent_revocation_fallback=1, deleted_revision_rejected=1, thai_sample={:?}, unknown_topics_by_system={unknown_topics_by_system:?}",
        ["western.natal", "bazi.four-pillars"],
        thai_sample
    );
    let _ = cache_result;
}
