mod common;

use axum::{http::StatusCode, Router};
use common::{create_session, request_json, setup_app_and_store};
use hastag_api::domain::chart_generation::{generate, BirthPlaceInput, BirthRecordInput};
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
                "birth_date_precision":"exact",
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
            .put(
                "birth_chart_revision",
                &id,
                owner,
                "",
                value,
            )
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

#[tokio::test]
async fn compatibility_search_uses_confirmed_mutually_consented_chart_revisions() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    let (age_match, age_match_id) = create_session(&store).await;
    let (missing_age, missing_age_id) = create_session(&store).await;
    attach_chart_revisions(
        &store,
        &viewer_id,
        "1995-04-12",
        true,
    )
    .await;
    attach_chart_revisions(
        &store,
        &candidate_id,
        "1995-04-12",
        true,
    )
    .await;
    attach_chart_revisions(&store, &age_match_id, "1995-04-12", true).await;
    attach_chart_revisions(&store, &missing_age_id, "1995-04-12", true).await;
    onboard(&app, &viewer, "Mali is a woman, age 31", "").await;
    onboard(&app, &candidate, "Arun is a man, age 32", "").await;
    onboard(&app, &age_match, "Krit is a man, age 34", "").await;
    onboard(&app, &missing_age, "Niran is a man", "").await;

    let (status, pending) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"ดวงจีนเข้ากัน"})),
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
        Some(json!({"prompt":"ดวงจีนเข้ากัน"})),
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
    for value in [
        breakdown["percent"].as_f64().unwrap(),
        breakdown["western_natal"]["percent"].as_f64().unwrap(),
        breakdown["bazi"]["percent"].as_f64().unwrap(),
    ] {
        assert!(((value * 100.0).round() - value * 100.0).abs() < 0.0001);
    }
    assert!(!row.to_string().contains("birth_date"));
    assert!(!row.to_string().contains("subject_ref"));
    assert_eq!(row["semantic_method"], "deterministic");

    let (status, age_filtered) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"BaZi compatibility, age 33+"})),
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
async fn chart_search_does_not_match_an_owner_without_matching_consent() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    attach_chart_revisions(
        &store,
        &viewer_id,
        "1995-04-12",
        true,
    )
    .await;
    attach_chart_revisions(
        &store,
        &candidate_id,
        "1995-04-12",
        false,
    )
    .await;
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
async fn explicit_mbti_search_requires_the_candidate_matching_consent() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    let (private_type, private_id) = create_session(&store).await;
    let (consented_type, consented_id) = create_session(&store).await;
    for (owner, mbti, consent) in [
        (&private_id, "INTJ", false),
        (&consented_id, "INTJ", true),
    ] {
        store
            .put(
                "profile_details",
                owner,
                owner,
                "",
                json!({
                    "birth_date":"1995-01-01",
                    "birth_date_precision":"exact",
                    "mbti_type":mbti,
                    "mbti_matching_consent":consent
                }),
            )
            .await
            .unwrap();
    }
    onboard(&app, &viewer, "Mali is a woman, age 31", "").await;
    onboard(&app, &private_type, "Arun is a man, age 32", "").await;
    onboard(&app, &consented_type, "Krit is a man, age 32", "").await;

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
    assert!(ids.contains(&consented_id.as_str()));
    assert!(!ids.contains(&private_id.as_str()));
    let consented = result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(result["also_like"].as_array().unwrap())
        .find(|row| row["profile"]["id"] == consented_id)
        .unwrap();
    assert!(!consented.to_string().contains("INTJ"));
}
