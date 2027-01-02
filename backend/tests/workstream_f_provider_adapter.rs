//! Provider-adapter failures are isolated from the chart calculation pipeline.
use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use hastag_api::{
    application::ports::BirthChartInterpreter, infrastructure::matching::ProviderBirthChart,
};
use serde_json::json;
use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

async fn mocked_completion(State(mode): State<Arc<AtomicUsize>>) -> Response {
    match mode.load(Ordering::Relaxed) {
        0 => StatusCode::GATEWAY_TIMEOUT.into_response(),
        1 => Json(json!({
            "choices": [{"message": {"content": "{invalid json"}}]
        }))
        .into_response(),
        _ => Json(json!({
            "choices": [{"message": {"content": serde_json::to_string(&json!({
                "sun_sign": "Capricorn",
                "moon_sign": "Taurus",
                "rising_sign": "Aries",
                "venus_sign": "Pisces",
                "mars_sign": "Libra",
                "dominant_element": "Earth",
                "compatible_signs": [],
                "compatible_elements": [],
                "summary_text": "Synthetic provider response."
            })).unwrap()}}]
        }))
        .into_response(),
    }
}

fn synthetic_png_base64() -> String {
    let image = image::RgbImage::from_pixel(100, 100, image::Rgb([17, 31, 47]));
    let mut output = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut output, image::ImageFormat::Png)
        .expect("encode synthetic PNG");
    STANDARD.encode(output.into_inner())
}

#[tokio::test]
async fn provider_adapter_surfaces_timeout_and_invalid_json_and_accepts_valid_synthetic_json() {
    std::env::set_var("DEMO_MODE", "false");
    std::env::set_var("PERSONA_AI_MODE", "provider");
    std::env::set_var("REAL_EMBEDDINGS", "true");
    std::env::set_var("AI_API_KEY", "synthetic-test-key");
    std::env::set_var("AGENT_API_KEY", "synthetic-test-key");
    std::env::set_var("AGENT_MODEL", "synthetic-test-model");

    let mode = Arc::new(AtomicUsize::new(0));
    let app = Router::new()
        .route("/v1/chat/completions", post(mocked_completion))
        .with_state(mode.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind local synthetic provider");
    let address: SocketAddr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let provider_url = format!("http://{address}/v1");
    std::env::set_var("AI_BASE_URL", &provider_url);
    std::env::set_var("AGENT_BASE_URL", &provider_url);

    let adapter = ProviderBirthChart;
    let image = synthetic_png_base64();
    let timeout = adapter
        .interpret(&image, Some("2000-01-01"), Some("synthetic.png"))
        .await;
    assert!(
        timeout.is_err(),
        "a gateway timeout must not look successful"
    );

    mode.store(1, Ordering::Relaxed);
    let invalid_json = adapter
        .interpret(&image, Some("2000-01-01"), Some("synthetic.png"))
        .await;
    assert!(
        invalid_json.is_err(),
        "invalid JSON must not look successful"
    );

    mode.store(2, Ordering::Relaxed);
    let valid = adapter
        .interpret(&image, Some("2000-01-01"), Some("synthetic.png"))
        .await
        .expect("valid provider schema");
    assert_eq!(valid.sun_sign, "Capricorn");
    assert_eq!(valid.summary_text, "Synthetic provider response.");

    server.abort();
}
