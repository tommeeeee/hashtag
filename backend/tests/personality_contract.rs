use hastag_api::domain::persona::{
    validate_persona, Persona, PersonaAnalysis, PersonalityObservation,
};

fn persona(evidence: &str) -> Persona {
    Persona {
        analysis: Some(PersonaAnalysis {
            self_summary: "Enjoys running with a club.".into(),
            personality_observations: vec![PersonalityObservation {
                trait_key: "social_engagement".into(),
                interpretation: "May enjoy shared activities.".into(),
                basis: "inferred".into(),
                uncertainty: "medium".into(),
                evidence: vec![evidence.into()],
                alternative_explanation: "The club may primarily support training.".into(),
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn observations_require_literal_self_evidence_and_explicit_uncertainty() {
    let story = "I run with a club every weekend.";
    let mut valid = persona("run with a club");
    validate_persona(&mut valid, story, "I want someone expressive.").unwrap();
    assert!(!valid.analysis.as_ref().unwrap().observations_reviewed);
    let mut invented = persona("I want someone expressive");
    assert!(validate_persona(&mut invented, story, "I want someone expressive.").is_err());
    valid.analysis.as_mut().unwrap().personality_observations[0].uncertainty = "100%".into();
    assert!(validate_persona(&mut valid, story, "").is_err());
}

#[test]
fn empty_preferences_cannot_receive_an_invented_summary() {
    let mut p = persona("run with a club");
    p.analysis.as_mut().unwrap().partner_summary = "Wants a creative partner.".into();
    assert!(validate_persona(&mut p, "I run with a club.", "").is_err());
}

#[test]
fn old_personas_deserialize_without_fabricated_analysis() {
    let p: Persona =
        serde_json::from_str(r#"{"schema_version":3,"self_profile":{},"partner_preferences":{}}"#)
            .unwrap();
    assert!(p.analysis.is_none());
}
