use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use hastag_api::{
    composition::{app_with_components, KafkaEventBus, RedisFanout},
    store::Store,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{sync::Arc, time::Duration};
use tower::ServiceExt;

async fn request(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Vec<u8>,
) -> (StatusCode, Vec<u8>) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    (
        response.status(),
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
}
async fn json_request(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Value,
) -> (StatusCode, Value) {
    let (status, bytes) = request(app, method, path, token, body.to_string().into_bytes()).await;
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn photo_routes_process_hide_originals_enforce_ownership_and_free_slots() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let owner = uuid::Uuid::new_v4().to_string();
    for (token, uid) in [
        ("owner", owner.clone()),
        ("stranger", uuid::Uuid::new_v4().to_string()),
    ] {
        let key = format!("{:x}", Sha256::digest(token.as_bytes()));
        store.put("session", &key, &uid, "", json!({"user_id": uid, "expires_at": (chrono::Utc::now() + chrono::Duration::hours(1)).timestamp()})).await.unwrap();
    }
    let (app, relay) = app_with_components(
        store,
        Arc::new(KafkaEventBus::new(None)),
        Arc::new(RedisFanout::new(None)),
    );
    assert_eq!(
        json_request(&app, "GET", "/v1/profile/photos", "", json!(null))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let files = (0..5)
        .map(|_| json!({"content_type":"image/png", "bytes":4096}))
        .collect::<Vec<_>>();
    let (status, intents) = json_request(
        &app,
        "POST",
        "/v1/profile/photos",
        "owner",
        json!({"files":files}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{intents}");
    assert_eq!(
        json_request(
            &app,
            "POST",
            "/v1/profile/photos",
            "owner",
            json!({"files":[{"content_type":"image/png","bytes":100}]})
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let id = intents["uploads"][0]["asset_id"].as_str().unwrap();
    let path = format!("/v1/profile/photos/{id}");
    assert_eq!(
        json_request(&app, "DELETE", &path, "stranger", json!(null))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let original = format!("/v1/media-sandbox/uploads/{owner}/{id}/original");
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(100, 100)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    assert_eq!(
        request(&app, "PUT", &original, "owner", bytes.into_inner())
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        request(&app, "GET", &original, "owner", vec![]).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        json_request(
            &app,
            "POST",
            &format!("{path}/finalize"),
            "owner",
            json!(null)
        )
        .await
        .0,
        StatusCode::OK
    );
    let public_path = format!("/v1/profiles/{owner}/photos");
    let mut published = Value::Null;
    for _ in 0..30 {
        published = json_request(&app, "GET", &public_path, "stranger", json!(null))
            .await
            .1;
        if published["photos"].as_array().is_some_and(|p| p.len() == 1) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert_eq!(
        published["photos"].as_array().unwrap().len(),
        1,
        "{published}"
    );
    let rendered = format!("/v1/media-sandbox/public/profiles/{owner}/{id}/card.jpeg");
    let (status, bytes) = request(&app, "GET", &rendered, "", vec![]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(bytes.starts_with(&[255, 216, 255]));
    assert_eq!(
        json_request(&app, "DELETE", &path, "owner", json!(null))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        request(&app, "GET", &rendered, "", vec![]).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        json_request(
            &app,
            "POST",
            "/v1/profile/photos",
            "owner",
            json!({"files":[{"content_type":"image/jpeg","bytes":1024}]})
        )
        .await
        .0,
        StatusCode::OK
    );
    relay.shutdown().await;
}
