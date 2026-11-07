//! Real HTTP router + SeaORM integration tests for the two-narrative onboarding flow.
//! Session fixtures deliberately bypass SMS transport; all persona/social requests use HTTP.
use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use chrono::Utc;
use hastag_api::{composition::app, store::Store};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tower::ServiceExt;
use uuid::Uuid;

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    if !token.is_empty() {
        req = req.header("authorization", format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(
            req.body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| json!({"unparsed":String::from_utf8_lossy(&bytes)}));
    (status, value)
}
async fn setup() -> (Router, Store) {
    std::env::set_var("DEMO_MODE", "true");
    let store = Store::connect("sqlite::memory:").await.unwrap();
    (app(store.clone()).await, store)
}
async fn identity(store: &Store) -> (String, String) {
    let uid = Uuid::new_v4().to_string();
    let token = Uuid::new_v4().to_string();
    let key = format!("{:x}", Sha256::digest(token.as_bytes()));
    store
        .put(
            "session",
            &key,
            &uid,
            "",
            json!({"user_id":uid,"expires_at":Utc::now().timestamp()+3600}),
        )
        .await
        .unwrap();
    (token, uid)
}
fn narratives(self_prompt: &str, partner_prompt: &str) -> Value {
    json!({"self_prompt":self_prompt,"partner_prompt":partner_prompt,"adult_confirmed":true})
}
async fn draft(app: &Router, token: &str, self_prompt: &str, partner_prompt: &str) -> Value {
    let (status, value) = call(
        app,
        "POST",
        "/v2/persona/extract",
        token,
        Some(narratives(self_prompt, partner_prompt)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "extract failed: {value}");
    value
}
async fn confirm(app: &Router, token: &str, draft: &Value) -> Value {
    let (status, value) = call(
        app,
        "POST",
        "/v2/persona/confirm",
        token,
        Some(json!({"draft_id":draft["draft_id"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "confirm failed: {value}");
    assert_eq!(value["saved"], true);
    value
}
async fn onboard(app: &Router, token: &str, self_prompt: &str, partner_prompt: &str) -> Value {
    let d = draft(app, token, self_prompt, partner_prompt).await;
    confirm(app, token, &d).await
}
async fn search(app: &Router, token: &str) -> Value {
    let (status, value) = call(app, "POST", "/v2/matches", token, None).await;
    assert_eq!(status, StatusCode::OK, "search failed: {value}");
    value
}
fn result_ids(value: &Value) -> Vec<&str> {
    ["matches", "also_like"]
        .into_iter()
        .flat_map(|key| value[key].as_array().expect("result array").iter())
        .map(|m| m["profile"]["id"].as_str().expect("candidate ID"))
        .collect()
}
const MALI: &str = "ชื่อ Mali ผู้หญิง อายุ29 อยู่ประเทศไทย ชอบแมว กาแฟ วิ่ง PRIVATE_SELF_CANARY";
const ARUN: &str = "ชื่อ Arun ผู้ชาย อายุ30 อยู่ประเทศไทย ชอบแมว กาแฟ วิ่ง PRIVATE_ARUN_CANARY";
const WANT_MAN: &str = "ต้องเป็นผู้ชาย, ชอบแมว กาแฟ วิ่ง";
const WANT_WOMAN: &str = "ต้องเป็นผู้หญิง, ชอบแมว กาแฟ วิ่ง";

#[tokio::test]
async fn authentication_adulthood_and_owner_bound_drafts() {
    let (app, store) = setup().await;
    let (alice, alice_id) = identity(&store).await;
    let (bob, _) = identity(&store).await;
    for path in ["/v2/matches", "/v2/persona/extract"] {
        let (status, _) = call(
            &app,
            "POST",
            path,
            "",
            if path.ends_with("extract") {
                Some(narratives(MALI, WANT_MAN))
            } else {
                None
            },
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
    }
    let (status, _) = call(&app, "POST", "/v2/matches", &alice, None).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "unreviewed profile cannot search"
    );
    let mut input = narratives(MALI, WANT_MAN);
    input["adult_confirmed"] = json!(false);
    assert_eq!(
        call(&app, "POST", "/v2/persona/extract", &alice, Some(input))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/v2/persona/extract",
            &alice,
            Some(narratives(
                "ชื่อ Mali ผู้หญิง อายุ17 อยู่ประเทศไทย ชอบแมว กาแฟ",
                WANT_MAN
            ))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let d = draft(&app, &alice, MALI, WANT_MAN).await;
    assert_eq!(d["persona"]["self_profile"]["gender"], "female");
    assert!(d["persona"]["partner_preferences"]["criteria"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["attribute"] == "gender" && c["value"] == "male"));
    assert!(
        store.get("profile", &alice_id).await.unwrap().is_none(),
        "extraction must not fabricate a legacy form profile"
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/v2/persona/confirm",
            &bob,
            Some(json!({"draft_id":d["draft_id"]}))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let draft_id = d["draft_id"].as_str().unwrap();
    let mut stored = store.get("persona_draft", draft_id).await.unwrap().unwrap();
    stored["expires_at"] = json!(Utc::now().timestamp() - 1);
    store
        .put("persona_draft", draft_id, &alice_id, "", stored)
        .await
        .unwrap();
    assert_eq!(
        call(
            &app,
            "POST",
            "/v2/persona/confirm",
            &alice,
            Some(json!({"draft_id":draft_id}))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn review_publication_primary_also_like_and_privacy() {
    let (app, store) = setup().await;
    let (mali, mali_id) = identity(&store).await;
    let (arun, arun_id) = identity(&store).await;
    let (niran, niran_id) = identity(&store).await;
    onboard(&app, &mali, MALI, WANT_MAN).await;
    let arun_draft = draft(&app, &arun, ARUN, WANT_WOMAN).await;
    assert!(
        !result_ids(&search(&app, &mali).await).contains(&arun_id.as_str()),
        "draft candidate must remain invisible until reviewed"
    );
    let first = confirm(&app, &arun, &arun_draft).await;
    let repeated = confirm(&app, &arun, &arun_draft).await;
    assert_eq!(first["persona"], repeated["persona"]);
    assert_eq!(
        store.list("persona", Some(&arun_id)).await.unwrap().len(),
        1,
        "repeat confirmation does not duplicate the persona"
    );
    onboard(
        &app,
        &niran,
        "ชื่อ Niran ผู้ชาย อายุ31 อยู่ประเทศไทย ชอบแมว กาแฟ PRIVATE_NIRAN_CANARY",
        "ต้องเป็นผู้หญิง, ชอบแมว กาแฟ อ่านหนังสือ ทำอาหาร",
    )
    .await;
    let result = search(&app, &mali).await;
    assert_eq!(result["thresholds"]["primary"], 70);
    assert_eq!(result["thresholds"]["also_like"], 40);
    let primary = result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["profile"]["id"] == arun_id)
        .expect("Arun is a primary match");
    assert!(primary["match_percent"].as_f64().unwrap() >= 70.0);
    assert!(primary["coverage"].as_f64().unwrap() > 0.0);
    assert!(!primary["components"].as_array().unwrap().is_empty());
    let alternative = result["also_like"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["profile"]["id"] == niran_id)
        .expect("Niran is an eligible lower-scoring alternative");
    assert!((40.0..70.0).contains(&alternative["match_percent"].as_f64().unwrap()));
    assert!(!result_ids(&result).contains(&mali_id.as_str()));
    let serialized = result.to_string();
    for private in [
        "PRIVATE_SELF_CANARY",
        "PRIVATE_ARUN_CANARY",
        "PRIVATE_NIRAN_CANARY",
        "self_prompt",
        "partner_prompt",
        "self_embedding",
        "preference_embedding",
        "phone",
    ] {
        assert!(
            !serialized.contains(private),
            "public response disclosed {private}"
        );
    }
    assert!(store.get("profile", &mali_id).await.unwrap().is_none());
    assert!(store.get("profile", &arun_id).await.unwrap().is_none());
}

#[tokio::test]
async fn hard_requirements_are_reciprocal_unknown_excluding_and_never_relaxed() {
    let (app, store) = setup().await;
    let (mali, _) = identity(&store).await;
    let (reverse, reverse_id) = identity(&store).await;
    let (unknown, unknown_id) = identity(&store).await;
    onboard(&app, &mali, MALI, WANT_MAN).await;
    onboard(
        &app,
        &reverse,
        "ชื่อ Reverse ผู้ชาย อายุ30 อยู่ประเทศไทย ชอบแมว กาแฟ วิ่ง",
        "ต้องเป็นผู้ชาย, ชอบแมว กาแฟ วิ่ง",
    )
    .await;
    onboard(
        &app,
        &unknown,
        "ชื่อ Unknown อายุ30 อยู่ประเทศไทย ชอบแมว กาแฟ วิ่ง",
        WANT_WOMAN,
    )
    .await;
    let result = search(&app, &mali).await;
    let ids = result_ids(&result);
    assert!(
        !ids.contains(&reverse_id.as_str()),
        "candidate's hard gender preference excludes viewer in both result tiers"
    );
    assert!(
        !ids.contains(&unknown_id.as_str()),
        "unknown required gender cannot be silently considered eligible"
    );
}

#[tokio::test]
async fn persona_only_interest_acceptance_private_chat_and_bidirectional_blocks() {
    let (app, store) = setup().await;
    let (mali, mali_id) = identity(&store).await;
    let (arun, arun_id) = identity(&store).await;
    let (stranger, _) = identity(&store).await;
    onboard(&app, &mali, MALI, WANT_MAN).await;
    onboard(&app, &arun, ARUN, WANT_WOMAN).await;
    assert!(result_ids(&search(&app, &mali).await).contains(&arun_id.as_str()));
    let (status, interest) = call(
        &app,
        "POST",
        "/v1/interests",
        &mali,
        Some(json!({"recipient_id":arun_id})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "persona-only interest must work without filling a legacy form: {interest}"
    );
    let iid = interest["id"].as_str().unwrap();
    let messages = format!("/v1/conversations/{iid}/messages");
    assert_eq!(
        call(
            &app,
            "POST",
            &messages,
            &mali,
            Some(json!({"body":"Too early"}))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let accept = format!("/v1/interests/{iid}/respond");
    assert_eq!(
        call(&app, "POST", &accept, &mali, Some(json!({"accept":true})))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, "POST", &accept, &arun, Some(json!({"accept":true})))
            .await
            .0,
        StatusCode::OK
    );
    let (status, msg) = call(
        &app,
        "POST",
        &messages,
        &mali,
        Some(json!({"body":"Hello from the two-prompt flow"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{msg}");
    let (status, inbox) = call(&app, "GET", &messages, &arun, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(inbox["messages"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["body"] == "Hello from the two-prompt flow"));
    assert_eq!(
        call(&app, "GET", &messages, &stranger, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/v1/blocks",
            &arun,
            Some(json!({"user_id":mali_id}))
        )
        .await
        .0,
        StatusCode::OK
    );
    assert!(!result_ids(&search(&app, &mali).await).contains(&arun_id.as_str()));
    assert!(!result_ids(&search(&app, &arun).await).contains(&mali_id.as_str()));
    assert_eq!(
        call(
            &app,
            "POST",
            &messages,
            &mali,
            Some(json!({"body":"Blocked contact"}))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, "GET", &messages, &arun, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert!(store.get("profile", &mali_id).await.unwrap().is_none());
    assert!(store.get("profile", &arun_id).await.unwrap().is_none());
}
