//! Production search orchestration with embeddings unavailable and a controlled LLM oracle.
mod common;
use async_trait::async_trait;
use hastag_api::{
    application::{
        services::persona::{PersonaAI, PersonaRetrieval, PersonaServices},
        usecases::persona::{search, MatchRequest},
    },
    composition::KafkaEventBus,
    domain::{
        error::{AppError, ErrorKind},
        persona::*,
    },
    infrastructure::persona::PersonaStore,
    store::Store,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

struct LlmOnly {
    calls: AtomicUsize,
    embedding_calls: AtomicUsize,
    malformed: bool,
}
#[async_trait]
impl PersonaAI for LlmOnly {
    async fn extract(&self, _: &str, prompt: &str) -> Result<Persona, AppError> {
        Ok(Persona {
            self_profile: SelfProfile {
                gender: Some("male".into()),
                ..Default::default()
            },
            partner_preferences: PartnerPreferences {
                criteria: vec![Criterion {
                    attribute: "gender".into(),
                    value: "female".into(),
                    kind: "hard".into(),
                    evidence: "สาว".into(),
                    ..Default::default()
                }],
                discovered_attributes: vec![DiscoveredAttribute {
                    dimension: "face_archetype".into(),
                    label: "face_archetype".into(),
                    value: prompt.into(),
                    evidence: prompt.into(),
                    filter_type: AttributeFilterType::SoftPreference,
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        })
    }
    async fn embeddings(&self, _: &[String]) -> Result<Vec<Vec<f32>>, AppError> {
        self.embedding_calls.fetch_add(1, Ordering::Relaxed);
        Err(AppError(
            ErrorKind::Unavailable,
            "Embedding daily quota exhausted".into(),
        ))
    }
    fn mode(&self) -> &str {
        "provider"
    }
    fn embedding_model(&self) -> &str {
        "test"
    }
    async fn chat_complete(&self, _: &str, message: &str, _: &[Value]) -> Result<String, AppError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        if self.malformed {
            return Ok(r#"{"scores":[null]}"#.into());
        }
        let pairs: Vec<(String, String)> = serde_json::from_str(message).unwrap();
        let scores: Vec<f64> = pairs
            .iter()
            .map(|(a, b)| {
                if a == b
                    || ((a == "สาวหมวย" && b == "east asian look")
                        || (b == "สาวหมวย" && a == "east asian look"))
                {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        Ok(json!({"scores":scores}).to_string())
    }
}
fn person(gender: &str, face: &str) -> Persona {
    Persona {
        self_profile: SelfProfile {
            gender: Some(gender.into()),
            age: Some(30),
            traits: vec![EvidenceTrait {
                attribute: "face_archetype".into(),
                value: face.into(),
                evidence: face.into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    }
}
async fn publish(index: &PersonaStore, id: &str, persona: &Persona) {
    use hastag_api::application::services::persona::PersonaIndex;
    let mut vector = vec![0.0; 1536];
    vector[0] = 1.0;
    // Ground each candidate in their own prompt, keeping the viewer's legacy trait ungrounded.
    let prompt = match id {
        "match" | "blocked" | "seen" => "ผู้หญิง อายุ30 east asian look",
        "wrong-look" => "ผู้หญิง อายุ30 western look",
        "wrong-gender" => "ผู้ชาย อายุ30 east asian look",
        "visual-only" => "ผู้หญิง อายุ30 single",
        _ => "ผู้ชาย ชอบกาแฟ",
    };
    let record = json!({"owner":id,"persona":persona,"self_prompt":prompt,"partner_prompt":"saved old spec","embedding_model":"test"});
    index.publish(id, &record, &vector, &vector).await.unwrap();
}
#[tokio::test]
async fn quota_failure_uses_fresh_candidates_and_real_judgments_without_mutating_saved_self() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let (token, owner) = common::create_session(&store).await;
    let index = Arc::new(PersonaStore::new(store.clone()));
    // This published legacy trait cannot be lexically re-grounded. It must not be revalidated
    // or rewritten just because the user searches for a new partner appearance.
    let mut viewer = person("male", "western look");
    viewer.self_profile.traits.push(EvidenceTrait {
        attribute: "hobby".into(),
        value: "coffee".into(),
        evidence: "กาแฟ".into(),
        ..Default::default()
    });
    publish(&index, &owner, &viewer).await;
    for (id, gender, face) in [
        ("match", "female", "east asian look"),
        ("wrong-look", "female", "western look"),
        ("wrong-gender", "male", "east asian look"),
        ("blocked", "female", "east asian look"),
        ("seen", "female", "east asian look"),
    ] {
        publish(&index, id, &person(gender, face)).await;
    }
    store
        .put(
            "block",
            "b",
            &owner,
            "blocked",
            json!({"owner":owner,"peer":"blocked"}),
        )
        .await
        .unwrap();
    let visual_only = Persona {
        self_profile: SelfProfile {
            gender: Some("female".into()),
            age: Some(30),
            visual_archetypes: vec!["east asian look".into()],
            visual_confidence: Some(1.0),
            discovered_attributes: vec![DiscoveredAttribute {
                dimension: "relationship_status".into(),
                label: "Status".into(),
                value: "single".into(),
                evidence: "single".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    publish(&index, "visual-only", &visual_only).await;
    let ai = Arc::new(LlmOnly {
        calls: AtomicUsize::new(0),
        embedding_calls: AtomicUsize::new(0),
        malformed: false,
    });
    let service = PersonaServices {
        query_cache: None,
        repository: Arc::new(store.clone()),
        ai: ai.clone(),
        index: index.clone(),
        history: Arc::new(store.clone()),
        event_bus: Arc::new(KafkaEventBus::new(None)),
        media: None,
    };
    let result = search(
        &service,
        Some(&token),
        MatchRequest {
            prompt: Some("สาวหมวย".into()),
            exclude: vec!["seen".into()],
        },
    )
    .await
    .unwrap();
    let ids: Vec<_> = result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .chain(result["also_like"].as_array().unwrap())
        .map(|m| m["profile"]["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["match", "visual-only"], "{result}");
    assert_eq!(result["matches"][0]["semantic_method"], "llm");
    assert!(ai.calls.load(Ordering::Relaxed) > 0);
    assert_eq!(
        ai.embedding_calls.load(Ordering::Relaxed),
        2,
        "literal grounding must not spend embedding quota"
    );
    use hastag_api::application::services::persona::PersonaIndex;
    let saved = index.get(&owner).await.unwrap().unwrap();
    assert_eq!(saved["partner_prompt"], "saved old spec");
    assert_eq!(
        saved["persona"]["self_profile"]["traits"][1]["value"],
        "coffee"
    );
    let candidates = index
        .retrieve_for_llm(
            &owner,
            &[],
            &PersonaRetrieval {
                required_gender: Some("female".into()),
                min_age: Some(31),
                max_age: None,
                per_direction_limit: 600,
                look: None,
                monthly_thb: None,
                needs_chart: false,
            },
        )
        .await
        .unwrap();
    assert!(candidates.is_empty(), "hard age filter must still hold");
}
#[tokio::test]
async fn malformed_llm_scores_cannot_be_used_as_matches() {
    let ai = LlmOnly {
        calls: AtomicUsize::new(0),
        embedding_calls: AtomicUsize::new(0),
        malformed: true,
    };
    assert!(ai
        .judge_pairs(&[("หมวย".into(), "east asian".into())])
        .await
        .is_err());
}
