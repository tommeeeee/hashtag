mod common;

use axum::{http::StatusCode, Router};
use common::{authenticate_phone, request_json as request, setup, setup_app_and_store};
use hastag_api::{
    application::ports::{MatchHistoryPort, OutboxStorePort},
    domain::entities::{NotificationItem, OutboxEvent},
    domain::match_history::MatchImpression,
};
use serde_json::{json, Value};
use uuid::Uuid;

async fn register(app: &Router, email: &str) -> (String, String) {
    let (status, value) = request(
        app,
        "POST",
        "/v1/auth/register",
        "",
        Some(json!({"email":email,"password":"Synthetic-test-password-42"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    (
        value["token"].as_str().unwrap().into(),
        value["user_id"].as_str().unwrap().into(),
    )
}

fn profile(name: &str, gender: &str, country: &str) -> Value {
    json!({
        "display_name": name,
        "status": "Financially independent, private detail",
        "education": "University",
        "birth_date": "1995-06-15",
        "gender": gender,
        "occupation": "Designer",
        "hobbies": ["hiking", "coffee", "art"],
        "preferences": "Kind person and a serious relationship",
        "country": country,
        "birth_chart": "PRIVATE birth chart notes"
    })
}

async fn save(app: &Router, token: &str, p: Value) {
    let (status, value) = request(app, "PUT", "/v1/profile", token, Some(p)).await;
    assert_eq!(status, StatusCode::OK, "{value}");
}

#[tokio::test]
async fn chart_clear_removes_legacy_profile_chart_and_survives_reload() {
    let (app, store) = setup_app_and_store().await;
    let (token, id) = register(&app, "chart-clear@example.test").await;
    let (other_token, other_id) = common::create_session(&store).await;

    let mut viewer_profile = profile("Chart User", "female", "Thailand");
    viewer_profile["astrology_consent"] = json!(true);
    save(&app, &token, viewer_profile).await;
    let mut candidate_profile = profile("Chart Candidate", "male", "Thailand");
    candidate_profile["birth_date"] = json!("1996-06-10");
    candidate_profile["hobbies"] = json!(["coffee"]);
    candidate_profile["astrology_consent"] = json!(true);
    save(&app, &other_token, candidate_profile).await;

    let (save_status, saved) = request(
        &app,
        "POST",
        "/v2/persona/chart",
        &token,
        Some(json!({"signs":["Leo","Taurus","Cancer","Pisces","Libra"]})),
    )
    .await;
    assert_eq!(save_status, StatusCode::OK, "{saved}");

    let prompt = "male in Thailand who likes coffee";
    let (search_status, first_search) = request(
        &app,
        "POST",
        "/v1/matches",
        &token,
        Some(json!({"prompt":prompt})),
    )
    .await;
    assert_eq!(search_status, StatusCode::OK, "{first_search}");
    let first_candidate = first_search["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["profile"]["id"] == other_id)
        .expect("opted-in candidate must be returned");
    assert!(first_candidate["reason"]
        .as_str()
        .unwrap()
        .contains("Astrology & Birth Chart"));

    let search_id = Uuid::new_v4();
    let timestamp = chrono::Utc::now();
    store
        .record(&[
            MatchImpression::new(
                &id,
                "candidate",
                search_id,
                json!({"match_explanation":{"birth_chart":{"text":"PRIVATE_CHART_SNAPSHOT_CANARY"}}}),
                timestamp,
            ),
            MatchImpression::new(
                &other_id,
                &id,
                Uuid::new_v4(),
                json!({"match_explanation":{"birth_chart":{"text":"PRIVATE_CHART_SNAPSHOT_CANARY"}}}),
                timestamp,
            ),
        ])
        .await
        .unwrap();
    let history_before_clear = request(&app, "GET", "/v2/match-history", &token, None)
        .await
        .1;
    assert_eq!(history_before_clear["count"], 1);
    assert!(
        !history_before_clear
            .to_string()
            .contains("PRIVATE_CHART_SNAPSHOT_CANARY"),
        "legacy chart evidence must be redacted from history reads"
    );
    assert_eq!(
        request(&app, "GET", "/v2/match-history", &other_token, None)
            .await
            .1["count"],
        1
    );

    let profile_after_save = request(&app, "GET", "/v1/profile", &token, None).await.1;
    assert_eq!(
        profile_after_save["birth_chart"].as_str(),
        saved["birth_chart"].as_str(),
        "{profile_after_save}"
    );

    let (clear_status, cleared) = request(&app, "DELETE", "/v2/persona/chart", &token, None).await;
    assert_eq!(clear_status, StatusCode::OK, "{cleared}");
    assert_eq!(cleared["cleared"], true);

    let reloaded = request(&app, "GET", "/v1/profile", &token, None).await.1;
    assert!(
        reloaded["birth_chart"].is_null(),
        "cleared chart remained in profile reload: {reloaded}"
    );

    let reloaded_persona = request(&app, "GET", "/v2/persona", &token, None).await.1;
    assert!(
        reloaded_persona.get("birth_chart_summary").is_none()
            || reloaded_persona["birth_chart_summary"].is_null(),
        "cleared chart remained in persona reload: {reloaded_persona}"
    );
    assert_eq!(
        request(&app, "GET", "/v2/match-history", &token, None)
            .await
            .1["count"],
        0,
        "clearing a chart must invalidate snapshots created while it was enabled"
    );
    assert_eq!(
        request(&app, "GET", "/v2/match-history", &other_token, None)
            .await
            .1["count"],
        0,
        "clearing a chart must invalidate snapshots that contain the profile as a candidate"
    );
    let (search_status, after_clear) = request(
        &app,
        "POST",
        "/v1/matches",
        &token,
        Some(json!({"prompt":prompt})),
    )
    .await;
    assert_eq!(search_status, StatusCode::OK, "{after_clear}");
    let cleared_candidate = after_clear["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["profile"]["id"] == other_id)
        .expect("candidate must still be searchable after chart clear");
    assert!(
        !cleared_candidate["reason"]
            .as_str()
            .unwrap()
            .contains("Astrology"),
        "clearing chart consent must disable DOB-based scoring and bypass cached results: {after_clear}"
    );
}

#[tokio::test]
async fn phone_otp_authentication_flow_rate_limit_lockout_and_single_use() {
    let (app, _store) = setup_app_and_store().await;
    let phone = "+12025550101";

    // 1. Request OTP
    let (status, req_res) = request(
        &app,
        "POST",
        "/v1/auth/otp/request",
        "",
        Some(json!({"phone": phone})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{req_res}");
    assert_eq!(req_res["status"], "sent");
    assert_eq!(req_res["cooldown_sec"], 60);

    // 2. Verify cooldown rate limiting on immediate consecutive request
    let (rate_status, rate_res) = request(
        &app,
        "POST",
        "/v1/auth/otp/request",
        "",
        Some(json!({"phone": phone})),
    )
    .await;
    assert!(
        rate_status == StatusCode::CONFLICT || rate_status == StatusCode::TOO_MANY_REQUESTS,
        "Expected cooldown rate limit, got {rate_status}: {rate_res}"
    );

    // 3. Verify failure on invalid OTP code
    let (bad_status, bad_res) = request(
        &app,
        "POST",
        "/v1/auth/otp/verify",
        "",
        Some(json!({"phone": phone, "code": "000000"})),
    )
    .await;
    assert_eq!(bad_status, StatusCode::UNAUTHORIZED, "{bad_res}");

    // 4. Verify verify-attempt lockout (attempts 2 through 5)
    for _ in 0..4 {
        let (attempt_status, _) = request(
            &app,
            "POST",
            "/v1/auth/otp/verify",
            "",
            Some(json!({"phone": phone, "code": "000000"})),
        )
        .await;
        assert!(
            attempt_status == StatusCode::UNAUTHORIZED || attempt_status == StatusCode::FORBIDDEN,
            "Got {attempt_status}"
        );
    }

    // 5th failed attempt should trigger lockout
    let (lockout_status, lockout_res) = request(
        &app,
        "POST",
        "/v1/auth/otp/verify",
        "",
        Some(json!({"phone": phone, "code": "000000"})),
    )
    .await;
    assert_eq!(
        lockout_status,
        StatusCode::FORBIDDEN,
        "Expected lockout, got {lockout_res}"
    );

    // 5. Test successful verification and single-use with a fresh phone number
    let phone_valid = "+12025550102";
    let (req2_status, req2_res) = request(
        &app,
        "POST",
        "/v1/auth/otp/request",
        "",
        Some(json!({"phone": phone_valid})),
    )
    .await;
    assert_eq!(req2_status, StatusCode::OK);

    let valid_code = req2_res["demo_code"]
        .as_str()
        .expect("demo challenge returns OTP");

    let (succ_status, succ_res) = request(
        &app,
        "POST",
        "/v1/auth/otp/verify",
        "",
        Some(json!({"phone": phone_valid, "code": valid_code})),
    )
    .await;
    assert_eq!(succ_status, StatusCode::OK, "{succ_res}");
    assert!(succ_res["token"].as_str().is_some());
    assert_eq!(succ_res["user"]["phone"], phone_valid);

    // 6. Verify single-use validation (reusing the same code must fail)
    let (reuse_status, reuse_res) = request(
        &app,
        "POST",
        "/v1/auth/otp/verify",
        "",
        Some(json!({"phone": phone_valid, "code": valid_code})),
    )
    .await;
    assert_eq!(
        reuse_status,
        StatusCode::UNAUTHORIZED,
        "Reusing consumed OTP code should fail: {reuse_res}"
    );
}

#[tokio::test]
async fn notification_and_outbox_flow_persistence_and_read_state() {
    let (app, store) = setup_app_and_store().await;

    // Authenticate two distinct users via Phone+OTP
    let (token_a, id_a) = authenticate_phone(&app, &store, "+12025550110").await;
    let (token_b, id_b) = authenticate_phone(&app, &store, "+12025550111").await;
    assert_ne!(
        id_a, id_b,
        "Distinct authenticated users must receive distinct UUIDs"
    );

    // Save full adult profiles
    save(&app, &token_a, profile("SenderAlice", "female", "Thailand")).await;
    save(&app, &token_b, profile("RecipientBob", "male", "Thailand")).await;

    // Trigger interest from User A to User B
    let (int_status, int_res) = request(
        &app,
        "POST",
        "/v1/interests",
        &token_a,
        Some(json!({"recipient_id": id_b})),
    )
    .await;
    assert_eq!(int_status, StatusCode::OK, "{int_res}");
    assert_eq!(int_res["status"], "pending");

    // Verify Notification is stored in DB and queryable by User B
    let (notif_status, notif_res) =
        request(&app, "GET", "/api/notifications", &token_b, None).await;
    assert_eq!(notif_status, StatusCode::OK, "{notif_res}");
    let items: Vec<NotificationItem> = serde_json::from_value(notif_res.clone())
        .expect("Notification response must match Vec<NotificationItem>");
    assert!(
        !items.is_empty(),
        "User B must receive a notification item in DB: {notif_res}"
    );
    let notif = &items[0];
    assert!(notif.read_at.is_none(), "New notification must be unread");
    assert!(!notif.title.is_empty(), "Notification must have a title");

    // Verify Outbox Event was transactionally persisted (in outbox_events table or records store)
    // The running relay may have processed the event already; durable history remains.
    use sea_orm::{ConnectionTrait, Statement};
    let persisted = store
        .db
        .query_one(Statement::from_string(
            store.db.get_database_backend(),
            "SELECT COUNT(*) AS count FROM outbox_events",
        ))
        .await
        .unwrap()
        .unwrap();
    assert!(
        persisted.try_get::<i64>("", "count").unwrap() >= 1,
        "The transactional outbox must retain the event"
    );

    // Verify OutboxStorePort enqueue and processing lifecycle transition
    let test_agg_id = Uuid::new_v4();
    let test_event = OutboxEvent::new(
        "interest",
        test_agg_id,
        "interest.created",
        json!({"interest_id": test_agg_id.to_string()}),
    );
    store
        .enqueue_outbox_event(&test_event)
        .await
        .expect("Enqueueing outbox event must succeed");

    let pending_after_enqueue = store
        .fetch_pending_outbox_events(50)
        .await
        .expect("Fetching pending outbox events must succeed");
    assert!(
        !pending_after_enqueue.is_empty(),
        "Pending outbox events must not be empty after enqueue"
    );

    let event_to_process = pending_after_enqueue
        .iter()
        .find(|e| e.id == test_event.id)
        .expect("Enqueued event must be present in pending outbox");
    assert!(
        event_to_process.processed_at.is_none(),
        "Pending outbox event must not be processed yet"
    );

    // Verify Outbox Event processing transition
    store
        .mark_outbox_event_processed(event_to_process.id)
        .await
        .expect("Marking outbox event processed must succeed");

    let updated_pending = store
        .fetch_pending_outbox_events(50)
        .await
        .expect("Fetching pending outbox events must succeed");
    assert!(
        !updated_pending.iter().any(|e| e.id == event_to_process.id),
        "Processed outbox event should no longer be pending"
    );

    // Verify Notification Mark-As-Read flow
    let notif_id_str = notif.id.to_string();
    let (read_status, read_res) = request(
        &app,
        "POST",
        "/v1/notifications/read",
        &token_b,
        Some(json!({"ids": [notif_id_str]})),
    )
    .await;
    assert_eq!(read_status, StatusCode::OK, "{read_res}");

    // Confirm notification now has read_at populated
    let (_, notif_after_res) = request(&app, "GET", "/api/notifications", &token_b, None).await;
    let items_after: Vec<NotificationItem> = serde_json::from_value(notif_after_res)
        .expect("Notifications after mark-read must parse cleanly");
    assert!(
        items_after[0].read_at.is_some(),
        "Notification read_at must now be populated"
    );
}

#[tokio::test]
async fn strict_prompt_matching_hard_criteria_and_similarity_ranking() {
    let (app, store) = setup_app_and_store().await;

    // Searcher user
    let (token_searcher, id_searcher) = authenticate_phone(&app, &store, "+12025550120").await;
    save(
        &app,
        &token_searcher,
        profile("Searcher", "male", "Thailand"),
    )
    .await;

    // Candidate 1: Matching criteria (female in Thailand, loves hiking and coffee, non-smoker)
    let (token_c1, id_c1) = authenticate_phone(&app, &store, "+12025550121").await;
    let mut p1 = profile("MaliMatches", "female", "Thailand");
    p1["hobbies"] = json!(["hiking", "coffee", "art"]);
    p1["preferences"] = json!("Active lifestyle and non-smoker");
    save(&app, &token_c1, p1).await;

    // Candidate 2: Violates exclusion (has smoking tag/hobby)
    let (token_c2, id_c2) = authenticate_phone(&app, &store, "+12025550122").await;
    let mut p2 = profile("SmokerExcluded", "female", "Thailand");
    p2["hobbies"] = json!(["hiking", "coffee", "smoking"]);
    p2["preferences"] = json!("Regular smoker who likes hiking");
    save(&app, &token_c2, p2).await;

    // Candidate 3: Violates country filter (lives in Japan)
    let (token_c3, id_c3) = authenticate_phone(&app, &store, "+12025550123").await;
    let mut p3 = profile("ForeignExcluded", "female", "Japan");
    p3["hobbies"] = json!(["hiking", "coffee"]);
    p3["country"] = json!("Japan");
    save(&app, &token_c3, p3).await;

    // Candidate 4: Violates intent constraint (casual hookup vs serious relationship)
    let (token_c4, id_c4) = authenticate_phone(&app, &store, "+12025550124").await;
    let mut p4 = profile("CasualExcluded", "female", "Thailand");
    p4["hobbies"] = json!(["hiking", "coffee"]);
    p4["preferences"] = json!("Only looking for casual hookup, definitely no serious relationship");
    save(&app, &token_c4, p4).await;

    // Execute match search with explicit constraints and exclusions
    let (match_status, match_res) = request(
        &app,
        "POST",
        "/v1/matches",
        &token_searcher,
        Some(json!({
            "prompt": "serious relationship with female in Thailand who loves hiking and coffee without smoking #hiking #coffee !smoking"
        })),
    )
    .await;
    assert_eq!(match_status, StatusCode::OK, "{match_res}");

    let matches = match_res["matches"]
        .as_array()
        .expect("Matches response must contain an array");

    // Candidate 2 (smoker), Candidate 3 (Japan), and Candidate 4 (conflicting intent) must be strictly excluded
    for m in matches {
        let candidate_id = m["profile"]["id"].as_str().unwrap_or("");
        assert_ne!(
            candidate_id, id_c2,
            "Candidate with excluded 'smoking' tag must not be returned"
        );
        assert_ne!(
            candidate_id, id_c3,
            "Candidate from non-matching country must not be returned"
        );
        assert_ne!(
            candidate_id, id_c4,
            "Candidate with conflicting intent must not be returned"
        );
        assert_ne!(
            candidate_id, id_searcher,
            "Searching user must not match themselves"
        );
    }

    // Candidate 1 must be present and ranked
    let found_c1 = matches
        .iter()
        .find(|m| m["profile"]["id"].as_str() == Some(&id_c1));
    assert!(
        found_c1.is_some(),
        "Matching candidate satisfying all criteria must be included in results"
    );
    assert!(
        found_c1.unwrap()["score"].as_f64().unwrap_or(0.0) >= 0.0,
        "Match score must be valid"
    );
}

#[tokio::test]
async fn registration_login_and_profile_validation() {
    let app = setup().await;
    assert_eq!(
        request(&app, "GET", "/v1/profile", "", None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        request(
            &app,
            "POST",
            "/v1/auth/register",
            "",
            Some(json!({"email":"bad","password":"short"}))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let (token, id) = register(&app, "validation@example.test").await;
    assert_eq!(
        request(
            &app,
            "POST",
            "/v1/auth/register",
            "",
            Some(
                json!({"email":"validation@example.test","password":"Synthetic-test-password-42"})
            )
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        request(
            &app,
            "POST",
            "/v1/auth/login",
            "",
            Some(json!({"email":"validation@example.test","password":"incorrect-password"}))
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    let (status, login) = request(
        &app,
        "POST",
        "/v1/auth/login",
        "",
        Some(json!({"email":"VALIDATION@example.test","password":"Synthetic-test-password-42"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(login["user_id"], id);
    for birthday in ["2020-01-01", "2099-01-01", "not-a-date", "1800-01-01"] {
        let mut p = profile("Adult", "female", "Thailand");
        p["birth_date"] = json!(birthday);
        assert_eq!(
            request(&app, "PUT", "/v1/profile", &token, Some(p)).await.0,
            StatusCode::BAD_REQUEST
        );
    }
    let mut p = profile("Adult", "female", "Thailand");
    p["education"] = json!("");
    assert_eq!(
        request(&app, "PUT", "/v1/profile", &token, Some(p)).await.0,
        StatusCode::BAD_REQUEST
    );
    let mut p = profile("Adult", "female", "Thailand");
    p["hobbies"] = json!([]);
    assert_eq!(
        request(&app, "PUT", "/v1/profile", &token, Some(p)).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        request(
            &app,
            "POST",
            "/v1/matches",
            &token,
            Some(json!({"prompt":"hiking"}))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let mut p = profile("Adult", "female", "Thailand");
    p["id"] = json!("cannot-impersonate");
    save(&app, &token, p).await;
    let own = request(&app, "GET", "/v1/profile", &token, None).await.1;
    assert_eq!(own["id"], id);
    assert_eq!(own["birth_chart"], "PRIVATE birth chart notes");
    assert_eq!(
        request(
            &app,
            "POST",
            "/v1/matches",
            &token,
            Some(json!({"prompt":" "}))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn matching_consent_notifications_private_chat_and_blocking() {
    let app = setup().await;
    let (a, aid) = register(&app, "arun@example.test").await;
    let (b, bid) = register(&app, "mali@example.test").await;
    let (c, _) = register(&app, "outsider@example.test").await;
    save(&app, &a, profile("Arun", "male", "Thailand")).await;
    save(&app, &b, profile("Mali", "female", "Thailand")).await;
    save(&app, &c, profile("Outsider", "male", "Japan")).await;
    let (status, found) = request(
        &app,
        "POST",
        "/v1/matches",
        &a,
        Some(json!({"prompt":"female in Thailand who likes hiking"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{found}");
    let matches = found["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1, "{found}");
    let candidate = &matches[0]["profile"];
    assert_eq!(candidate["id"], bid);
    assert_ne!(candidate["id"], aid);
    for private in [
        "status",
        "birth_date",
        "birth_chart",
        "preferences",
        "email",
        "password_hash",
    ] {
        assert!(candidate.get(private).is_none(), "leaked {private}");
    }
    let (status, interest) = request(
        &app,
        "POST",
        "/v1/interests",
        &a,
        Some(json!({"recipient_id":bid})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{interest}");
    assert_eq!(interest["status"], "pending");
    assert!(interest["created_at"].as_str().is_some());
    let sent_history = request(&app, "GET", "/v1/interests", &a, None).await.1;
    let sent = &sent_history["interests"][0];
    assert_eq!(sent["recipient_id"], bid);
    assert_eq!(sent["recipient_profile"]["display_name"], "Mali");
    assert_eq!(sent["sender_profile"]["display_name"], "Arun");
    assert_eq!(sent["created_at"], interest["created_at"]);
    assert!(sent["responded_at"].is_null());
    for profile_key in ["sender_profile", "recipient_profile"] {
        for private in [
            "status",
            "birth_date",
            "birth_chart",
            "preferences",
            "email",
            "password_hash",
        ] {
            assert!(
                sent[profile_key].get(private).is_none(),
                "leaked {profile_key}.{private}"
            );
        }
    }
    let iid = interest["id"].as_str().unwrap();
    let path = format!("/v1/conversations/{iid}/messages");
    let respond = format!("/v1/interests/{iid}/respond");
    assert_eq!(
        request(&app, "POST", &path, &a, Some(json!({"body":"Too early"})))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(&app, "POST", &respond, &a, Some(json!({"accept":true})))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(&app, "POST", &respond, &c, Some(json!({"accept":true})))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let notes = request(&app, "GET", "/v1/notifications", &b, None).await.1;
    assert_eq!(notes["notifications"].as_array().unwrap().len(), 1);
    assert_eq!(notes["notifications"][0]["actor_id"], aid);
    // Repeated interest is idempotent and cannot duplicate notifications.
    assert_eq!(
        request(
            &app,
            "POST",
            "/v1/interests",
            &a,
            Some(json!({"recipient_id":bid}))
        )
        .await
        .1["id"],
        iid
    );
    assert_eq!(
        request(&app, "GET", "/v1/notifications", &b, None).await.1["notifications"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let (one, two) = tokio::join!(
        request(&app, "POST", &respond, &b, Some(json!({"accept":true}))),
        request(&app, "POST", &respond, &b, Some(json!({"accept":true})))
    );
    let mut statuses = [one.0.as_u16(), two.0.as_u16()];
    statuses.sort();
    assert_eq!(statuses, [200, 409], "{one:?} {two:?}");
    let answered_history = request(&app, "GET", "/v1/interests", &a, None).await.1;
    let answered = &answered_history["interests"][0];
    assert_eq!(answered["status"], "accepted");
    assert_eq!(answered["created_at"], interest["created_at"]);
    assert!(answered["responded_at"].as_str().is_some());
    assert_eq!(
        request(&app, "GET", "/v1/notifications", &a, None).await.1["notifications"][0]["kind"],
        "accepted"
    );
    let conv = request(&app, "GET", "/v1/conversations", &b, None).await.1;
    assert_eq!(conv["conversations"][0]["other_name"], "Arun");
    assert_eq!(
        request(&app, "POST", &path, &a, Some(json!({"body":"   "})))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let (status, msg) = request(&app, "POST", &path, &a, Some(json!({"body":"Hello Mali"}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(msg["sender_id"], aid);
    assert_eq!(
        request(&app, "GET", &path, &b, None).await.1["messages"][0]["body"],
        "Hello Mali"
    );
    assert_eq!(
        request(&app, "GET", &path, &c, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(&app, "POST", &path, &c, Some(json!({"body":"Intrusion"})))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert!(
        request(&app, "GET", "/v1/interests", &c, None).await.1["interests"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        request(&app, "POST", "/v1/blocks", &b, Some(json!({"user_id":aid})))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        request(&app, "GET", &path, &a, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(&app, "POST", &path, &b, Some(json!({"body":"Blocked"})))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert!(
        request(&app, "GET", "/v1/conversations", &a, None).await.1["conversations"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(request(
        &app,
        "POST",
        "/v1/matches",
        &a,
        Some(json!({"prompt":"female in Thailand hiking"}))
    )
    .await
    .1["matches"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(
        request(&app, "GET", "/v1/notifications", &b, None).await.1["notifications"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn rejection_never_unlocks_chat() {
    let app = setup().await;
    let (a, _) = register(&app, "declined-a@example.test").await;
    let (b, bid) = register(&app, "declined-b@example.test").await;
    save(&app, &a, profile("A", "male", "Thailand")).await;
    save(&app, &b, profile("B", "female", "Thailand")).await;
    let interest = request(
        &app,
        "POST",
        "/v1/interests",
        &a,
        Some(json!({"recipient_id":bid})),
    )
    .await
    .1;
    let iid = interest["id"].as_str().unwrap();
    let (status, response) = request(
        &app,
        "POST",
        &format!("/v1/interests/{iid}/respond"),
        &b,
        Some(json!({"accept":false})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(response["status"], "rejected");
    assert!(response["responded_at"].as_str().is_some());
    assert_eq!(response["created_at"], interest["created_at"]);
    assert_eq!(
        request(
            &app,
            "GET",
            &format!("/v1/conversations/{iid}/messages"),
            &b,
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert!(
        request(&app, "GET", "/v1/conversations", &a, None).await.1["conversations"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn agent_to_agent_natal_chart_vision_discovery_ping_relogin_notification_and_bottleneck_profile(
) {
    use std::time::Instant;

    let (app, store) = setup_app_and_store().await;

    // -------------------------------------------------------------------------
    // STEP 1: Seed Target Users (including Phone + Natal Chart Image Upload)
    // -------------------------------------------------------------------------
    let target_phone = "+66891112233";
    let (target_initial_token, target_user_id) =
        authenticate_phone(&app, &store, target_phone).await;

    // Target user uploads their Natal Chart image to Vision LLM interpreter
    let t0 = Instant::now();
    let sample_chart_img =
        "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let (chart_status, chart_res) = request(
        &app,
        "POST",
        "/v1/profile/birth-chart/interpret",
        &target_initial_token,
        Some(json!({
            "image_base64": sample_chart_img,
            "birth_date": "1997-08-12", // Leo (Fire)
            "file_name": "ploi_natal_chart.png"
        })),
    )
    .await;
    let chart_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(
        chart_status,
        StatusCode::OK,
        "Vision Natal Chart interpret failed: {chart_res}"
    );
    let target_chart_summary = chart_res["birth_chart"]
        .as_str()
        .expect("Must return translated birth_chart string")
        .to_string();
    assert!(
        target_chart_summary.contains("Leo (ราศีสิงห์)") && target_chart_summary.contains("Fire (ธาตุไฟ)"),
        "Vision LLM translation must identify Leo / Fire element from natal chart: {target_chart_summary}"
    );

    // Save Target User ("Ploi") profile with the LLM-translated Natal Chart
    save(
        &app,
        &target_initial_token,
        json!({
            "display_name": "Ploi",
            "status": "Stable creative professional",
            "education": "Chulalongkorn University",
            "birth_date": "1997-08-12",
            "gender": "female",
            "occupation": "Architect",
            "hobbies": ["hiking", "coffee", "art", "photography"],
            "preferences": "Looking for a man in Thailand for a serious relationship, non-smoker",
            "country": "Thailand",
            "birth_chart": target_chart_summary,
            "astrology_consent": true
        }),
    )
    .await;

    // Also seed a distractor user that should NOT match
    let (distractor_token, _) = authenticate_phone(&app, &store, "+66891119999").await;
    save(
        &app,
        &distractor_token,
        json!({
            "display_name": "SmokerCand",
            "status": "Active",
            "education": "University",
            "birth_date": "1995-03-10",
            "gender": "female",
            "occupation": "Designer",
            "hobbies": ["hiking", "smoking"],
            "preferences": "Casual only",
            "country": "Thailand",
            "birth_chart": "Pisces chart"
        }),
    )
    .await;

    // -------------------------------------------------------------------------
    // STEP 2: Agent A (Seeker) Logs In via Phone+OTP, Uploads Natal Chart Image,
    //         Saves Profile, and Searches via Prompt
    // -------------------------------------------------------------------------
    let seeker_phone = "+66812223344";
    let t_auth = Instant::now();
    let (agent_a_token, _agent_a_id) = authenticate_phone(&app, &store, seeker_phone).await;
    let auth_ms = t_auth.elapsed().as_secs_f64() * 1000.0;

    // Agent A uploads their own Natal Chart image (Aries - Fire element, compatible with Leo)
    let (a_chart_status, a_chart_res) = request(
        &app,
        "POST",
        "/v1/profile/birth-chart/interpret",
        &agent_a_token,
        Some(json!({
            "image_base64": sample_chart_img,
            "birth_date": "1996-04-05", // Aries (Fire)
            "file_name": "win_natal_chart.png"
        })),
    )
    .await;
    assert_eq!(a_chart_status, StatusCode::OK);
    let agent_a_chart = a_chart_res["birth_chart"].as_str().unwrap().to_string();

    let t_profile = Instant::now();
    save(
        &app,
        &agent_a_token,
        json!({
            "display_name": "Win",
            "status": "Founder",
            "education": "University",
            "birth_date": "1996-04-05",
            "gender": "male",
            "occupation": "Software Engineer",
            "hobbies": ["hiking", "coffee", "photography", "running"],
            "preferences": "Looking for a woman in Thailand for a serious relationship",
            "country": "Thailand",
            "birth_chart": agent_a_chart,
            "astrology_consent": true
        }),
    )
    .await;
    let profile_put_ms = t_profile.elapsed().as_secs_f64() * 1000.0;

    // Agent A searches for matches
    let t_search = Instant::now();
    let (match_status, match_res) = request(
        &app,
        "POST",
        "/v1/matches",
        &agent_a_token,
        Some(json!({
            "prompt": "female in Thailand between 24 and 32 who loves hiking and coffee, no smoking, serious relationship"
        })),
    )
    .await;
    let search_cold_ms = t_search.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(match_status, StatusCode::OK, "Search failed: {match_res}");

    // Second search with same prompt to measure warm/cached search latency
    let t_search_warm = Instant::now();
    let _ = request(
        &app,
        "POST",
        "/v1/matches",
        &agent_a_token,
        Some(json!({
            "prompt": "female in Thailand between 24 and 32 who loves hiking and coffee, no smoking, serious relationship"
        })),
    )
    .await;
    let search_warm_ms = t_search_warm.elapsed().as_secs_f64() * 1000.0;

    let matches = match_res["matches"]
        .as_array()
        .expect("matches must be array");
    assert_eq!(
        matches.len(),
        1,
        "Must strictly match only Ploi and exclude SmokerCand: {match_res}"
    );

    let matched_candidate = &matches[0];
    let discovered_user_id = matched_candidate["profile"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        discovered_user_id, target_user_id,
        "Agent A must discover Ploi's exact user_id"
    );

    // Verify full explanation includes Astrology/Birth Chart synergy AND all shared interests
    let reason = matched_candidate["reason"].as_str().unwrap();
    assert!(
        reason.contains("Astrology & Birth Chart:")
            && reason.contains("Aries (ราศีเมษ")
            && reason.contains("Leo (ราศีสิงห์")
            && reason.contains("Fire (ธาตุไฟ)"),
        "Match reason must explain zodiac & natal chart synergy: {reason}"
    );
    assert!(
        reason.contains("Shared hobbies: hiking, coffee, photography")
            && reason.contains("Matched tags: hiking, coffee"),
        "Match reason must list all shared hobbies and matched prompt tags: {reason}"
    );

    // -------------------------------------------------------------------------
    // STEP 3: Agent A Pings (Sends Interest to) the Discovered User
    // -------------------------------------------------------------------------
    let t_ping = Instant::now();
    let (ping_status, ping_res) = request(
        &app,
        "POST",
        "/v1/interests",
        &agent_a_token,
        Some(json!({"recipient_id": discovered_user_id})),
    )
    .await;
    let ping_ms = t_ping.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(
        ping_status,
        StatusCode::OK,
        "Agent A ping failed: {ping_res}"
    );
    let interest_id = ping_res["id"].as_str().unwrap().to_string();

    // -------------------------------------------------------------------------
    // STEP 4: Agent B Logs In Fresh as the Discovered User (Ploi) via Phone+OTP
    //         to Verify Session, Notifications, Accept Match, and Realtime Chat
    // -------------------------------------------------------------------------
    // A new demo application instance has a fresh in-memory OTP adapter but shares identity.
    // Production Redis quotas persist across processes; this test does not alter those quotas.
    let restarted_app = hastag_api::composition::app(store.clone()).await;
    let (agent_b_fresh_token, agent_b_logged_in_id) =
        authenticate_phone(&restarted_app, &store, target_phone).await;
    assert_eq!(
        agent_b_logged_in_id, discovered_user_id,
        "Agent B re-login with target_phone must resolve to the exact discovered user session"
    );

    // Agent B checks notifications
    let t_notif = Instant::now();
    let (b_notif_status, b_notif_res) = request(
        &app,
        "GET",
        "/api/notifications",
        &agent_b_fresh_token,
        None,
    )
    .await;
    let notif_ms = t_notif.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(
        b_notif_status,
        StatusCode::OK,
        "Agent B notification fetch failed: {b_notif_res}"
    );
    let b_notifs = b_notif_res.as_array().expect("Notifications must be array");
    assert!(
        !b_notifs.is_empty(),
        "Agent B must receive the ping notification from Agent A"
    );
    assert!(
        b_notifs.iter().any(|n| {
            n["title"].as_str().unwrap_or("").contains("Interest")
                && n["body"].as_str().unwrap_or("").contains("Win")
        }),
        "Notification body must mention sender Win: {b_notif_res}"
    );

    // Agent B checks incoming interests and accepts Agent A's ping
    let t_accept = Instant::now();
    let (accept_status, accept_res) = request(
        &app,
        "POST",
        &format!("/v1/interests/{interest_id}/respond"),
        &agent_b_fresh_token,
        Some(json!({"accept": true})),
    )
    .await;
    let accept_ms = t_accept.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(
        accept_status,
        StatusCode::OK,
        "Agent B accept failed: {accept_res}"
    );
    assert_eq!(accept_res["status"], "accepted");

    // Agent B sends a chat message to Agent A
    let t_chat = Instant::now();
    let (msg_status, msg_res) = request(
        &app,
        "POST",
        &format!("/v1/conversations/{interest_id}/messages"),
        &agent_b_fresh_token,
        Some(json!({"body": "สวัสดีค่ะคุณวิน! ดวงธาตุไฟเหมือนกันเลย ชอบเดินป่ากับกาแฟเหมือนกันด้วย!"})),
    )
    .await;
    let chat_ms = t_chat.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(
        msg_status,
        StatusCode::OK,
        "Agent B message send failed: {msg_res}"
    );

    // Agent A verifies receiving both the Match Accepted notification and New Message notification,
    // and reads the conversation messages
    let (a_notif_status, a_notif_res) =
        request(&app, "GET", "/api/notifications", &agent_a_token, None).await;
    assert_eq!(a_notif_status, StatusCode::OK);
    let a_notifs = a_notif_res.as_array().unwrap();
    assert!(
        a_notifs.len() >= 2,
        "Agent A must receive both Match Accepted and New Message notifications: {a_notif_res}"
    );

    let (conv_status, conv_res) = request(
        &app,
        "GET",
        &format!("/v1/conversations/{interest_id}/messages"),
        &agent_a_token,
        None,
    )
    .await;
    assert_eq!(conv_status, StatusCode::OK);
    let msgs = conv_res["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 1);
    assert!(msgs[0]["body"]
        .as_str()
        .unwrap()
        .contains("ดวงธาตุไฟเหมือนกันเลย"));

    println!(
        "\n[AGENT-TO-AGENT PROFILING REPORT]\n\
         - Phone+OTP Auth Latency:         {auth_ms:.2} ms\n\
         - Natal Chart Vision LLM Latency: {chart_ms:.2} ms\n\
         - Profile Put + Indexing Latency: {profile_put_ms:.2} ms\n\
         - Prompt Match (Cold) Latency:    {search_cold_ms:.2} ms\n\
         - Prompt Match (Warm) Latency:    {search_warm_ms:.2} ms\n\
         - Ping / Interest Create Latency: {ping_ms:.2} ms\n\
         - Notification Fetch Latency:     {notif_ms:.2} ms\n\
         - Match Accept + Outbox Latency:  {accept_ms:.2} ms\n\
         - Chat Message + Outbox Latency:  {chat_ms:.2} ms\n"
    );
}
