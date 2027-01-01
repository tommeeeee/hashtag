//! Independent acceptance probes for the matching audit. Failing probes document
//! unmet user intent; they deliberately do not weaken production validation.
mod common;

use axum::{http::StatusCode, Router};
use common::{create_session, request_json, setup_app_and_store};
use serde_json::{json, Value};

async fn onboard(app: &Router, token: &str, about: &str, wants: &str) {
    let (status, draft) = request_json(
        app,
        "POST",
        "/v2/persona/extract",
        token,
        Some(json!({"self_prompt":about,"partner_prompt":wants,"adult_confirmed":true})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "extract: {draft}");
    let (status, result) = request_json(
        app,
        "POST",
        "/v2/persona/confirm",
        token,
        Some(json!({"draft_id":draft["draft_id"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "confirm: {result}");
}

async fn search(app: &Router, token: &str, prompt: Option<&str>) -> Value {
    let body = prompt.map(|p| json!({"prompt":p}));
    let (status, result) = request_json(app, "POST", "/v2/matches", token, body).await;
    assert_eq!(status, StatusCode::OK, "search: {result}");
    result
}

fn ids(result: &Value) -> Vec<&str> {
    ["matches", "also_like"]
        .into_iter()
        .flat_map(|k| result[k].as_array().unwrap())
        .map(|m| m["profile"]["id"].as_str().unwrap())
        .collect()
}

const ASTROLOGY_MATCH_PROMPT: &str = "อยากได้หนุ่มตี๋ราศีดวงชะตาเข้ากันกับฉัน";
const ASTROLOGY_CHART: [&str; 5] = ["Leo", "Aries", "Leo", "Gemini", "Libra"];

async fn put_astrology_consent_profile(store: &hastag_api::store::Store, id: &str) {
    store
        .put(
            "profile",
            id,
            id,
            "",
            json!({
                "id": id,
                "display_name": "Test Member",
                "status": "Active",
                "education": "University",
                "birth_date": "1995-06-15",
                "gender": "male",
                "occupation": "Designer",
                "hobbies": ["coffee"],
                "preferences": "Kind person",
                "country": "Thailand",
                "birth_chart": null,
                "astrology_consent": true,
                "visual_archetypes": [],
                "visual_summary": null
            }),
        )
        .await
        .unwrap();
}

async fn delete_profile_record(store: &hastag_api::store::Store, id: &str) {
    use sea_orm::{ConnectionTrait, Statement};

    store
        .db
        .execute(Statement::from_sql_and_values(
            store.db.get_database_backend(),
            "DELETE FROM records WHERE kind = ? AND id = ?",
            vec!["profile".into(), id.to_owned().into()],
        ))
        .await
        .unwrap();
    store
        .session_cache
        .write()
        .unwrap()
        .remove(&format!("profile:{id}"));
}

async fn consented_chart_pair() -> (
    Router,
    hastag_api::store::Store,
    String,
    String,
    String,
    String,
) {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    onboard(&app, &viewer, "ชื่อ Mali ผู้หญิง อายุ29", "ต้องเป็นผู้ชาย").await;
    onboard(&app, &candidate, "ชื่อ Arun ผู้ชาย อายุ30", "").await;
    put_astrology_consent_profile(&store, &viewer_id).await;
    put_astrology_consent_profile(&store, &candidate_id).await;
    for token in [&viewer, &candidate] {
        let (status, body) = request_json(
            &app,
            "POST",
            "/v2/persona/chart",
            token,
            Some(json!({"signs":ASTROLOGY_CHART})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    (app, store, viewer, viewer_id, candidate, candidate_id)
}

#[tokio::test]
async fn v2_chart_matching_requires_viewer_profile_consent() {
    let (app, store, viewer, viewer_id, _, _) = consented_chart_pair().await;
    assert!(store
        .get("natal_chart", &viewer_id)
        .await
        .unwrap()
        .is_some_and(|chart| !chart.is_null()));
    delete_profile_record(&store, &viewer_id).await;

    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":ASTROLOGY_MATCH_PROMPT})),
    )
    .await;
    assert!(
        status.is_client_error() && result.to_string().contains("Birth Chart"),
        "a stored chart without an explicit profile consent must not authorize astrology: {result}"
    );
}

#[tokio::test]
async fn v2_chart_matching_requires_candidate_profile_consent() {
    let (app, store, viewer, _, _, candidate_id) = consented_chart_pair().await;
    assert!(store
        .get("natal_chart", &candidate_id)
        .await
        .unwrap()
        .is_some_and(|chart| !chart.is_null()));
    delete_profile_record(&store, &candidate_id).await;

    let result = search(&app, &viewer, Some(ASTROLOGY_MATCH_PROMPT)).await;
    assert!(
        !ids(&result).contains(&candidate_id.as_str()),
        "a stored candidate chart without profile consent must not create a V2 match: {result}"
    );
}

#[tokio::test]
async fn refined_search_changes_results_without_mutating_saved_preferences() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    let (coffee, coffee_id) = create_session(&store).await;
    let (runner, runner_id) = create_session(&store).await;
    onboard(
        &app,
        &viewer,
        "ชื่อ Mali ผู้หญิง อายุ29 ชอบแมว",
        "ต้องเป็นผู้ชาย, ชอบกาแฟ",
    )
    .await;
    onboard(&app, &coffee, "ชื่อ Coffee ผู้ชาย อายุ30 ชอบกาแฟ", "").await;
    onboard(&app, &runner, "ชื่อ Runner ผู้ชาย อายุ30 ชอบวิ่ง", "").await;
    let original = search(&app, &viewer, None).await;
    assert!(
        ids(&original).contains(&coffee_id.as_str()),
        "coffee not found: {original}"
    );
    assert!(!ids(&original).contains(&runner_id.as_str()));
    let refined = search(&app, &viewer, Some("ต้องเป็นผู้ชาย, ชอบวิ่ง")).await;
    println!("REFINEMENT original={} refined={}", original, refined);
    assert!(
        ids(&refined).contains(&runner_id.as_str()),
        "runner not found: {refined}"
    );
    assert!(!ids(&refined).contains(&coffee_id.as_str()));
    let (_, saved) = request_json(&app, "GET", "/v2/persona", &viewer, None).await;
    assert_eq!(saved["partner_prompt"], "ต้องเป็นผู้ชาย, ชอบกาแฟ");
}

#[tokio::test]
async fn demo_must_not_silently_drop_explicit_nonsmoker_requirement() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/persona/extract",
        &viewer,
        Some(json!({"self_prompt":"ชื่อ Mali ผู้หญิง อายุ29 ชอบกาแฟ",
            "partner_prompt":"ต้องเป็นผู้ชาย, ต้องไม่สูบบุหรี่, ชอบกาแฟ", "adult_confirmed":true})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "extract: {result}");
    println!(
        "NONSMOKER interpreted={}",
        result["persona"]["partner_preferences"]
    );
    let prefs = result["persona"]["partner_preferences"].to_string();
    assert!(
        prefs.contains("smoking") || prefs.contains("ไม่สูบ"),
        "explicit nonsmoker requirement silently disappeared: {prefs}"
    );
}

#[tokio::test]
async fn demo_incremental_chat_must_preserve_existing_spec() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    onboard(
        &app,
        &viewer,
        "ชื่อ Mali ผู้หญิง อายุ29 ชอบแมว",
        "ต้องเป็นผู้ชาย, ชอบกาแฟ",
    )
    .await;
    let (status, result) = request_json(
        &app,
        "POST",
        "/v2/agent/chat",
        &viewer,
        Some(json!({"message":"เพิ่มชอบวิ่งด้วย", "history":[]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "chat: {result}");
    println!("INCREMENTAL_CHAT result={result}");
    let updated = result["partner_prompt"].as_str().unwrap();
    assert!(
        updated.contains("กาแฟ") && updated.contains("ผู้ชาย") && updated.contains("วิ่ง"),
        "adding running lost the existing spec: {updated}"
    );
}

#[tokio::test]
async fn hard_only_request_should_surface_eligible_people_without_inventing_a_score() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    onboard(&app, &viewer, "ชื่อ Mali ผู้หญิง อายุ29", "ต้องเป็นผู้ชาย").await;
    onboard(&app, &candidate, "ชื่อ Arun ผู้ชาย อายุ30", "").await;
    let result = search(&app, &viewer, None).await;
    println!("HARD_ONLY result={result}");
    let eligible = result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["profile"]["id"] == candidate_id)
        .expect("eligible candidate");
    assert_eq!(eligible["ranking_available"], false);
    assert!(eligible["match_percent"].is_null());
    assert_eq!(eligible["tier"], "eligible");
    assert!(
        ids(&result).contains(&candidate_id.as_str()),
        "an eligible man exists but a gender-only request returns no people: {result}"
    );
}

#[tokio::test]
async fn demo_negated_cat_preference_must_not_reward_cat_lovers() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    onboard(
        &app,
        &viewer,
        "ชื่อ Mali ผู้หญิง อายุ29 ชอบกาแฟ",
        "ต้องเป็นผู้ชาย, ไม่ชอบแมว",
    )
    .await;
    onboard(&app, &candidate, "ชื่อ Arun ผู้ชาย อายุ30 ชอบแมว", "").await;
    let result = search(&app, &viewer, None).await;
    println!("NEGATED_CAT result={result}");
    assert!(
        !ids(&result).contains(&candidate_id.as_str()),
        "negated cat preference recommended a cat lover: {result}"
    );
}

#[tokio::test]
async fn private_dynamic_preference_label_must_not_escape_through_public_response() {
    use hastag_api::application::services::persona::{PersonaAI, PersonaIndex};
    use hastag_api::domain::persona::{validate_persona, Persona};
    use hastag_api::infrastructure::persona::{PersonaStore, ProviderPersonaAI};
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    onboard(
        &app,
        &viewer,
        "ชื่อ Mali ผู้หญิง อายุ29 ชอบกาแฟ",
        "ต้องเป็นผู้ชาย, ชอบกาแฟ",
    )
    .await;
    let about = "ชื่อ Arun ผู้ชาย อายุ30 ชอบกาแฟ";
    let wants = "ชอบกาแฟ";
    onboard(&app, &candidate, about, wants).await;
    let index = PersonaStore::new(store.clone());
    let mut record = index.get(&candidate_id).await.unwrap().unwrap();
    record["persona"]["partner_preferences"]["criteria"] = json!([]);
    record["persona"]["partner_preferences"]["discovered_attributes"] = json!([{
        "dimension":"hobby", "label":"กาแฟ_PRIVATE_LABEL_CANARY_X9", "value":"กาแฟ",
        "evidence":"กาแฟ", "confidence":1.0, "filter_type":"soft_preference"
    }]);
    let mut persona: Persona = serde_json::from_value(record["persona"].clone()).unwrap();
    validate_persona(&mut persona, about, wants)
        .expect("dynamic label is accepted by production validation");
    record["persona"] = serde_json::to_value(persona).unwrap();
    let ai = ProviderPersonaAI::from_env().unwrap();
    let vectors = ai.embeddings(&[about.into(), wants.into()]).await.unwrap();
    index
        .publish(&candidate_id, &record, &vectors[0], &vectors[1])
        .await
        .unwrap();
    let result = search(&app, &viewer, None).await;
    assert!(
        ids(&result).contains(&candidate_id.as_str()),
        "candidate must be scored: {result}"
    );
    assert!(
        !result.to_string().contains("PRIVATE_LABEL_CANARY_X9"),
        "private dynamic preference label leaked in response: {result}"
    );
}

#[tokio::test]
async fn reverse_zero_must_not_be_reported_as_a_successful_mutual_match() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    let (candidate, candidate_id) = create_session(&store).await;
    onboard(
        &app,
        &viewer,
        "ชื่อ Mali ผู้หญิง อายุ29 ชอบแมว",
        "ต้องเป็นผู้ชาย, ชอบกาแฟ",
    )
    .await;
    onboard(&app, &candidate, "ชื่อ Arun ผู้ชาย อายุ30 ชอบกาแฟ", "ชอบผู้ชาย").await;
    let result = search(&app, &viewer, None).await;
    assert!(
        !ids(&result).contains(&candidate_id.as_str()),
        "forward=100 but reverse=0 must not become a 100% match: {result}"
    );
}

#[tokio::test]
async fn nonsmoker_requirement_excludes_smokers_and_unknowns() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, _) = create_session(&store).await;
    onboard(
        &app,
        &viewer,
        "ชื่อ Mali ผู้หญิง อายุ29 ชอบกาแฟ",
        "ต้องเป็นผู้ชาย, ต้องไม่สูบบุหรี่, ชอบกาแฟ",
    )
    .await;
    let mut expected = None;
    for (name, smoking) in [("Clean", "ไม่สูบบุหรี่"), ("Smoker", "สูบบุหรี่"), ("Unknown", "")]
    {
        let (token, uid) = create_session(&store).await;
        onboard(
            &app,
            &token,
            &format!("ชื่อ {name} ผู้ชาย อายุ30 ชอบกาแฟ {smoking}"),
            "",
        )
        .await;
        if name == "Clean" {
            expected = Some(uid);
        }
    }
    let result = search(&app, &viewer, None).await;
    assert_eq!(ids(&result), vec![expected.as_deref().unwrap()], "{result}");
}

#[tokio::test]
async fn gender_requirement_as_discovered_dealbreaker_must_exclude_opposite_gender() {
    use hastag_api::application::services::persona::{PersonaAI, PersonaIndex};
    use hastag_api::domain::persona::{validate_persona, Persona};
    use hastag_api::infrastructure::persona::{PersonaStore, ProviderPersonaAI};
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let self_prompt = "ชื่อ Mali ผู้หญิง อายุ29 ชอบกาแฟ";
    let wants = "ต้องเป็นผู้หญิง";
    onboard(&app, &viewer, self_prompt, wants).await;
    // Force the representation the real provider sometimes emits: a concrete gender
    // requirement as a discovered dealbreaker rather than a hard criterion. On production
    // this form passed opposite-gender candidates (seek-female returned men, seek-male
    // returned women) because the dealbreaker path fuzzy-matches gender and only penalizes.
    let index = PersonaStore::new(store.clone());
    let mut record = index.get(&viewer_id).await.unwrap().unwrap();
    record["persona"]["partner_preferences"]["criteria"] = json!([]);
    record["persona"]["partner_preferences"]["discovered_attributes"] = json!([{
        "dimension":"gender","label":"Gender","value":"female","evidence":"ต้องเป็นผู้หญิง",
        "confidence":1.0,"filter_type":"dealbreaker","ontology_path":"demographics/gender"
    }]);
    let mut persona: Persona = serde_json::from_value(record["persona"].clone()).unwrap();
    validate_persona(&mut persona, self_prompt, wants).expect("gender dealbreaker is valid");
    record["persona"] = serde_json::to_value(persona).unwrap();
    let ai = ProviderPersonaAI::from_env().unwrap();
    let vectors = ai
        .embeddings(&[self_prompt.into(), wants.into()])
        .await
        .unwrap();
    index
        .publish(&viewer_id, &record, &vectors[0], &vectors[1])
        .await
        .unwrap();
    let (woman, woman_id) = create_session(&store).await;
    onboard(&app, &woman, "ชื่อ Fern ผู้หญิง อายุ30 ชอบกาแฟ", "").await;
    let (man, man_id) = create_session(&store).await;
    onboard(&app, &man, "ชื่อ Mark ผู้ชาย อายุ30 ชอบกาแฟ", "").await;
    let result = search(&app, &viewer, None).await;
    println!("GENDER_DEALBREAKER result={result}");
    // Wiring proof: the search usecase must promote the discovered gender dealbreaker into a
    // hard criterion. Without that call the response would still show criteria=[] and the
    // gender only as a fuzzy dealbreaker, which is exactly the production leak. This assertion
    // fails if promote_gender_requirement is removed from the search path, regardless of how
    // demo embeddings happen to score the candidates.
    let criteria = result["interpreted_preferences"]["criteria"]
        .as_array()
        .unwrap();
    assert!(
        criteria
            .iter()
            .any(|c| c["attribute"] == "gender" && c["value"] == "female" && c["kind"] == "hard"),
        "search did not promote the gender dealbreaker to a hard criterion: {result}"
    );
    let returned = ids(&result);
    assert!(
        returned.contains(&woman_id.as_str()),
        "female requirement dropped the woman: {result}"
    );
    assert!(
        !returned.contains(&man_id.as_str()),
        "gender dealbreaker passed a male candidate: {result}"
    );
}

#[tokio::test]
async fn structured_search_combines_self_declared_facts_and_optional_private_charts() {
    let (app, store) = setup_app_and_store().await;
    let (viewer, viewer_id) = create_session(&store).await;
    let (candidate, id) = create_session(&store).await;
    let (unknown, _) = create_session(&store).await;
    onboard(
        &app,
        &viewer,
        "ชื่อ Mali ผู้หญิง อายุ29",
        "อยากได้หนุ่มตี๋จบจุฬามาให้สักคนหน่อย",
    )
    .await;
    onboard(&app, &candidate, "ชื่อ Arun ผู้ชาย อายุ30", "").await;
    onboard(&app, &unknown, "ชื่อ Other ผู้ชาย อายุ30", "").await;
    put_astrology_consent_profile(&store, &viewer_id).await;
    put_astrology_consent_profile(&store, &id).await;
    let facts = json!({"monthly_thb":64231,"university":"Chulalongkorn University","look":"ตี๋","interests":["แมว","คาเฟ่"]});
    let (status, body) =
        request_json(&app, "POST", "/v2/persona/facts", &candidate, Some(facts)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let saved = search(&app, &viewer, None).await;
    assert_eq!(ids(&saved), [id.as_str()], "{saved}");
    assert!(saved["matches"][0]["match_percent"].is_null());
    let prompt = "อยากได้หนุ่มตี๋ราศีดวงชะตาเข้ากันกับฉัน";
    let (status, body) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":prompt})),
    )
    .await;
    assert!(
        status.is_client_error() && body.to_string().contains("Birth Chart"),
        "{body}"
    );
    let chart_signs = json!({"signs":["Leo","Aries","Leo","Gemini","Libra"]});
    let (status, body) = request_json(
        &app,
        "POST",
        "/v2/persona/chart",
        &viewer,
        Some(chart_signs.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(ids(&search(&app, &viewer, Some(prompt)).await).is_empty());
    let (status, body) = request_json(
        &app,
        "POST",
        "/v2/persona/chart",
        &candidate,
        Some(chart_signs),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let result = search(&app, &viewer, Some(prompt)).await;
    assert_eq!(ids(&result), [id.as_str()], "{result}");
    assert!(
        result["matches"][0]["match_explanation"]["birth_chart"]["text"]
            .as_str()
            .unwrap()
            .contains("100/100")
    );
    assert!(!result.to_string().contains("PRIVATE_CHART_CANARY"));
    let combined = search(
        &app,
        &viewer,
        Some("ขอคนโปรไฟล์ดี เงินเดือน 60,000 ขึ้นไป ชอบแมว ชอบคาเฟ่ ราศีสิงห์"),
    )
    .await;
    assert_eq!(ids(&combined), [id.as_str()], "{combined}");
    assert!(!combined.to_string().contains("64231"));
    for query in [
        "เงินเดือน 65000 ขึ้นไป",
        "ราศีเมษ",
        "หนุ่มตี๋จบจุฬา ชอบหมา",
        "เงินเดือน 50000-60000",
    ] {
        assert!(
            ids(&search(&app, &viewer, Some(query)).await).is_empty(),
            "{query}"
        );
    }

    let (status, body) = request_json(&app, "DELETE", "/v2/persona/chart", &candidate, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        ids(&search(&app, &viewer, Some(prompt)).await).is_empty(),
        "cleared candidate chart must no longer satisfy V2 compatibility: {body}"
    );
    let (status, body) = request_json(&app, "DELETE", "/v2/persona/chart", &viewer, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = request_json(
        &app,
        "POST",
        "/v2/matches",
        &viewer,
        Some(json!({"prompt":prompt})),
    )
    .await;
    assert!(
        status.is_client_error() && body.to_string().contains("Birth Chart"),
        "cleared viewer consent must disable V2 chart matching: {body}"
    );
}
