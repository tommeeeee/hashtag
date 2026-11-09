use hastag_api::{
    application::services::persona::PersonaAI, infrastructure::persona::ProviderPersonaAI,
};

#[tokio::test]
#[ignore = "calls the configured real LLM and embedding provider"]
async fn real_provider_summarizes_identity_and_evidence_backed_personality() {
    dotenvy::dotenv().ok();
    std::env::set_var("PERSONA_AI_MODE", "provider");
    let ai = ProviderPersonaAI::from_env().unwrap();
    let story = "My name is Alex. I am 21 years old. I live in Bangkok. I work as CEO. I like to drink matcha and always go to a running club. My hobby is content creation and I love cats.";
    let persona = ai.extract(story, "").await.unwrap();
    assert_eq!(persona.self_profile.display_name.as_deref(), Some("Alex"));
    assert_eq!(persona.self_profile.age, Some(21));
    assert_eq!(persona.self_profile.occupation.as_deref(), Some("CEO"));
    assert!(persona.partner_preferences.criteria.is_empty());
    let analysis = persona.analysis.unwrap();
    assert!(!analysis.self_summary.is_empty());
    assert!(analysis.partner_summary.is_empty());
    assert!(!analysis.observations_reviewed);
    assert_eq!(analysis.provenance.unwrap().mode, "provider");
    for observation in analysis.personality_observations {
        assert!(!observation.evidence.is_empty());
        assert!(observation
            .evidence
            .iter()
            .all(|quote| story.contains(quote)));
        assert_ne!(observation.trait_key, "performative");
    }
    let vectors = ai
        .embeddings(&["Person who enjoys matcha, cats and running.".into()])
        .await
        .unwrap();
    assert_eq!(vectors.len(), 1);
    assert_eq!(vectors[0].len(), 1536);
    println!("Real provider extraction, summaries, evidence and 1536-dimension embeddings passed.");
}

#[tokio::test]
#[ignore = "calls the configured real LLM with synthetic seed stories"]
async fn real_provider_handles_rich_seed_profiles() {
    dotenvy::dotenv().ok();
    std::env::set_var("PERSONA_AI_MODE", "provider");
    let ai = ProviderPersonaAI::from_env().unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".tmp/local-users-200.json");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for user in manifest["users"].as_array().unwrap().iter().take(2) {
        let story = format!("{} I keep a training journal and follow a weekly routine even when nobody is watching.", user["self_prompt"].as_str().unwrap());
        let result = ai
            .extract(&story, user["partner_prompt"].as_str().unwrap())
            .await;
        assert!(result.is_ok(), "seed {}: {:?}", user["index"], result.err());
    }
}
