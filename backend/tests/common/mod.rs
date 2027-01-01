//! Shared HTTP Router & SeaORM test harness for backend integration tests.
#![allow(dead_code)]

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use chrono::Utc;
use hastag_api::{composition::app, store::Store};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::ServiceExt;
use uuid::Uuid;

pub async fn setup_app_and_store() -> (Router, Store) {
    // Process-wide env mutation must be serialized: cargo runs integration tests
    // on parallel threads and concurrent set_var/read of the environment is racy.
    static ENV_LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    let _guard = ENV_LOCK
        .get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    std::env::set_var("DEMO_MODE", "true");
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let router = app(store.clone()).await;
    (router, store)
}

pub async fn setup() -> Router {
    setup_app_and_store().await.0
}

pub async fn request_raw(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Vec<u8>,
) -> (StatusCode, Vec<u8>) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    if !token.is_empty() {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, bytes)
}

pub async fn request_json(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    for _ in 0..15 {
        let payload = body
            .as_ref()
            .map(|v| v.to_string().into_bytes())
            .unwrap_or_default();
        let (status, bytes) = request_raw(app, method, path, token, payload).await;
        let value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!({"raw": String::from_utf8_lossy(&bytes)}));

        // Retry if load-shedding rejected request due to concurrent test workers
        if status == StatusCode::TOO_MANY_REQUESTS
            && value["error"]
                .as_str()
                .map(|s| s.contains("busy"))
                .unwrap_or(false)
        {
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
            continue;
        }
        return (status, value);
    }
    (
        StatusCode::TOO_MANY_REQUESTS,
        json!({"error": "Exhausted load-shed retries"}),
    )
}

pub async fn create_session(store: &Store) -> (String, String) {
    let uid = Uuid::new_v4().to_string();
    let token = Uuid::new_v4().to_string();
    let key = format!("{:x}", Sha256::digest(token.as_bytes()));
    store
        .put(
            "session",
            &key,
            &uid,
            "",
            json!({"user_id": uid, "expires_at": Utc::now().timestamp() + 3600}),
        )
        .await
        .unwrap();
    store
        .put(
            "profile_details",
            &uid,
            &uid,
            "",
            json!({"birth_date":"1995-01-01","birth_date_precision":"exact"}),
        )
        .await
        .unwrap();
    (token, uid)
}

pub async fn authenticate_phone(app: &Router, store: &Store, phone: &str) -> (String, String) {
    let (req_status, req_val) = request_json(
        app,
        "POST",
        "/v1/auth/otp/request",
        "",
        Some(json!({"phone": phone})),
    )
    .await;
    assert_eq!(req_status, StatusCode::OK, "OTP request failed: {req_val}");

    let code = if let Some(demo_code) = req_val["demo_code"].as_str() {
        demo_code.to_string()
    } else {
        let record = store
            .get("otp", phone)
            .await
            .unwrap()
            .expect("OTP record must exist in store");
        record["code"]
            .as_str()
            .expect("OTP code in record")
            .to_string()
    };

    let (ver_status, ver_val) = request_json(
        app,
        "POST",
        "/v1/auth/otp/verify",
        "",
        Some(json!({"phone": phone, "code": code})),
    )
    .await;
    assert_eq!(ver_status, StatusCode::OK, "OTP verify failed: {ver_val}");

    let token = ver_val["token"].as_str().expect("token").to_string();
    let user_id = ver_val["user"]["id"]
        .as_str()
        .or_else(|| ver_val["user_id"].as_str())
        .expect("user id")
        .to_string();

    (token, user_id)
}
