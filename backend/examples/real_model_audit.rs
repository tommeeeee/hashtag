//! Isolated local integration server: real AI providers, synthetic auth sessions, disposable DB.
//! This example deliberately does not modify the production startup or send SMS.
use hastag_api::{api::app, store::Store};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
#[tokio::main]
async fn main() {
    assert_ne!(
        std::env::var("DEMO_MODE").as_deref(),
        Ok("true"),
        "Audit must use real AI mode"
    );
    let store =
        Store::connect(&std::env::var("AUDIT_DATABASE_URL").expect("Disposable database required"))
            .await
            .expect("Audit DB");
    let users: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string(
            std::env::var("AUDIT_SESSIONS_FILE").expect("Synthetic sessions file required"),
        )
        .expect("Sessions file"),
    )
    .expect("Sessions JSON");
    for user in users {
        let token = user["token"].as_str().expect("Token");
        let id = user["id"].as_str().expect("ID");
        let hash = format!("{:x}", Sha256::digest(token.as_bytes()));
        store
            .put(
                "session",
                &hash,
                id,
                "",
                json!({"user_id":id,"expires_at":chrono::Utc::now().timestamp()+3600}),
            )
            .await
            .expect("Session");
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8102")
        .await
        .expect("Audit listener");
    println!("audit_ready");
    axum::serve(listener, app(store).await)
        .await
        .expect("Audit API");
}
