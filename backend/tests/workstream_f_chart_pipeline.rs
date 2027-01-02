//! Dedicated chart-first integration tests.
//! Profiles enter through OTP + persona extract/confirm, and charts only through the
//! saved birth-details and production chart-generation endpoints.
mod common;

use axum::http::StatusCode;
use common::{authenticate_phone, request_json, setup_app_and_store};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

static PHONE_SEQUENCE: AtomicUsize = AtomicUsize::new(10_000_000);

async fn onboard_member(
    app: &axum::Router,
    store: &hastag_api::store::Store,
    name: &str,
    self_description: &str,
    partner_description: &str,
) -> (String, String) {
    let phone = format!("+668{:08}", PHONE_SEQUENCE.fetch_add(1, Ordering::Relaxed));
    let (token, user_id) = authenticate_phone(app, store, &phone).await;
    let (details_status, details) =
        save_birth_details(app, &token, Some("2000-01-01"), None, false, false).await;
    assert_eq!(
        details_status,
        StatusCode::OK,
        "synthetic onboarding birth details for {name}: {details}"
    );
    let (status, draft) = request_json(
        app,
        "POST",
        "/v2/persona/extract",
        &token,
        Some(json!({
            "self_prompt": format!("{self_description} Synthetic name: {name}."),
            "partner_prompt": partner_description,
            "adult_confirmed": true
        })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "persona extract for {name}: {draft}"
    );
    let (status, confirmed) = request_json(
        app,
        "POST",
        "/v2/persona/confirm",
        &token,
        Some(json!({"draft_id": draft["draft_id"]})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "persona confirmation for {name}: {confirmed}"
    );
    (token, user_id)
}

async fn save_birth_details(
    app: &axum::Router,
    token: &str,
    date: Option<&str>,
    local_time: Option<&str>,
    astrology_consent: bool,
    chart_matching_consent: bool,
) -> (StatusCode, Value) {
    let (status, value) = request_json(
        app,
        "PUT",
        "/v1/profile/details",
        token,
        Some(json!({
            "birth_date": date,
            "birth_date_precision": if date.is_some() { "exact" } else { "unknown" },
            "birth_calendar": "gregorian",
            "birth_time_local": local_time,
            "birth_time_precision": if local_time.is_some() { "exact" } else { "unknown" },
            "birth_place_id": astrology_consent.then_some("new-york-us"),
            "astrology_consent": astrology_consent,
            "birth_chart_matching_consent": astrology_consent && chart_matching_consent
        })),
    )
    .await;
    (status, value)
}

async fn generate_charts(app: &axum::Router, token: &str) -> (StatusCode, Value) {
    request_json(app, "POST", "/v1/profile/charts", token, None).await
}

#[tokio::test]
async fn real_onboarding_generates_owner_scoped_charts_without_unknown_time_facts() {
    let (app, store) = setup_app_and_store().await;
    let (token, owner_id) = onboard_member(
        &app,
        &store,
        "Golden",
        "I am a 27 year old woman in Thailand who likes coffee.",
        "",
    )
    .await;
    let (status, saved) =
        save_birth_details(&app, &token, Some("1999-11-25"), None, true, true).await;
    assert_eq!(status, StatusCode::OK, "{saved}");

    let (status, charts) = generate_charts(&app, &token).await;
    assert_eq!(status, StatusCode::OK, "{charts}");
    assert_eq!(charts["western"]["system"], "western.natal");
    assert_eq!(charts["bazi"]["system"], "bazi.four-pillars");
    for chart in [&charts["western"], &charts["bazi"]] {
        assert_eq!(chart["subject_ref"], owner_id);
        assert_eq!(chart["source"]["birth_date"], "1999-11-25");
        assert_eq!(chart["consent"]["use_for_matching"], true);
        assert_eq!(chart["review"]["status"], "pending");
        assert!(!chart["facts"].as_array().unwrap().is_empty());
        assert!(!chart["derived"].as_array().unwrap().is_empty());
    }
    assert_eq!(charts["western"]["context"]["time_precision"], "unknown");
    assert!(charts["western"]["facts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|fact| fact["key"] == "western.moon.position" && fact["status"] == "unknown"));
    assert!(!charts["western"]["facts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|fact| fact["key"] == "western.ascendant.position"));
    assert!(charts["bazi"]["facts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|fact| fact["key"] == "bazi.hour_pillar" && fact["status"] == "unknown"));

    let (status, reloaded) = request_json(&app, "GET", "/v1/profile/charts", &token, None).await;
    assert_eq!(status, StatusCode::OK, "{reloaded}");
    assert_eq!(
        reloaded["western"]["chart_id"],
        charts["western"]["chart_id"]
    );
    assert_eq!(reloaded["bazi"]["chart_id"], charts["bazi"]["chart_id"]);
}

#[tokio::test]
async fn missing_birth_date_cannot_generate_or_persist_charts() {
    let (app, store) = setup_app_and_store().await;
    let (token, _) = onboard_member(&app, &store, "NoDate", "I am an adult.", "").await;
    let (status, saved) = save_birth_details(&app, &token, None, None, true, true).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["details"]["birth_date"], Value::Null);

    let (status, error) = generate_charts(&app, &token).await;
    assert!(status.is_client_error(), "{error}");
    let (status, charts) = request_json(&app, "GET", "/v1/profile/charts", &token, None).await;
    assert_eq!(status, StatusCode::OK, "{charts}");
    assert!(charts["western"].is_null());
    assert!(charts["bazi"].is_null());
}

#[tokio::test]
async fn transition_midnight_uses_local_birth_date_and_iana_offset() {
    let (app, store) = setup_app_and_store().await;
    let (token, _) = onboard_member(&app, &store, "Midnight", "I am an adult.", "").await;
    let (status, saved) =
        save_birth_details(&app, &token, Some("2000-04-02"), Some("00:00"), true, false).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["details"]["birth_date"], "2000-04-02");
    assert_eq!(
        saved["details"]["birth_place"]["time_zone"],
        "America/New_York"
    );
    assert_eq!(saved["details"]["birth_utc_offset_seconds"], -18_000);
    assert_eq!(
        saved["details"]["birth_instant_utc"],
        "2000-04-02T05:00:00Z"
    );

    let (status, charts) = generate_charts(&app, &token).await;
    assert_eq!(status, StatusCode::OK, "{charts}");
    assert_eq!(charts["western"]["source"]["birth_date"], "2000-04-02");
    assert_eq!(charts["bazi"]["source"]["birth_date"], "2000-04-02");
}

#[tokio::test]
async fn changed_birth_date_invalidates_revisions_and_revocation_purges_owner_charts() {
    let (app, store) = setup_app_and_store().await;
    let (token, owner_id) = onboard_member(&app, &store, "Revision", "I am an adult.", "").await;
    let (status, saved) =
        save_birth_details(&app, &token, Some("2000-01-01"), Some("07:00"), true, true).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (status, first) = generate_charts(&app, &token).await;
    assert_eq!(status, StatusCode::OK, "{first}");

    let (status, changed) =
        save_birth_details(&app, &token, Some("2000-02-14"), Some("07:00"), true, true).await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(changed["charts_invalidated"], true);
    let (status, cleared) = request_json(&app, "GET", "/v1/profile/charts", &token, None).await;
    assert_eq!(status, StatusCode::OK, "{cleared}");
    assert!(cleared["western"].is_null());
    assert!(cleared["bazi"].is_null());

    let (status, second) = generate_charts(&app, &token).await;
    assert_eq!(status, StatusCode::OK, "{second}");
    assert_eq!(second["western"]["source"]["birth_date"], "2000-02-14");
    assert_eq!(second["bazi"]["source"]["birth_date"], "2000-02-14");
    assert_ne!(first["western"]["chart_id"], second["western"]["chart_id"]);

    let (status, revoked) =
        save_birth_details(&app, &token, Some("2000-02-14"), None, false, false).await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    assert_eq!(revoked["astrology_data_cleared"], true);
    assert_eq!(revoked["details"]["birth_date"], "2000-02-14");
    assert_eq!(revoked["details"]["birth_chart_matching_consent"], false);
    assert!(store
        .list("birth_chart_revision", Some(&owner_id))
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
#[ignore = "requires structured matching to consume generated chart revisions; enable after that pipeline is integrated"]
async fn consented_real_chart_pairs_cover_compatibility_preferences_and_zero_eligibility() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = onboard_member(
        &app,
        &store,
        "PairViewer",
        "I am a 28 year old woman in Thailand who likes coffee and reading.",
        "I want a man whose birth chart is compatible.",
    )
    .await;
    let (strong_candidate, strong_id) = onboard_member(
        &app,
        &store,
        "SameProfile",
        "I am a 30 year old man in Thailand who likes coffee and reading.",
        "I want a woman who likes coffee.",
    )
    .await;
    let (non_reciprocal, non_reciprocal_id) = onboard_member(
        &app,
        &store,
        "NonReciprocal",
        "I am a 30 year old man in Thailand who likes coffee.",
        "I want a woman who likes hiking.",
    )
    .await;
    let (different_chart, different_chart_id) = onboard_member(
        &app,
        &store,
        "SameProfile",
        "I am a 30 year old man in Thailand who likes coffee and reading.",
        "I want a woman who likes coffee.",
    )
    .await;
    let (different_preference, different_preference_id) = onboard_member(
        &app,
        &store,
        "SameProfile",
        "I am a 30 year old man in Thailand who likes coffee and reading.",
        "I want a woman who likes reading.",
    )
    .await;
    let (no_chart_consent, no_consent_id) = onboard_member(
        &app,
        &store,
        "NoChartConsent",
        "I am a 30 year old man in Thailand who likes coffee.",
        "I want a woman who likes coffee.",
    )
    .await;

    let mut generated = std::collections::HashMap::<String, Value>::new();
    for (token, date, consent) in [
        (&viewer, "1999-11-25", true),
        (&strong_candidate, "2000-01-01", true),
        (&different_chart, "1990-04-15", true),
        (&different_preference, "2000-01-01", true),
        (&no_chart_consent, "2000-01-01", false),
        (&non_reciprocal, "2000-01-01", true),
    ] {
        let (status, saved) =
            save_birth_details(&app, token, Some(date), Some("07:00"), true, consent).await;
        assert_eq!(status, StatusCode::OK, "{saved}");
        let (status, charts) = generate_charts(&app, token).await;
        assert_eq!(status, StatusCode::OK, "{charts}");
        generated.insert(token.to_string(), charts);
    }
    assert_eq!(
        generated[&strong_candidate]["western"]["facts"],
        generated[&different_preference]["western"]["facts"],
        "same exact birth inputs must produce the same engine facts"
    );
    assert_ne!(
        generated[&strong_candidate]["western"]["facts"],
        generated[&different_chart]["western"]["facts"],
        "same synthetic profile with a different birth input must change engine facts"
    );

    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"birth chart compatibility"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    let returned = ["matches", "also_like"]
        .into_iter()
        .flat_map(|key| result[key].as_array().into_iter().flatten())
        .collect::<Vec<_>>();
    let score_for = |id: &str| {
        returned
            .iter()
            .find(|row| row["profile"]["id"] == id)
            .and_then(|row| row["match_percent"].as_f64())
    };
    let strong_score = score_for(&strong_id).expect("consented real chart candidate is returned");
    let changed_chart_score =
        score_for(&different_chart_id).expect("changed real chart candidate is returned");
    let changed_preference_score =
        score_for(&different_preference_id).expect("changed preference candidate is returned");
    assert_ne!(strong_score, changed_chart_score);
    assert_ne!(strong_score, changed_preference_score);
    assert!(!returned
        .iter()
        .any(|row| row["profile"]["id"] == no_consent_id));
    assert!(!returned
        .iter()
        .any(|row| row["profile"]["id"] == non_reciprocal_id));
    assert!(!result.to_string().contains("1999-11-25"));
    assert!(!result.to_string().contains("2000-01-01"));
    assert!(!result.to_string().contains("1990-04-15"));

    for token in [
        &strong_candidate,
        &different_chart,
        &different_preference,
        &no_chart_consent,
        &non_reciprocal,
    ] {
        let (status, saved) =
            save_birth_details(&app, token, Some("2000-01-01"), None, true, false).await;
        assert_eq!(status, StatusCode::OK, "{saved}");
    }
    let (status, no_eligible) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":"birth chart compatibility"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{no_eligible}");
    assert!(no_eligible["matches"].as_array().unwrap().is_empty());
    assert!(no_eligible["also_like"].as_array().unwrap().is_empty());
}

#[tokio::test]
#[ignore = "requires the production Matrix/Arcana engine and chart-first response contract"]
async fn matrix_arcana_are_calculated_from_birth_date_without_birth_time() {
    let (app, store) = setup_app_and_store().await;
    let (token, _) = onboard_member(
        &app,
        &store,
        "ArcanaGolden",
        "I am a 27 year old woman in Thailand.",
        "",
    )
    .await;
    let (status, saved) =
        save_birth_details(&app, &token, Some("1999-11-25"), None, true, false).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (status, charts) = generate_charts(&app, &token).await;
    assert_eq!(status, StatusCode::OK, "{charts}");

    let matrix = charts["matrix_arcana"]
        .as_object()
        .expect("production chart engine returns Matrix/Arcana facts");
    assert_eq!(matrix["rules_version"], "hashtag-matrix-v1");
    assert_eq!(matrix["life_path"]["reductions"], json!([37, 10, 1]));
    assert_eq!(
        matrix["positions"],
        json!({"A":7,"B":11,"C":10,"D":10,"E":11})
    );
    assert_eq!(matrix["karmic_tail"], json!([10, 21, 4]));
    assert_eq!(matrix["money_line"], json!([21, 4]));
    assert_eq!(matrix["love_line"], json!([21, 4]));
    assert_eq!(charts["western"]["context"]["time_precision"], "unknown");
    assert!(charts["bazi"]["facts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|fact| fact["key"] == "bazi.hour_pillar" && fact["status"] == "unknown"));

    let (partner, _) = onboard_member(
        &app,
        &store,
        "ArcanaPartner",
        "I am a 26 year old adult in Thailand.",
        "",
    )
    .await;
    let (status, saved) =
        save_birth_details(&app, &partner, Some("2000-02-14"), None, true, false).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (status, partner_charts) = generate_charts(&app, &partner).await;
    assert_eq!(status, StatusCode::OK, "{partner_charts}");
    assert_eq!(
        partner_charts["matrix_arcana"]["positions"],
        json!({"A":14,"B":2,"C":2,"D":18,"E":9})
    );
}
