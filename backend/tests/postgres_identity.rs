use hastag_api::{
    application::services::persona::PersonaIndex, domain::persona::ProfileIdentity,
    infrastructure::persona::PersonaStore, store::Store,
};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
#[ignore = "requires POSTGRES_TEST_DATABASE_URL for a disposable database"]
async fn postgres_publication_enforces_identity_locks_and_concurrent_initial_saves() {
    let store = Store::connect(&std::env::var("POSTGRES_TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    let index = PersonaStore::new(store.clone());
    let owner = Uuid::new_v4().to_string();
    let identity = ProfileIdentity {
        first_name: "Alex".into(),
        last_name: "River".into(),
        age: Some(21),
        location: "Bangkok".into(),
        current_activity: "CEO".into(),
    };
    let record = json!({"id":owner,"draft_id":"first","identity":identity,"persona":{"self_profile":{"display_name":"Alex River","age":21}},"embedding_model":"test-identity"});
    let mut vector = vec![0.0; 1536];
    vector[0] = 1.0;
    index
        .publish(&owner, &record, &vector, &vector)
        .await
        .unwrap();
    let mut changed = record.clone();
    changed["identity"]["age"] = json!(22);
    assert!(index
        .publish(&owner, &changed, &vector, &vector)
        .await
        .is_err());
    assert_eq!(
        index.get(&owner).await.unwrap().unwrap()["identity"]["age"],
        21
    );
    changed = record.clone();
    changed["identity"]["location"] = json!("Phuket");
    index
        .publish(&owner, &changed, &vector, &vector)
        .await
        .unwrap();
    assert_eq!(
        index.get(&owner).await.unwrap().unwrap()["identity"]["location"],
        "Phuket"
    );

    let newcomer = Uuid::new_v4().to_string();
    let a = record.clone();
    let mut b = record.clone();
    b["identity"]["first_name"] = json!("Other");
    let (one, two) = tokio::join!(
        index.publish(&newcomer, &a, &vector, &vector),
        index.publish(&newcomer, &b, &vector, &vector)
    );
    assert_ne!(
        one.is_ok(),
        two.is_ok(),
        "only one conflicting initial identity may commit"
    );
    let published = index.get(&newcomer).await.unwrap().unwrap();
    assert_eq!(
        store.get("persona", &newcomer).await.unwrap().unwrap(),
        published
    );
}
