mod common;

use axum::{http::StatusCode, Router};
use common::{create_session, request_json, setup_app_and_store};
use hastag_api::domain::chart_generation::{generate, BirthPlaceInput, BirthRecordInput};
use hastag_api::{
    application::services::persona::{PersonaAI, PersonaIndex},
    domain::persona::Persona,
    infrastructure::persona::{PersonaStore, ProviderPersonaAI},
};
use serde_json::json;

async fn onboard(app: &Router, token: &str, about: &str, wants: &str) {
    let (status, draft) = request_json(
        app,
        "POST",
        "/v2/persona/extract",
        token,
        Some(json!({
            "self_prompt":about,
            "partner_prompt":wants,
            "adult_confirmed":true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "extract: {draft}");
    let (status, result) = request_json(
        app,
        "POST",
        "/v2/persona/confirm",
        token,
        Some(json!({"draft_id":draft["draft_id"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "confirm: {result}");
}

async fn attach_chart_revisions(
    store: &hastag_api::store::Store,
    owner: &str,
    date: &str,
    consent: bool,
) {
    store
        .put(
            "profile_details",
            owner,
            owner,
            "",
            json!({
                "birth_date":date,
                "birth_date_entered":date,
                "birth_date_precision":"exact",
                "birth_calendar":"gregorian",
                "birth_time_local":"12:00",
                "birth_time_precision":"exact",
                "birth_place":{
                    "id":"fixture",
                    "city":"Fixture",
                    "country":"Fixture",
                    "latitude":0.0,
                    "longitude":0.0,
                    "time_zone":"UTC"
                },
                "birth_utc_offset_seconds":0,
                "astrology_consent":true,
                "birth_chart_matching_consent":consent
            }),
        )
        .await
        .unwrap();
    let input = BirthRecordInput {
        birth_date: date.into(),
        birth_time: Some("12:00".into()),
        timezone: "UTC".into(),
        utc_offset_seconds: None,
        birth_date_entered: Some(date.into()),
        birth_date_precision: "exact".into(),
        birth_calendar: "gregorian".into(),
        birth_time_entered: Some("12:00".into()),
        birth_time_precision: "exact".into(),
        birth_place: BirthPlaceInput {
            id: "fixture".into(),
            city: "Fixture".into(),
            country: "Fixture".into(),
            latitude: 0.0,
            longitude: 0.0,
        },
        astrology_consent: true,
        birth_chart_matching_consent: consent,
    };
    let charts = generate(&input, owner, 1, 1).unwrap();
    for chart in [charts.western, charts.bazi] {
        let id = chart.chart_id.clone();
        let value = serde_json::to_value(&chart).unwrap();
        store
            .put("birth_chart_revision", &id, owner, "", value)
            .await
            .unwrap();
    }
}

async fn confirm_charts(app: &Router, token: &str) {
    let (status, confirmed) =
        request_json(app, "POST", "/v1/profile/charts/confirm", token, None).await;
    assert_eq!(status, StatusCode::OK, "chart confirmation: {confirmed}");
    assert_eq!(confirmed["confirmed"], true);
}

async fn set_partner_criteria(
    store: &hastag_api::store::Store,
    owner: &str,
    criteria: Vec<hastag_api::domain::persona::Criterion>,
) {
    let index = PersonaStore::new(store.clone());
    let mut record = index.get(owner).await.unwrap().unwrap();
    let self_prompt = record["self_prompt"].as_str().unwrap_or("").to_owned();
    let partner_prompt = record["partner_prompt"].as_str().unwrap_or("").to_owned();
    let mut persona: Persona = serde_json::from_value(record["persona"].clone()).unwrap();
    persona.partner_preferences.criteria = criteria;
    record["persona"] = serde_json::to_value(persona).unwrap();
    let ai = ProviderPersonaAI::from_env().unwrap();
    let vectors = ai.embeddings(&[self_prompt, partner_prompt]).await.unwrap();
    index
        .publish(owner, &record, &vectors[0], &vectors[1])
        .await
        .unwrap();
}

async fn consent_to_mbti(store: &hastag_api::store::Store, owner: &str) {
    let mut details = store.get("profile_details", owner).await.unwrap().unwrap();
    details["mbti_type"] = json!("INTJ");
    details["mbti_matching_consent"] = json!(true);
    store
        .put("profile_details", owner, owner, "", details)
        .await
        .unwrap();
}

#[tokio::test]
async fn compatibility_search_uses_confirmed_mutually_consented_chart_revisions() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    let (age_match, age_match_id) = create_session(&store).await;
    let (missing_age, missing_age_id) = create_session(&store).await;
    attach_chart_revisions(&store, &viewer_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &candidate_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &age_match_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &missing_age_id, "1995-04-12", true).await;
    for owner in [&viewer_id, &candidate_id, &age_match_id, &missing_age_id] {
        consent_to_mbti(&store, owner).await;
    }
    onboard(&app, &viewer, "Mali is a woman, age 31", "").await;
    onboard(&app, &candidate, "Arun is a man, age 32", "").await;
    onboard(&app, &age_match, "Krit is a man, age 34", "").await;
    onboard(&app, &missing_age, "Niran is a man", "").await;
    set_partner_criteria(
        &store,
        &viewer_id,
        vec![hastag_api::domain::persona::Criterion {
            attribute: "age".into(),
            value: "25-40".into(),
            kind: "hard".into(),
            weight: 1.0,
            min: Some(25.0),
            max: Some(40.0),
            evidence: "I require an adult partner aged 25 to 40".into(),
            ..Default::default()
        }],
    )
    .await;

    let (status, pending) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"BaZi compatibility MBTI INTJ"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "pending search: {pending}");
    assert!(!pending["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(pending["also_like"].as_array().unwrap())
        .any(|row| row["profile"]["id"] == candidate_id));
    confirm_charts(&app, &viewer).await;
    confirm_charts(&app, &candidate).await;
    confirm_charts(&app, &age_match).await;
    confirm_charts(&app, &missing_age).await;

    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"BaZi compatibility MBTI INTJ"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "search: {result}");
    let row = result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(result["also_like"].as_array().unwrap())
        .find(|row| row["profile"]["id"] == candidate_id)
        .expect("mutually consented, confirmed candidate");
    let breakdown = &row["chart_compatibility"];
    assert!(breakdown["percent"].is_number());
    assert!(breakdown["western_natal"]["percent"].is_number());
    assert!(breakdown["bazi"]["percent"].is_number());
    assert!(breakdown["western_natal"]["evidence_coverage_percent"].is_number());
    assert!(breakdown["bazi"]["evidence_coverage_percent"].is_number());
    let alignment = &row["criteria_alignment"];
    assert!(alignment["percent"].is_number());
    assert!(alignment["evidence_coverage_percent"].is_number());
    assert!(alignment["measure"]
        .as_str()
        .unwrap()
        .contains("not a probability"));
    for category in ["natal", "bazi", "mbti", "stated_preferences"] {
        for direction in ["requester_to_candidate", "candidate_to_requester"] {
            assert!(alignment[category][direction]["evidence_fact_keys"].is_array());
            if alignment[category][direction]["percent"].is_number() {
                let percent = alignment[category][direction]["percent"].as_f64().unwrap();
                assert!((0.0..=100.0).contains(&percent));
                assert!(alignment[category][direction]["evidence_coverage_percent"].is_number());
            }
        }
    }
    for category in ["natal", "bazi", "mbti", "stated_preferences"] {
        assert!(alignment[category]["requester_to_candidate"]["percent"].is_number());
    }
    assert!(
        alignment["natal"]["requester_to_candidate"]["evidence_fact_keys"]
            .as_array()
            .is_some_and(|keys| !keys.is_empty())
    );
    assert!(
        alignment["bazi"]["requester_to_candidate"]["evidence_fact_keys"]
            .as_array()
            .is_some_and(|keys| !keys.is_empty())
    );
    assert_eq!(
        alignment["mbti"]["requester_to_candidate"]["evidence_fact_keys"],
        json!(["mbti_type"])
    );
    assert_eq!(
        alignment["stated_preferences"]["requester_to_candidate"]["evidence_fact_keys"],
        json!(["age_years"])
    );
    assert!(!alignment.to_string().contains("1995-04-12"));
    assert!(!alignment.to_string().contains("birth_date"));
    assert!(!alignment.to_string().contains("subject_ref"));
    for value in [
        breakdown["percent"].as_f64().unwrap(),
        breakdown["western_natal"]["percent"].as_f64().unwrap(),
        breakdown["bazi"]["percent"].as_f64().unwrap(),
    ] {
        assert!(((value * 100.0).round() - value * 100.0).abs() < 0.0001);
    }

    assert!(!row.to_string().contains("birth_date"));
    assert!(!row.to_string().contains("subject_ref"));
    assert_eq!(row["semantic_method"], "chart_rules");

    let (status, age_filtered) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"BaZi compatibility MBTI INTJ, age 33+"})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "age-constrained search: {age_filtered}"
    );
    let age_filtered_rows = age_filtered["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(age_filtered["also_like"].as_array().unwrap())
        .collect::<Vec<_>>();
    assert!(age_filtered_rows
        .iter()
        .any(|match_result| match_result["profile"]["id"] == age_match_id));
    assert!(!age_filtered_rows
        .iter()
        .any(|match_result| match_result["profile"]["id"] == candidate_id));
    assert!(!age_filtered_rows
        .iter()
        .any(|match_result| match_result["profile"]["id"] == missing_age_id));
}

#[tokio::test]
async fn hard_unknown_preference_is_excluded_and_counted_in_search_response() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    let candidate_self = "Arun is a man, age 32";
    attach_chart_revisions(&store, &viewer_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &candidate_id, "1995-04-12", true).await;
    onboard(&app, &viewer, "Mali is a woman, age 31", "").await;
    onboard(&app, &candidate, candidate_self, "").await;
    confirm_charts(&app, &viewer).await;
    confirm_charts(&app, &candidate).await;

    let index = PersonaStore::new(store.clone());
    let mut record = index.get(&candidate_id).await.unwrap().unwrap();
    let partner_prompt = record["partner_prompt"].as_str().unwrap_or("").to_owned();
    let mut persona: Persona = serde_json::from_value(record["persona"].clone()).unwrap();
    persona.partner_preferences.criteria = vec![hastag_api::domain::persona::Criterion {
        attribute: "education".into(),
        value: "Unlisted University".into(),
        kind: "hard".into(),
        weight: 1.0,
        evidence: "I require a university-educated partner".into(),
        ..Default::default()
    }];
    record["persona"] = serde_json::to_value(persona).unwrap();
    let ai = ProviderPersonaAI::from_env().unwrap();
    let vectors = ai
        .embeddings(&[candidate_self.into(), partner_prompt])
        .await
        .unwrap();
    index
        .publish(&candidate_id, &record, &vectors[0], &vectors[1])
        .await
        .unwrap();

    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"male"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "search: {result}");
    assert!(!result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(result["also_like"].as_array().unwrap())
        .any(|row| row["profile"]["id"] == candidate_id));
    assert!(
        result["excluded_by_criteria"]["unknown_hard_requirement"]
            .as_u64()
            .unwrap_or_default()
            >= 1,
        "missing required education must be reported as an unknown hard exclusion: {result}"
    );
}

#[tokio::test]
async fn location_and_occupation_hard_requirements_fail_closed_without_visible_facts() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    attach_chart_revisions(&store, &viewer_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &candidate_id, "1995-04-12", true).await;
    onboard(
        &app,
        &viewer,
        "Mali is a woman, age 31, from Thailand, and works as a designer",
        "",
    )
    .await;
    onboard(
        &app,
        &candidate,
        "Arun is a man, age 32, from Thailand, and works as an architect",
        "",
    )
    .await;
    confirm_charts(&app, &viewer).await;
    confirm_charts(&app, &candidate).await;
    set_partner_criteria(
        &store,
        &candidate_id,
        vec![
            hastag_api::domain::persona::Criterion {
                attribute: "location".into(),
                value: "Thailand".into(),
                kind: "hard".into(),
                weight: 1.0,
                evidence: "I require a partner in Thailand".into(),
                ..Default::default()
            },
            hastag_api::domain::persona::Criterion {
                attribute: "occupation".into(),
                value: "designer".into(),
                kind: "required".into(),
                weight: 1.0,
                evidence: "I require a designer partner".into(),
                ..Default::default()
            },
        ],
    )
    .await;

    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"male"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "search: {result}");
    assert!(!result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(result["also_like"].as_array().unwrap())
        .any(|row| row["profile"]["id"] == candidate_id));
    assert!(
        result["excluded_by_criteria"]["unknown_hard_requirement"]
            .as_u64()
            .unwrap_or_default()
            >= 1,
        "extracted profile values must not satisfy hidden hard requirements: {result}"
    );
}

