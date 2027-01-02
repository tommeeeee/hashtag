//! Opt-in Gemini coverage through the authenticated app and persistence store.
mod common;

use axum::{http::StatusCode, Router};
use common::{create_session, request_json};
use futures_util::{stream, StreamExt};
use hastag_api::{composition::app, store::Store};
use serde_json::{json, Value};
use std::{collections::HashSet, env};

const EXPLICIT_OPT_IN: &str = "CHART_STORIES_LIVE_TEST";
const SYNTHETIC_PROFILE_COUNT: usize = 10;
const MAX_REQUESTS: usize = 12;
const MAX_OUTPUT_TOKENS: u32 = 2048;

#[derive(Clone)]
struct SyntheticCase {
    token: String,
    owner: String,
    system: &'static str,
    chart_revision_ref: String,
    birth_date: String,
    birth_time: Option<String>,
    birth_place_id: &'static str,
    city: &'static str,
    mbti: &'static str,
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

fn synthetic_birth(
    index: usize,
) -> (
    String,
    Option<String>,
    &'static str,
    &'static str,
    &'static str,
) {
    const BIRTHS: [(&str, Option<&str>, &str, &str, &str); MAX_REQUESTS] = [
        ("1990-01-17", None, "bangkok-th", "Bangkok", "INTJ"),
        ("1991-04-23", None, "tokyo-jp", "Tokyo", "ENFP"),
        ("1992-07-09", Some("06:40"), "london-gb", "London", "ISTJ"),
        (
            "1993-10-31",
            Some("21:15"),
            "new-york-us",
            "New York",
            "INFJ",
        ),
        (
            "1994-02-14",
            Some("11:05"),
            "singapore-sg",
            "Singapore",
            "ENTP",
        ),
        ("1995-05-28", Some("03:30"), "sydney-au", "Sydney", "ISFJ"),
        ("1996-08-12", None, "los-angeles-us", "Los Angeles", "ESTP"),
        ("1997-11-03", None, "chiang-mai-th", "Chiang Mai", "INFP"),
        ("1998-03-19", Some("18:20"), "paris-fr", "Paris", "ESFJ"),
        ("1999-06-25", Some("09:10"), "phuket-th", "Phuket", "INTP"),
        (
            "2000-09-07",
            Some("14:55"),
            "khon-kaen-th",
            "Khon Kaen",
            "ENTJ",
        ),
        ("2001-12-21", Some("00:25"), "bangkok-th", "Bangkok", "ISFP"),
    ];
    let (date, time, place_id, city, mbti) = BIRTHS[index];
    (date.into(), time.map(str::to_owned), place_id, city, mbti)
}

async fn onboard_case(
    app: &Router,
    store: &Store,
    index: usize,
    system: &'static str,
) -> SyntheticCase {
    let (token, owner) = create_session(store).await;
    let (birth_date, birth_time, birth_place_id, city, mbti) = synthetic_birth(index);
    let (details_status, _) = request_json(
        app,
        "PUT",
        "/v1/profile/details",
        &token,
        Some(json!({
            "mbti_type": mbti,
            "mbti_display_consent": true,
            "mbti_matching_consent": true,
            "birth_date": birth_date,
            "birth_date_precision": "exact",
            "birth_calendar": "gregorian",
            "birth_time_local": birth_time,
            "birth_time_precision": if birth_time.is_some() { "exact" } else { "unknown" },
            "birth_place_id": birth_place_id,
            "astrology_consent": true,
            "birth_chart_matching_consent": false,
            "chart_story_external_provider_consent": true
        })),
    )
    .await;
    assert_eq!(
        details_status,
        StatusCode::OK,
        "synthetic profile onboarding failed"
    );

    let (chart_status, charts) =
        request_json(app, "POST", "/v1/profile/charts", &token, None).await;
    assert_eq!(
        chart_status,
        StatusCode::OK,
        "deterministic chart generation failed"
    );
    let selected = &charts[if system == "western.natal" {
        "western"
    } else {
        "bazi"
    }];
    assert_eq!(selected["system"], system);
    let chart_revision_ref = format!(
        "{}:{}",
        selected["chart_id"].as_str().expect("chart id"),
        selected["revision"].as_u64().expect("chart revision")
    );
    SyntheticCase {
        token,
        owner,
        system,
        chart_revision_ref,
        birth_date,
        birth_time,
        birth_place_id,
        city,
        mbti,
    }
}

fn story_request(case: &SyntheticCase) -> Value {
    json!({
        "mode": "personal",
        "system": case.system,
        "chart_revision_ids": [case.chart_revision_ref],
        "locale": "th"
    })
}

async fn request_story(app: &Router, case: &SyntheticCase) -> (StatusCode, Value) {
    request_json(
        app,
        "POST",
        "/v1/profile/charts/stories",
        &case.token,
        Some(story_request(case)),
    )
    .await
}

#[tokio::test]
#[ignore = "opt-in live Gemini calls; synthetic profiles only, capped at 12 requests"]
async fn live_gemini_interpretation_pipeline_uses_app_endpoints_and_store() {
    assert_eq!(
        env::var(EXPLICIT_OPT_IN).as_deref(),
        Ok("1"),
        "explicitly set CHART_STORIES_LIVE_TEST=1 to enable live calls"
    );
    if dotenvy::from_path("/Users/nammon/dev/hastag/.env").is_err() {
        panic!("runtime provider config could not be loaded");
    }
    env::set_var("PERSONA_AI_MODE", "provider");
    env::set_var("DEMO_MODE", "false");
    env::set_var("APP_ROLE", "api");
    assert!(
        provider_is_configured_for_gemini(),
        "live test requires provider mode, a Gemini endpoint/model, and a key; no calls were made"
    );

    let profile_count = env_usize("CHART_STORIES_LIVE_REQUESTS", SYNTHETIC_PROFILE_COUNT);
    assert!((1..=MAX_REQUESTS).contains(&profile_count));
    let concurrency = env_usize("CHART_STORIES_LIVE_CONCURRENCY", 2);
    assert!((1..=2).contains(&concurrency));
    let provider_timeout_secs = env_usize("CHART_STORIES_LIVE_PROVIDER_TIMEOUT_SECS", 25);
    assert!((25..=90).contains(&provider_timeout_secs));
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
        "cannot enforce a USD cap without verified model pricing; no calls were made"
    );
    env::set_var(
        "CHART_STORIES_MAX_OUTPUT_TOKENS",
        max_output_tokens.to_string(),
    );

