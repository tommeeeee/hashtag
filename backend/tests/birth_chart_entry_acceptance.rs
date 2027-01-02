//! Acceptance coverage for non-chart search and the synthetic-only chart query.
//! Birth-entry inputs shared with the web E2E suite live in
//! `e2e/fixtures/birth-chart-acceptance.json`.
mod common;

use axum::{http::StatusCode, Router};
use common::{create_session, request_json, setup_app_and_store};
use serde_json::{json, Value};

const MBTI_TYPES: [&str; 16] = [
    "INTJ", "INTP", "ENTJ", "ENTP", "INFJ", "INFP", "ENFJ", "ENFP", "ISTJ", "ISFJ", "ESTJ", "ESFJ",
    "ISTP", "ISFP", "ESTP", "ESFP",
];

async fn onboard(app: &Router, token: &str, self_prompt: &str, partner_prompt: &str) {
    let (status, draft) = request_json(
        app,
        "POST",
        "/v2/persona/extract",
        token,
        Some(json!({
            "self_prompt": self_prompt,
            "partner_prompt": partner_prompt,
            "adult_confirmed": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "extract: {draft}");

    let (status, saved) = request_json(
        app,
        "POST",
        "/v2/persona/confirm",
        token,
        Some(json!({"draft_id": draft["draft_id"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "confirm: {saved}");
}

async fn put_details(app: &Router, token: &str, body: Value) -> (StatusCode, Value) {
    request_json(app, "PUT", "/v1/profile/details", token, Some(body)).await
}

fn result_ids(result: &Value) -> Vec<&str> {
    ["matches", "also_like"]
        .into_iter()
        .flat_map(|key| result[key].as_array().into_iter().flatten())
        .filter_map(|row| row["profile"]["id"].as_str())
        .collect()
}

#[tokio::test]
async fn profile_details_accepts_sixteen_mbti_types_and_null_skip_but_rejects_unknown() {
    let (app, store) = setup_app_and_store().await;
    let (token, _) = create_session(&store).await;

    for mbti in MBTI_TYPES {
        let (status, result) = put_details(
            &app,
            &token,
            json!({
                "mbti_type": mbti,
                "mbti_display_consent": true,
                "mbti_matching_consent": false
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{mbti}: {result}");
        assert_eq!(result["details"]["mbti_type"], mbti);
        assert_eq!(result["details"]["mbti_display_consent"], true);
        assert_eq!(result["details"]["mbti_matching_consent"], false);
    }

    let (status, result) = put_details(
        &app,
        &token,
        json!({
            "mbti_type": null,
            "mbti_display_consent": false,
            "mbti_matching_consent": false
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert!(result["details"]["mbti_type"].is_null());

    let (status, _) = put_details(&app, &token, json!({"mbti_type":"unknown"})).await;
    assert!(status.is_client_error());
}

#[tokio::test]
async fn buddhist_leap_day_is_canonicalized_and_location_time_change_recomputes_dst() {
    let (app, store) = setup_app_and_store().await;
    let (token, _) = create_session(&store).await;

    let (status, result) = put_details(
        &app,
        &token,
        json!({
            "birth_date":"2543-02-29",
            "birth_date_precision":"exact",
            "birth_calendar":"thai_buddhist",
            "birth_time_precision":"unknown"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["details"]["birth_date"], "2000-02-29");
    assert_eq!(result["details"]["birth_date_entered"], "2543-02-29");
    assert_eq!(result["details"]["birth_time_local"], Value::Null);
    assert_eq!(result["details"]["birth_instant_utc"], Value::Null);

    let (status, invalid_leap_day) = put_details(
        &app,
        &token,
        json!({
            "birth_date":"1900-02-29",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{invalid_leap_day}");

    let (status, places) = request_json(
        &app,
        "GET",
        "/v1/profile/birth-places?q=New%20York",
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{places}");
    assert_eq!(places[0]["id"], "new-york-us");
    assert_eq!(places[0]["time_zone"], "America/New_York");

    let (status, gap) = put_details(
        &app,
        &token,
        json!({
            "birth_date":"2004-04-04",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_local":"02:30",
            "birth_time_precision":"exact",
            "birth_place_id":"new-york-us",
            "astrology_consent":true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(gap["error"].as_str().unwrap().contains("does not exist"));

    let ambiguous = json!({
        "birth_date":"2004-10-31",
        "birth_date_precision":"exact",
        "birth_calendar":"gregorian",
        "birth_time_local":"01:30",
        "birth_time_precision":"exact",
        "birth_place_id":"new-york-us",
        "astrology_consent":true
    });
    let (status, message) = put_details(&app, &token, ambiguous.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(message["error"].as_str().unwrap().contains("occurs twice"));

    let mut earlier_input = ambiguous.clone();
    earlier_input["dst_occurrence"] = json!("earlier");
    let (status, earlier) = put_details(&app, &token, earlier_input).await;
    assert_eq!(status, StatusCode::OK, "{earlier}");
    assert_eq!(earlier["details"]["birth_utc_offset_seconds"], -14_400);

    let mut later_input = ambiguous;
    later_input["dst_occurrence"] = json!("later");
    let (status, later) = put_details(&app, &token, later_input).await;
    assert_eq!(status, StatusCode::OK, "{later}");
    assert_eq!(later["details"]["birth_utc_offset_seconds"], -18_000);
    assert_ne!(
        earlier["details"]["birth_instant_utc"],
        later["details"]["birth_instant_utc"]
    );

    let (status, changed_place) = put_details(
        &app,
        &token,
        json!({
            "birth_date":"2004-07-15",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_local":"12:00",
            "birth_time_precision":"exact",
            "birth_place_id":"london-gb",
            "astrology_consent":true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{changed_place}");
    assert_eq!(
        changed_place["details"]["birth_place"]["time_zone"],
        "Europe/London"
    );
    assert_eq!(changed_place["details"]["birth_utc_offset_seconds"], 3_600);
}

#[tokio::test]
async fn birth_record_generates_private_natal_and_bazi_revisions_and_delete_removes_them() {
    let (app, store) = setup_app_and_store().await;
    let (owner, owner_id) = create_session(&store).await;
    let (other, _) = create_session(&store).await;

    let (status, saved_exact) = put_details(
        &app,
        &owner,
        json!({
            "birth_date":"2000-02-29",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_local":"12:00",
            "birth_time_precision":"exact",
            "birth_place_id":"bangkok-th",
            "astrology_consent":true,
            "birth_chart_matching_consent":false
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved_exact}");

    let (status, charts) = request_json(&app, "POST", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{charts}");
    assert_eq!(charts["western"]["system"], "western.natal");
    assert_eq!(charts["bazi"]["system"], "bazi.four-pillars");
    assert_eq!(charts["matrix"]["system"], "matrix.arcana");
    for chart in [&charts["western"], &charts["bazi"], &charts["matrix"]] {
        assert_eq!(chart["subject_ref"], owner_id);
        assert_eq!(chart["review"]["status"], "pending");
        assert_eq!(chart["consent"]["use_for_matching"], false);
        assert!(chart["facts"]
            .as_array()
            .is_some_and(|facts| !facts.is_empty()));
        assert!(chart["derived"]
            .as_array()
            .is_some_and(|facts| !facts.is_empty()));
        assert_eq!(chart["source"]["kind"], "profile_details");
    }
    assert_eq!(charts["matrix"]["consent"]["astrology_consent"], true);
    assert_eq!(charts["matrix"]["consent"]["use_for_matching"], false);
    assert!(charts["western"]["facts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|fact| fact["key"] == "western.sun.position"));
    assert!(charts["bazi"]["facts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|fact| fact["key"] == "bazi.hour_pillar"));

    let (status, saved_unknown) = put_details(
        &app,
        &owner,
        json!({
            "birth_date":"2000-02-29",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_precision":"unknown",
            "birth_place_id":"bangkok-th",
            "astrology_consent":true,
            "birth_chart_matching_consent":false
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved_unknown}");

    let (status, date_only) = request_json(&app, "POST", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{date_only}");
    assert_eq!(date_only["western"]["context"]["time_precision"], "unknown");
    assert!(date_only["western"]["uncertainties"]
        .as_array()
        .unwrap()
        .iter()
        .any(|text| text.as_str().unwrap().contains("Birth time is unknown")));
    assert!(date_only["bazi"]["facts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|fact| fact["key"] == "bazi.hour_pillar" && fact["status"] == "unknown"));

    let (status, owner_charts) =
        request_json(&app, "GET", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{owner_charts}");
    assert_eq!(
        owner_charts["western"]["chart_id"],
        date_only["western"]["chart_id"]
    );
    assert_eq!(
        owner_charts["bazi"]["chart_id"],
        date_only["bazi"]["chart_id"]
    );
    let (status, other_charts) =
        request_json(&app, "GET", "/v1/profile/charts", &other, None).await;
    assert_eq!(status, StatusCode::OK, "{other_charts}");
    assert!(other_charts["western"].is_null());
    assert!(other_charts["bazi"].is_null());
    assert!(other_charts["matrix"].is_null());

    let (status, cleared) = request_json(&app, "DELETE", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{cleared}");
    let (status, after_delete) =
        request_json(&app, "GET", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{after_delete}");
    assert!(after_delete["western"].is_null());
    assert!(after_delete["bazi"].is_null());
    assert!(after_delete["matrix"].is_null());
    assert!(store
        .list("birth_chart_revision", Some(&owner_id))
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn matrix_arcana_uses_birth_date_without_place_and_ignores_time_timezone_and_mbti() {
    let (app, store) = setup_app_and_store().await;
    let (owner, owner_id) = create_session(&store).await;
    let (status, saved_date_only) = put_details(
        &app,
        &owner,
        json!({
            "birth_date":"1999-11-25",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_precision":"unknown",
            "astrology_consent":true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved_date_only}");

    let (status, date_only) = request_json(&app, "POST", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{date_only}");
    assert_eq!(date_only["western"], Value::Null);
    assert_eq!(date_only["bazi"], Value::Null);
    assert_eq!(date_only["matrix"]["system"], "matrix.arcana");
    assert_eq!(date_only["matrix"]["subject_ref"], owner_id);
    assert_eq!(date_only["matrix"]["consent"]["astrology_consent"], true);
    assert_eq!(date_only["matrix"]["consent"]["use_for_matching"], false);
    assert_eq!(
        date_only["matrix"]["matrix"]["life_path"]["reduction"]["steps"],
        json!([37, 10, 1])
    );
    assert_eq!(
        date_only["matrix"]["matrix"]["points"],
        json!({
            "a":{"value":7,"reduction":{"input":25,"steps":[25,7]}},
            "b":{"value":11,"reduction":{"input":11,"steps":[11]}},
            "c":{"value":10,"reduction":{"input":28,"steps":[28,10]}},
            "d":{"value":10,"reduction":{"input":28,"steps":[28,10]}},
            "e":{"value":11,"reduction":{"input":38,"steps":[38,11]}}
        })
    );
    assert_eq!(date_only["matrix"]["matrix"]["lines"]["k1"]["value"], 10);
    assert_eq!(
        date_only["matrix"]["matrix"]["featured_arcana_1_to_10"],
        json!([10, 7, 4])
    );

    let (status, saved_with_time) = put_details(
        &app,
        &owner,
        json!({
            "birth_date":"1999-11-25",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_local":"00:00",
            "birth_time_precision":"exact",
            "birth_place_id":"bangkok-th",
            "astrology_consent":true,
            "mbti_type":"INTJ"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved_with_time}");
    let (status, with_time) = request_json(&app, "POST", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{with_time}");
    assert_eq!(with_time["matrix"]["matrix"], date_only["matrix"]["matrix"]);

    let (status, saved_different_time) = put_details(
        &app,
        &owner,
        json!({
            "birth_date":"1999-11-25",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_local":"12:00",
            "birth_time_precision":"exact",
            "birth_place_id":"bangkok-th",
            "astrology_consent":true,
            "mbti_type":"INTJ"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved_different_time}");
    let (status, different_time) =
        request_json(&app, "POST", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{different_time}");
    assert_eq!(
        different_time["matrix"]["matrix"],
        date_only["matrix"]["matrix"]
    );

    let (status, saved_other_context) = put_details(
        &app,
        &owner,
        json!({
            "birth_date":"1999-11-25",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_local":"12:00",
            "birth_time_precision":"exact",
            "birth_place_id":"london-gb",
            "astrology_consent":true,
            "mbti_type":"INTJ"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved_other_context}");
    let (status, other_context) =
        request_json(&app, "POST", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{other_context}");
    assert_eq!(
        other_context["matrix"]["matrix"],
        date_only["matrix"]["matrix"]
    );

    let (status, saved_other_mbti) = put_details(
        &app,
        &owner,
        json!({
            "birth_date":"1999-11-25",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_local":"12:00",
            "birth_time_precision":"exact",
            "birth_place_id":"london-gb",
            "astrology_consent":true,
            "mbti_type":"ENFP",
            "birth_chart_matching_consent":true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved_other_mbti}");
    let (status, other_mbti) = request_json(&app, "POST", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{other_mbti}");
    assert_eq!(
        other_mbti["matrix"]["matrix"],
        date_only["matrix"]["matrix"]
    );
    assert_eq!(
        other_mbti["matrix"]["rule_metadata"]["id"],
        "hashtag-matrix-v1"
    );
    assert_eq!(other_mbti["matrix"]["consent"]["use_for_matching"], true);
    assert_eq!(
        other_mbti["matrix"]["arcana_catalog"]
            .as_array()
            .unwrap()
            .len(),
        22
    );
}

#[tokio::test]
async fn revoking_astrology_consent_purges_structured_chart_revisions() {
    let (app, store) = setup_app_and_store().await;
    let (owner, owner_id) = create_session(&store).await;
    let (status, saved) = put_details(
        &app,
        &owner,
        json!({
            "birth_date":"1990-01-15",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_precision":"unknown",
            "birth_place_id":"new-york-us",
            "astrology_consent":true,
            "birth_chart_matching_consent":true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");

    let (status, charts) = request_json(&app, "POST", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{charts}");
    assert_eq!(
        store
            .list("birth_chart_revision", Some(&owner_id))
            .await
            .unwrap()
            .len(),
        3
    );

    let (status, revoked) = put_details(
        &app,
        &owner,
        json!({
            "birth_date":"1990-01-15",
            "birth_date_precision":"exact",
            "birth_calendar":"gregorian",
            "birth_time_precision":"unknown",
            "astrology_consent":false
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    assert_eq!(revoked["astrology_data_cleared"], true);
    assert!(store
        .list("birth_chart_revision", Some(&owner_id))
        .await
        .unwrap()
        .is_empty());
    let (status, after_revoke) =
        request_json(&app, "GET", "/v1/profile/charts", &owner, None).await;
    assert_eq!(status, StatusCode::OK, "{after_revoke}");
    assert!(after_revoke["western"].is_null());
    assert!(after_revoke["bazi"].is_null());
    assert!(after_revoke["matrix"].is_null());
}

#[tokio::test]
async fn non_chart_search_still_works_and_chart_query_does_not_invent_evidence_or_scores() {
    std::env::set_var("PERSONA_AI_MODE", "local");
    std::env::set_var("REAL_EMBEDDINGS", "true");
    std::env::set_var("AI_BASE_URL", "http://127.0.0.1:1");
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;

    onboard(&app, &viewer, "ชื่อ Mali ผู้หญิง อายุ29", "ต้องเป็นผู้ชาย").await;
    onboard(&app, &candidate, "ชื่อ Arun ผู้ชาย อายุ30", "").await;

    let normal = request_json(&app, "POST", "/v2/matches", &viewer, None).await;
    assert_eq!(normal.0, StatusCode::OK, "non-chart search: {}", normal.1);
    assert!(
        result_ids(&normal.1).contains(&candidate_id.as_str()),
        "chart-free candidate should remain searchable: {}",
        normal.1
    );
    assert!(normal.1["matches"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(normal.1["also_like"].as_array().into_iter().flatten())
        .all(|row| row["match_percent"].is_null()));

    let fixture: Value = serde_json::from_str(include_str!(
        "../../e2e/fixtures/birth-chart-acceptance.json"
    ))
    .expect("shared acceptance fixture is valid JSON");
    let synthetic = &fixture["synthetic_only_query"];
    assert_eq!(synthetic["text"], "หนุ่มตี๋จบจุฬา INTJ ดวงเข้ากันทั้งปาจื้อกับ Natal");
    assert_eq!(synthetic["synthetic"], true);
    assert_eq!(synthetic["partner_evidence"], json!([]));
    assert!(synthetic["pair_evaluation"].is_null());
    assert!(synthetic["match_score"].is_null());

    let (status, response) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt": synthetic["text"]})),
    )
    .await;
    assert!(
        status.is_client_error()
            || (result_ids(&response).is_empty()
                && response["matches"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .chain(response["also_like"].as_array().into_iter().flatten())
                    .all(|row| row["match_percent"].is_null())),
        "without chart evidence the must-chart request must abstain instead of making a scored match: {response}"
    );
}