#[tokio::test]
async fn chart_search_does_not_match_an_owner_without_matching_consent() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    attach_chart_revisions(&store, &viewer_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &candidate_id, "1995-04-12", false).await;
    confirm_charts(&app, &viewer).await;
    confirm_charts(&app, &candidate).await;
    onboard(&app, &viewer, "Mali is a woman, age 31", "").await;
    onboard(&app, &candidate, "Arun is a man, age 32", "").await;

    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"BaZi compatibility"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "search: {result}");
    assert!(!result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(result["also_like"].as_array().unwrap())
        .any(|row| row["profile"]["id"] == candidate_id));
}

#[tokio::test]
async fn compatibility_search_rejects_chart_revisions_outside_the_owner_scope() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    attach_chart_revisions(&store, &viewer_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &candidate_id, "1995-04-12", true).await;
    confirm_charts(&app, &viewer).await;
    confirm_charts(&app, &candidate).await;
    onboard(&app, &viewer, "Mali is a woman, age 31", "").await;
    onboard(&app, &candidate, "Arun is a man, age 32", "").await;

    for mut chart in store
        .list("birth_chart_revision", Some(&candidate_id))
        .await
        .unwrap()
    {
        chart["subject_ref"] = json!("different-owner");
        let chart_id = chart["chart_id"].as_str().unwrap().to_owned();
        store
            .put("birth_chart_revision", &chart_id, &candidate_id, "", chart)
            .await
            .unwrap();
    }

    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"BaZi compatibility"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "search: {result}");
    assert!(!result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(result["also_like"].as_array().unwrap())
        .any(|row| row["profile"]["id"] == candidate_id));
}