    let store = Store::connect("sqlite::memory:")
        .await
        .expect("in-memory test store");
    let app = app(store.clone()).await;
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
    let mut cases = Vec::with_capacity(profile_count);
    for index in 0..profile_count {
        cases.push(onboard_case(&app, &store, index, systems[index]).await);
    }

    let results: Vec<_> = stream::iter(cases.iter().cloned())
        .map(|case| {
            let app = app.clone();
            async move {
                let result = request_story(&app, &case).await;
                (case, result)
            }
        })
        .buffer_unordered(concurrency)
        .collect()
        .await;

    let mut cache_keys = HashSet::new();
    let mut total_input_tokens = Some(0u64);
    let mut total_output_tokens = Some(0u64);
    let mut total_reported_tokens = Some(0u64);
    let mut total_latency_ms = 0u128;
    let mut thai_sample = None;
    let mut unknown_topics_by_system = std::collections::HashMap::<String, usize>::new();
    let mut fallback_reasons = std::collections::HashMap::<String, usize>::new();
    let mut provider_failures = std::collections::HashMap::<String, usize>::new();
    let mut generated_cases = Vec::new();
    for (case, (status, response)) in &results {
        assert_eq!(*status, StatusCode::OK, "chart story endpoint failed");
        let generated = response["status"] == "generated";
        if !generated {
            assert_eq!(response["status"], "calculated_fallback");
            let reason = response["reason"].as_str().unwrap_or("missing_reason");
            *fallback_reasons.entry(reason.to_owned()).or_default() += 1;
            if let Some(failure) = response["generation_metrics"]["provider_failure"].as_object() {
                let kind = failure
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                let label = failure
                    .get("status_code")
                    .and_then(Value::as_u64)
                    .map(|status| format!("{kind}:{status}"))
                    .unwrap_or_else(|| kind.to_owned());
                *provider_failures.entry(label).or_default() += 1;
            }
        } else {
            generated_cases.push(case.clone());
        }
        let cache_key = response["cache_key"].as_str().expect("story cache key");
        assert!(cache_keys.insert(cache_key.to_owned()));
        let story: hastag_api::domain::chart_stories::ChartStories =
            serde_json::from_value(response["story"].clone())
                .expect("stories.v1 response or calculated fallback");
        assert_eq!(
            story.mode,
            hastag_api::domain::chart_stories::ChartStoryMode::Personal
        );
        assert_eq!(story.system, case.system);
        assert!(!story.chapters.is_empty());
        if generated {
            assert!(!story.supporting_chart_facts.is_empty());
        }
        *unknown_topics_by_system
            .entry(case.system.to_owned())
            .or_default() += story.unknown_topics.len();
        for unknown in &story.unknown_topics {
            assert!(story
                .chapters
                .iter()
                .all(|chapter| chapter.topic != *unknown));
        }
        if case.birth_time.is_none() {
            let unavailable = if case.system == "western.natal" {
                "ascendant"
            } else {
                "hour_pillar"
            };
            assert!(story
                .unknown_topics
                .iter()
                .any(|topic| topic == unavailable));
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
        if let Some(output_tokens) = total_output_tokens {
            assert!(output_tokens <= output_token_budget as u64);
        }
        assert!(metrics["estimated_cost_usd"].is_null());

        if generated {
            let persisted = store
                .get("chart_story", cache_key)
                .await
                .expect("read persisted chart story")
                .expect("validated story persisted");
            assert_eq!(persisted["owner"], case.owner);
            assert_eq!(persisted["story"], response["story"]);
        }
        if generated && thai_sample.is_none() {
            let sample = story.chapters[0].card_text.clone();
            assert!(sample
                .chars()
                .any(|character| ('\u{0E00}'..='\u{0E7F}').contains(&character)));
            thai_sample = Some(sample.chars().take(160).collect::<String>());
        }
    }

    for (_, (_, response)) in &results {
        let encoded = response["story"].to_string();
        for other in &cases {
            assert!(!encoded.contains(&other.birth_date));
            assert!(!other
                .birth_time
                .as_ref()
                .is_some_and(|time| encoded.contains(time)));
            assert!(!encoded.contains(other.city));
            assert!(!encoded.contains(other.mbti));
        }
    }

    let cache_case = generated_cases.first().unwrap_or(&results[0].0);
    let cache_retry = if generated_cases.is_empty() {
        0
    } else {
        let (cached_status, cached) = request_story(&app, cache_case).await;
        assert_eq!(cached_status, StatusCode::OK);
        assert_eq!(cached["status"], "cached");
        let expected = results
            .iter()
            .find(|(case, _)| case.owner == cache_case.owner)
            .expect("generated result for cache case")
            .1
             .1["story"]
            .clone();
        assert_eq!(cached["story"], expected);
        1
    };
    let first_cache_key = results
        .iter()
        .find(|(case, _)| case.owner == cache_case.owner)
        .expect("initial story result")
        .1
         .1["cache_key"]
        .clone();

    let changed_birth_date = "2002-02-02";
    let (details_status, details) = request_json(
        &app,
        "PUT",
        "/v1/profile/details",
        &cache_case.token,
        Some(json!({
            "mbti_type": cache_case.mbti,
            "mbti_display_consent": true,
            "mbti_matching_consent": true,
            "birth_date": changed_birth_date,
            "birth_date_precision": "exact",
            "birth_calendar": "gregorian",
            "birth_time_local": "12:34",
            "birth_time_precision": "exact",
            "birth_place_id": cache_case.birth_place_id,
            "astrology_consent": true,
            "birth_chart_matching_consent": false,
            "chart_story_external_provider_consent": false
        })),
    )
    .await;
    assert_eq!(details_status, StatusCode::OK, "birth-change update failed");
    assert_eq!(details["charts_invalidated"], true);
    let (chart_status, changed_charts) =
        request_json(&app, "POST", "/v1/profile/charts", &cache_case.token, None).await;
    assert_eq!(
        chart_status,
        StatusCode::OK,
        "changed chart calculation failed"
    );
    let changed_chart = &changed_charts[if cache_case.system == "western.natal" {
        "western"
    } else {
        "bazi"
    }];
    let changed_ref = format!(
        "{}:{}",
        changed_chart["chart_id"]
            .as_str()
            .expect("changed chart id"),
        changed_chart["revision"]
            .as_u64()
            .expect("changed revision")
    );
    let (stale_status, _) = request_json(
        &app,
        "POST",
        "/v1/profile/charts/stories",
        &cache_case.token,
        Some(json!({
            "mode": "personal",
            "system": cache_case.system,
            "chart_revision_ids": [cache_case.chart_revision_ref],
            "locale": "th"
        })),
    )
    .await;
    assert_eq!(stale_status, StatusCode::NOT_FOUND);
    let mut changed_case = cache_case.clone();
    changed_case.chart_revision_ref = changed_ref;
    let (fallback_status, fallback) = request_story(&app, &changed_case).await;
    assert_eq!(fallback_status, StatusCode::OK);
    assert_eq!(fallback["status"], "calculated_fallback");
    assert_eq!(fallback["reason"], "external_provider_consent_missing");
    assert_ne!(fallback["cache_key"], first_cache_key);

    println!(
        "App endpoint live run: synthetic_profiles={profile_count}, interpretation_requests={profile_count}, generated={}, fallbacks={fallback_reasons:?}, provider_failures={provider_failures:?}, concurrency={concurrency}, provider_timeout_secs={provider_timeout_secs}, output_token_cap_per_request={max_output_tokens}, output_token_budget={output_token_budget}, input_tokens={total_input_tokens:?}, output_tokens={total_output_tokens:?}, total_tokens={total_reported_tokens:?}, summed_latency_ms={total_latency_ms}, estimated_cost_usd=unavailable (model price not verified), persisted_stories={}, cache_retry={cache_retry}, birth_change_and_consent_revocation=1, stale_revision_rejected=1, systems=[western.natal,bazi.four-pillars], unknown_topics_by_system={unknown_topics_by_system:?}, thai_sample={thai_sample:?}",
        generated_cases.len(),
        generated_cases.len()
    );
    assert_eq!(
        generated_cases.len(),
        profile_count,
        "one or more live interpretations fell back; see the sanitized summary above"
    );
}
