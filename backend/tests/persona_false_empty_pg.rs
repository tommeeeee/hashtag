//! Order 5: candidate refill / false-empty measurement on real PostgreSQL + pgvector.
//!
//! Run against a disposable database:
//!   POSTGRES_TEST_DATABASE_URL=postgres://hastag:localtestpw@localhost:5433/hastag_test \
//!     cargo test --test persona_false_empty_pg -- --ignored --nocapture
//!
//! The ANN retrieval spends a fixed LIMIT (150 forward + 150 reverse) on nearest
//! neighbours. When those neighbours are predominantly hard-ineligible (here: the
//! wrong gender), every retrieved candidate is hard-excluded and search returns
//! empty even though eligible candidates exist deeper in the index. This test seeds
//! >300 personas with crafted one-hot embeddings so males are the nearest neighbours
//! of a female-seeking viewer, then asserts the structured gender filter applied
//! BEFORE the ANN limit refills the pool with eligible females.
mod common;

use common::{create_session, request_json};
use hastag_api::application::services::persona::PersonaIndex;
use hastag_api::infrastructure::persona::PersonaStore;
use hastag_api::{composition::app, store::Store};
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};
use serde_json::{json, Value};
use sha2::Digest;

const DIM: usize = 1536;
const MODEL: &str = "deterministic-persona-demo-v1";

fn onehot(idx: usize) -> Vec<f32> {
    let mut v = vec![0.0f32; DIM];
    v[idx] = 1.0;
    v
}

fn candidate_record(name: &str, gender: &str, with_hobby: bool) -> Value {
    let traits = if with_hobby {
        json!([{"attribute":"hobby","value":"กาแฟ","evidence":"กาแฟ","confidence":1.0}])
    } else {
        json!([])
    };
    json!({
        "persona": {
            "schema_version": 3,
            "self_profile": {
                "display_name": name,
                "age": 25,
                "gender": gender,
                "traits": traits,
            },
            "partner_preferences": { "criteria": [] }
        },
        "self_prompt": format!("ชื่อ {name} อายุ25 ชอบกาแฟ"),
        "embedding_model": MODEL,
    })
}

#[tokio::test]
#[ignore = "requires POSTGRES_TEST_DATABASE_URL pointing to a disposable PostgreSQL database"]
async fn false_empty_refill_with_structured_gender_filter_before_ann_limit() {
    let url = std::env::var("POSTGRES_TEST_DATABASE_URL").unwrap();
    assert!(url.starts_with("postgres"));
    std::env::set_var("DEMO_MODE", "true");
    let store = Store::connect(&url).await.unwrap();
    let index = PersonaStore::new(store.clone());
    let router = app(store.clone()).await;

    index.get("schema-bootstrap").await.unwrap();

    // Reset candidate state so each run measures exactly the seeded population.
    for sql in [
        "DELETE FROM persona_profiles",
        "DELETE FROM records WHERE kind IN ('persona','block')",
    ] {
        store
            .db
            .execute(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                sql,
                vec![],
            ))
            .await
            .unwrap();
    }

    // Viewer: male seeking female (hard). preference_embedding = onehot(0) = V.
    // self_embedding = onehot(2). A no-prompt search COALESCEs the query vector to V.
    let viewer_id = uuid::Uuid::new_v4().to_string();
    let viewer_record = json!({
        "persona": {
            "schema_version": 3,
            "self_profile": { "display_name": "Viewer", "age": 30, "gender": "male", "traits": [] },
            "partner_preferences": { "criteria": [
                {"attribute":"gender","value":"female","kind":"hard","weight":1.0,"evidence":"ต้องเป็นผู้หญิง"},
                {"attribute":"hobby","value":"กาแฟ","kind":"soft","weight":1.0,"evidence":"กาแฟ"}
            ]}
        },
        "self_prompt": "ชื่อ Viewer ผู้ชาย อายุ30 ต้องเป็นผู้หญิง ชอบกาแฟ",
        "embedding_model": MODEL,
    });
    index
        .publish(&viewer_id, &viewer_record, &onehot(2), &onehot(0))
        .await
        .unwrap();

    // 260 males sit exactly on V (forward) and on the viewer self vector (reverse),
    // so they dominate both ANN top-150 lists. 60 females are orthogonal (farther).
    let males = 260;
    let females = 60;
    for i in 0..males {
        let id = uuid::Uuid::new_v4().to_string();
        let rec = candidate_record(&format!("Male{i}"), "male", true);
        index
            .publish(&id, &rec, &onehot(0), &onehot(2))
            .await
            .unwrap();
    }
    let mut female_ids = Vec::new();
    for i in 0..females {
        let id = uuid::Uuid::new_v4().to_string();
        let rec = candidate_record(&format!("Female{i}"), "female", true);
        index
            .publish(&id, &rec, &onehot(1), &onehot(3))
            .await
            .unwrap();
        female_ids.push(id);
    }

    let (token, _) = create_session(&store).await;
    // Re-bind the session to the published viewer id.
    let key = format!("{:x}", sha2::Sha256::digest(token.as_bytes()));
    store
        .put(
            "session",
            &key,
            &viewer_id,
            "",
            json!({"user_id": viewer_id, "expires_at": chrono::Utc::now().timestamp() + 3600}),
        )
        .await
        .unwrap();

    let (status, result) = request_json(&router, "POST", "/v2/matches", &token, None).await;
    assert_eq!(
        status,
        axum::http::StatusCode::OK,
        "search failed: {result}"
    );

    let matches = result["matches"].as_array().unwrap();
    let also = result["also_like"].as_array().unwrap();
    let returned: Vec<&str> = matches
        .iter()
        .chain(also.iter())
        .map(|m| m["profile"]["id"].as_str().unwrap())
        .collect();

    println!(
        "MEASURE total_candidates={} pool_size={} scored_candidates={} excluded_by_criteria={:?} matches={} also_like={}",
        males + females,
        result["pool_size"],
        result["scored_candidates"],
        result["excluded_by_criteria"],
        matches.len(),
        also.len(),
    );

    // Without the structured filter before the ANN limit, the pool is all male and
    // every candidate is hard-excluded -> false empty. With the fix, eligible females
    // refill the pool and surface.
    assert!(
        !returned.is_empty(),
        "false empty: eligible females exist but search returned nothing; pool_size={} excluded={:?}",
        result["pool_size"],
        result["excluded_by_criteria"],
    );
    for id in &returned {
        assert!(
            female_ids.contains(&id.to_string()),
            "a hard-ineligible male surfaced in results: {id}"
        );
    }
}
