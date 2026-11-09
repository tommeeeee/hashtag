use hastag_api::domain::persona::{apply_identity_policy, ProfileIdentity};

fn identity() -> ProfileIdentity {
    ProfileIdentity {
        first_name: "Alex".into(),
        last_name: "River".into(),
        age: Some(21),
        location: "Bangkok".into(),
        current_activity: "CEO".into(),
    }
}

#[test]
fn initial_save_locks_names_and_age_but_not_location_or_activity() {
    let saved = apply_identity_policy(None, &identity()).unwrap();
    for field in 0..3 {
        let mut change = saved.clone();
        match field {
            0 => change.first_name = "Sam".into(),
            1 => change.last_name = "Other".into(),
            _ => change.age = Some(22),
        };
        assert!(apply_identity_policy(Some(&saved), &change)
            .unwrap_err()
            .contains("locked after its first save"));
    }
    let mut changed = saved;
    for city in ["Phuket", "Chiang Mai", "Bangkok"] {
        let mut next = changed.clone();
        next.location = city.into();
        next.current_activity = format!("Working in {city}");
        changed = apply_identity_policy(Some(&changed), &next).unwrap();
    }
}

#[test]
fn clearing_saved_values_cannot_reset_a_lock() {
    let old = identity();
    let mut next = old.clone();
    next.first_name.clear();
    assert!(apply_identity_policy(Some(&old), &next).is_err());
    next = old.clone();
    next.last_name.clear();
    assert!(apply_identity_policy(Some(&old), &next).is_err());
    next = old.clone();
    next.age = None;
    assert!(apply_identity_policy(Some(&old), &next).is_err());
}

#[test]
fn legacy_missing_last_name_can_be_set_once_without_changing_locked_fields() {
    let mut old = identity();
    old.last_name.clear();
    let saved = apply_identity_policy(Some(&old), &identity()).unwrap();
    let mut next = saved.clone();
    next.last_name = "Changed".into();
    assert!(apply_identity_policy(Some(&saved), &next).is_err());
}

#[test]
fn extracted_identity_cannot_avoid_the_lock_by_leaving_form_fields_empty() {
    let record = serde_json::json!({"identity":{"first_name":"","last_name":"","age":null},"persona":{"self_profile":{"display_name":"Alex River","age":21}}});
    let saved = ProfileIdentity::from_record(&record);
    assert_eq!(saved.first_name, "Alex");
    assert_eq!(saved.last_name, "River");
    assert_eq!(saved.age, Some(21));
    let mut changed = saved.clone();
    changed.age = Some(22);
    assert!(apply_identity_policy(Some(&saved), &changed).is_err());
}
