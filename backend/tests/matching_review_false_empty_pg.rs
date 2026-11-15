//! Audit probe: gender prefilter alone cannot refill an age-constrained search.
//! Use only a NEW disposable database via POSTGRES_TEST_DATABASE_URL.
mod common;
use common::{create_session, request_json};
use hastag_api::application::services::persona::PersonaIndex;
use hastag_api::domain::persona::{score_pair, Persona};
use hastag_api::infrastructure::persona::PersonaStore;
use hastag_api::{composition::app, store::Store};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn vector(i: usize) -> Vec<f32> {
    let mut v = vec![0.0; 1536];
    v[i] = 1.0;
    v
}
fn record(age: u32) -> Value {
    json!({"persona":{"schema_version":3,
        "self_profile":{"display_name":"Candidate","age":age,"gender":"male",
            "traits":[{"attribute":"hobby","value":"กาแฟ","evidence":"กาแฟ","confidence":1.0}]},
        "partner_preferences":{"criteria":[]}},
        "self_prompt":format!("ชื่อ Candidate ผู้ชาย อายุ{age} ชอบกาแฟ"),
        "embedding_model":"deterministic-persona-demo-v1"})
}

#[tokio::test]
#[ignore = "audit reproducer: requires a new disposable PostgreSQL database"]
async fn hard_age_search_must_find_eligible_person_beyond_ineligible_ann_neighbors() {
    run_false_empty_case(false).await;
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database"]
async fn semantic_hard_filter_refills_beyond_the_first_ann_pool() {
    run_false_empty_case(true).await;
}

async fn run_false_empty_case(education: bool) {
    static LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
    let _guard = LOCK
        .get_or_init(|| tokio::sync::Mutex::new(()))
        .lock()
        .await;
    std::env::set_var("DEMO_MODE", "true");
    let url = std::env::var("POSTGRES_TEST_DATABASE_URL").unwrap();
    let store = Store::connect(&url).await.unwrap();
    let index = PersonaStore::new(store.clone());
    let router = app(store.clone()).await;
    let uid = uuid::Uuid::new_v4().to_string();
    let mut viewer = json!({"persona":{"schema_version":3,
        "self_profile":{"display_name":"Viewer","age":29,"gender":"female","traits":[]},
        "partner_preferences":{"criteria":[
            {"attribute":"gender","value":"male","kind":"hard","weight":1.0,"evidence":"ต้องเป็นผู้ชาย"},
            {"attribute":"age","value":"","min":25,"max":35,"kind":"hard","weight":1.0,"evidence":"อายุ25ถึง35"},
            {"attribute":"hobby","value":"กาแฟ","kind":"soft","weight":1.0,"evidence":"กาแฟ"}]}},
        "self_prompt":"ชื่อ Viewer ผู้หญิง อายุ29",
        "embedding_model":"deterministic-persona-demo-v1"});
    // Distinct model namespaces isolate concurrently running cases on the same DB.
    let model = format!("review-{}", uuid::Uuid::new_v4());
    viewer["embedding_model"] = json!(model);
    if education {
        viewer["persona"]["partner_preferences"]["criteria"].as_array_mut().unwrap().push(json!({
            "attribute":"education","value":"TargetUniversity","kind":"hard","weight":1.0,"evidence":"TargetUniversity"
        }));
    }
    index
        .publish(&uid, &viewer, &vector(2), &vector(0))
        .await
        .unwrap();
    // All 320 nearest candidates have the requested gender but violate hard age.
    for _ in 0..320 {
        let mut trap = record(if education { 30 } else { 60 });
        trap["embedding_model"] = json!(model);
        trap["persona"]["self_profile"]["education"] = json!("OtherSchool");
        index
            .publish(
                &uuid::Uuid::new_v4().to_string(),
                &trap,
                &vector(0),
                &vector(2),
            )
            .await
            .unwrap();
    }
    let hero_id = uuid::Uuid::new_v4().to_string();
    let mut hero = record(30);
    hero["embedding_model"] = json!(model);
    hero["persona"]["self_profile"]["education"] = json!("TargetUniversity");
    index
        .publish(&hero_id, &hero, &vector(1), &vector(3))
        .await
        .unwrap();
    let a: Persona = serde_json::from_value(viewer["persona"].clone()).unwrap();
    let b: Persona = serde_json::from_value(hero["persona"].clone()).unwrap();
    let score = score_pair(&a, &b).expect("ground-truth hero passes all hard requirements");
    assert_eq!(score.forward_percent, 100.0);
    let (token, _) = create_session(&store).await;
    let key = format!("{:x}", Sha256::digest(token.as_bytes()));
    store
        .put(
            "session",
            &key,
            &uid,
            "",
            json!({"user_id":uid,"expires_at":chrono::Utc::now().timestamp()+3600}),
        )
        .await
        .unwrap();
    let (status, result) = request_json(&router, "POST", "/v2/matches", &token, None).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{result}");
    println!(
        "AGE_FALSE_EMPTY eligible_hero_forward={} response={result}",
        score.forward_percent
    );
    let found = ["matches", "also_like"]
        .iter()
        .flat_map(|k| result[k].as_array().unwrap())
        .any(|m| m["profile"]["id"] == hero_id);
    assert!(
        found,
        "eligible 30-year-old was lost behind 320 ineligible 60-year-olds: {result}"
    );
}
