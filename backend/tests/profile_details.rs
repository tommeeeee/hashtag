mod common;

use axum::{Router, http::StatusCode};
use common::{create_session as identity, request_json as call, setup_app_and_store as setup};
use serde_json::{Value, json};

async fn save(app: &Router, token: &str, body: Value) -> (StatusCode, Value) {
    call(app, "PUT", "/v1/profile/details", token, Some(body)).await
}

#[tokio::test]
async fn birth_place_lookup_and_birth_details_are_owner_scoped_and_revoke_clears_chart_data() {
    let (app, store) = setup().await;
    let (alice, alice_id) = identity(&store).await;
    let (bob, bob_id) = identity(&store).await;

    let (status, initial) = call(&app, "GET", "/v1/profile/details", &alice, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(initial["age_eligible"], true);
    assert_eq!(initial["details"]["birth_time_precision"], "unknown");

    let (status, places) = call(
        &app,
        "GET",
        "/v1/profile/birth-places?q=New%20York",
        &alice,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(places[0]["id"], "new-york-us");
    assert_eq!(places[0]["time_zone"], "America/New_York");
    assert_eq!(places[0]["latitude"], 40.7128);

    let base = json!({
        "mbti_type":"INFJ",
        "mbti_display_consent":true,
        "mbti_matching_consent":false,
        "birth_date":"2004-10-31",
        "birth_date_precision":"exact",
        "birth_calendar":"gregorian",
        "birth_time_local":"01:30",
        "birth_time_precision":"exact",
        "birth_place_id":"new-york-us",
        "astrology_consent":true
    });
    let (status, error) = save(&app, &alice, base.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(error["error"].as_str().unwrap().contains("occurs twice"));

    let mut resolved = base;
    resolved["dst_occurrence"] = json!("later");
    let (status, result) = save(&app, &alice, resolved).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(
        result["details"]["birth_place"]["time_zone"],
        "America/New_York"
    );
    assert_eq!(result["details"]["birth_utc_offset_seconds"], -18_000);
    assert!(result["details"]["birth_instant_utc"].is_string());
    assert_eq!(result["details"]["mbti_type"], "INFJ");
    assert_eq!(result["age_eligible"], true);

    store
        .put(
            "natal_chart",
            &alice_id,
            &alice_id,
            "",
            json!({"summary_text":"private chart"}),
        )
        .await
        .unwrap();
    store
        .put(
            "birth_chart_revision",
            "chart-revision-1",
            &alice_id,
            "",
            json!({
                "chart_id":"chart-revision-1",
                "facts":[{"key":"western.sun.position","value":33.0}],
                "derived":[{"key":"western.sun.sign","value":"aries"}]
            }),
        )
        .await
        .unwrap();
    store
        .put(
            "birth_chart_revision",
            "bob-chart-revision-1",
            &bob_id,
            "",
            json!({"chart_id":"bob-chart-revision-1","facts":[],"derived":[]}),
        )
        .await
        .unwrap();
    let (status, revoked) = save(
        &app,
        &alice,
        json!({
            "mbti_type":"INFJ",
            "mbti_display_consent":true,
            "mbti_matching_consent":false,
            "birth_date":"2004-10-31",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_precision":"unknown",
            "astrology_consent":false
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    assert_eq!(revoked["details"]["astrology_consent"], false);
    assert_eq!(revoked["details"]["birth_place"], Value::Null);
    assert_eq!(revoked["details"]["birth_time_local"], Value::Null);
    assert_eq!(revoked["details"]["mbti_display_consent"], true);
    assert_eq!(revoked["details"]["mbti_matching_consent"], false);
    assert_eq!(revoked["age_eligible"], true);
    assert!(store.get("natal_chart", &alice_id).await.unwrap().is_none());
    assert!(
        store
            .list("birth_chart_revision", Some(&alice_id))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store
            .list("birth_chart_revision", Some(&bob_id))
            .await
            .unwrap()
            .len(),
        1,
        "revocation must not delete another owner's revisions"
    );

    let (status, bob_details) = call(&app, "GET", "/v1/profile/details", &bob, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bob_details["details"]["mbti_type"], Value::Null);
    assert_ne!(bob_details["details"]["birth_date"], json!("2004-10-31"));
}

#[tokio::test]
async fn buddhist_year_is_normalized_and_approximate_dates_do_not_verify_age() {
    let (app, store) = setup().await;
    let (token, _) = identity(&store).await;
    let (status, result) = save(
        &app,
        &token,
        json!({
            "birth_date":"2543-02-29",
            "birth_date_precision":"exact",
            "birth_calendar":"thai_buddhist"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["details"]["birth_date"], "2000-02-29");
    assert_eq!(result["age_eligible"], true);

    let (status, result) = save(
        &app,
        &token,
        json!({
            "birth_date":"2000-02-29",
            "birth_date_precision":"approximate",
            "birth_calendar":"gregorian"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["age_eligible"], false);
}

#[tokio::test]
async fn changing_birth_details_invalidates_owner_chart_revisions() {
    let (app, store) = setup().await;
    let (token, user_id) = identity(&store).await;
    let initial = json!({
        "birth_date":"1990-04-12",
        "birth_date_precision":"exact",
        "birth_calendar":"gregorian",
        "birth_time_precision":"unknown",
        "astrology_consent":true
    });
    let (status, result) = save(&app, &token, initial).await;
    assert_eq!(status, StatusCode::OK, "{result}");

    store
        .put(
            "birth_chart_revision",
            "chart-revision-1",
            &user_id,
            "",
            json!({"chart_id":"chart-revision-1","facts":[],"derived":[]}),
        )
        .await
        .unwrap();

    let (status, changed) = save(
        &app,
        &token,
        json!({
            "birth_date":"1990-04-13",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_precision":"unknown",
            "astrology_consent":true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(changed["charts_invalidated"], true);
    assert!(
        store
            .list("birth_chart_revision", Some(&user_id))
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn editing_mbti_consent_invalidates_cached_match_results_without_clearing_charts() {
    let (app, store) = setup().await;
    let (token, _) = identity(&store).await;
    let (status, initial) = save(
        &app,
        &token,
        json!({
            "mbti_type":"INFJ",
            "mbti_matching_consent":true,
            "mbti_display_consent":false
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{initial}");

    let (status, updated) = save(
        &app,
        &token,
        json!({
            "mbti_type":"INTJ",
            "mbti_matching_consent":false,
            "mbti_display_consent":false
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["search_results_invalidated"], true);
    assert_eq!(updated["charts_invalidated"], false);
}

#[tokio::test]
async fn astrology_revocation_clears_chart_matching_consent() {
    let (app, store) = setup().await;
    let (token, _) = identity(&store).await;
    let (status, initial) = save(
        &app,
        &token,
        json!({
            "birth_date":"1990-04-12",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "astrology_consent":true,
            "birth_chart_matching_consent":true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{initial}");
    assert_eq!(initial["details"]["birth_chart_matching_consent"], true);

    let (status, revoked) = save(
        &app,
        &token,
        json!({
            "birth_date":"1990-04-12",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "astrology_consent":false,
            "birth_chart_matching_consent":true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    assert_eq!(revoked["details"]["birth_chart_matching_consent"], false);
}