#[tokio::test]
async fn explicit_mbti_search_requires_the_candidate_matching_consent() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (private_type, private_id) = create_session(&store).await;
    let (consented_type, consented_id) = create_session(&store).await;
    attach_chart_revisions(&store, &viewer_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &private_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &consented_id, "1995-04-12", true).await;
    for (owner, mbti, consent) in [(&private_id, "INTJ", false), (&consented_id, "INTJ", true)] {
        let mut details = store.get("profile_details", owner).await.unwrap().unwrap();
        details["mbti_type"] = json!(mbti);
        details["mbti_matching_consent"] = json!(consent);
        store
            .put("profile_details", owner, owner, "", details)
            .await
            .unwrap();
    }
    onboard(&app, &viewer, "Mali is a woman, age 31", "").await;
    onboard(&app, &private_type, "Arun is a man, age 32, MBTI INTJ", "").await;
    onboard(
        &app,
        &consented_type,
        "Krit is a man, age 32, MBTI INTJ",
        "",
    )
    .await;
    confirm_charts(&app, &viewer).await;
    confirm_charts(&app, &private_type).await;
    confirm_charts(&app, &consented_type).await;

    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"MBTI INTJ"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "search: {result}");
    let ids = result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(result["also_like"].as_array().unwrap())
        .filter_map(|row| row["profile"]["id"].as_str())
        .collect::<Vec<_>>();
    assert!(
        ids.contains(&consented_id.as_str()),
        "consented MBTI candidate should be included: {result}"
    );
    assert!(
        !ids.contains(&private_id.as_str()),
        "unconsented MBTI candidate must be excluded: {result}"
    );
    let consented = result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(result["also_like"].as_array().unwrap())
        .find(|row| row["profile"]["id"] == consented_id)
        .unwrap();
    assert!(!consented.to_string().contains("INTJ"));
}
