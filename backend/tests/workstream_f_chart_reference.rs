//! Independent ephemeris comparison for the production chart-calculation engine.
use hastag_api::domain::chart_generation::{self, BirthPlaceInput, BirthRecordInput};
use serde_json::Value;

#[test]
fn western_sun_longitude_agrees_with_pinned_jpl_horizons_fixture() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../e2e/fixtures/workstream-f-chart-reference.json"
    ))
    .expect("reference fixture JSON");
    let reference = &fixture["references"]["western_sun_position"];
    let case = &fixture["chart_engine_case"];
    assert_eq!(fixture["synthetic_only"], true);
    assert_eq!(reference["source"], "NASA/JPL Horizons API, DE441");

    let input = BirthRecordInput {
        birth_date: case["profile_input"]["birth_date"]
            .as_str()
            .unwrap()
            .to_owned(),
        birth_time: Some(
            case["profile_input"]["birth_time_local"]
                .as_str()
                .unwrap()
                .to_owned(),
        ),
        timezone: case["profile_input"]["iana_timezone"]
            .as_str()
            .unwrap()
            .to_owned(),
        utc_offset_seconds: Some(
            case["profile_input"]["utc_offset_seconds"]
                .as_i64()
                .unwrap() as i32,
        ),
        birth_date_entered: Some(
            case["profile_input"]["birth_date"]
                .as_str()
                .unwrap()
                .to_owned(),
        ),
        birth_date_precision: "exact".into(),
        birth_calendar: "gregorian".into(),
        birth_time_entered: Some(
            case["profile_input"]["birth_time_local"]
                .as_str()
                .unwrap()
                .to_owned(),
        ),
        birth_time_precision: "exact".into(),
        birth_place: BirthPlaceInput {
            id: "new-york-us".into(),
            city: "New York".into(),
            country: "United States".into(),
            latitude: 40.7128,
            longitude: -74.006,
        },
        astrology_consent: true,
        birth_chart_matching_consent: false,
    };
    let charts = chart_generation::generate(&input, "synthetic-jpl-reference", 1, 1)
        .expect("the production chart engine calculates this synthetic input");
    let fact_key = case["fact_key"].as_str().unwrap();
    let actual = charts
        .western
        .facts
        .iter()
        .find(|fact| fact.key == fact_key)
        .and_then(|fact| fact.value.as_ref())
        .and_then(Value::as_f64)
        .expect("the engine emits a numeric Sun longitude");
    let expected = reference["expected_longitude_degrees"].as_f64().unwrap();
    let tolerance = reference["absolute_tolerance_degrees"].as_f64().unwrap();
    let angular_difference = (actual - expected + 180.0).rem_euclid(360.0) - 180.0;
    assert!(
        angular_difference.abs() <= tolerance,
        "production longitude {actual}° differs from JPL {expected}° by {}° (tolerance {tolerance}°)",
        angular_difference.abs()
    );
}
