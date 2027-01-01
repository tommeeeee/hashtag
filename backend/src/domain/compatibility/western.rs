use super::*;
use crate::domain::chart_generation::ChartFact;

const BODIES: [(&str, f64); 10] = [
    ("sun", 1.4),
    ("moon", 1.4),
    ("venus", 1.2),
    ("mars", 1.2),
    ("mercury", 1.0),
    ("saturn", 1.0),
    ("jupiter", 0.8),
    ("uranus", 0.5),
    ("neptune", 0.5),
    ("pluto", 0.5),
];

pub(super) fn evaluate(
    first: &ChartRevision,
    second: &ChartRevision,
    evaluation: &mut Evaluation,
) {
    let total_weight = BODIES
        .iter()
        .map(|(_, weight)| weight)
        .sum::<f64>()
        .powi(2);
    for (first_body, first_salience) in BODIES {
        for (second_body, second_salience) in BODIES {
            let weight = WESTERN_DOMAIN_WEIGHT * first_salience * second_salience / total_weight;
            evaluation.western_possible += weight;
            let first_key = format!("western.{first_body}.position");
            let second_key = format!("western.{second_body}.position");
            let first_fact = find_fact(first, &first_key);
            let second_fact = find_fact(second, &second_key);
            let (Some(first_fact), Some(second_fact)) = (first_fact, second_fact) else {
                unknown(
                    evaluation,
                    "first",
                    first,
                    &first_key,
                    first_fact,
                );
                unknown(
                    evaluation,
                    "second",
                    second,
                    &second_key,
                    second_fact,
                );
                continue;
            };
            let (Some(first_value), Some(second_value)) =
                (fact_value(first_fact), fact_value(second_fact))
            else {
                unknown(evaluation, "first", first, &first_key, Some(first_fact));
                unknown(evaluation, "second", second, &second_key, Some(second_fact));
                continue;
            };
            let (Some(first_longitude), Some(second_longitude)) =
                (first_value.as_f64(), second_value.as_f64())
            else {
                continue;
            };

            evaluation.western_available += weight;
            let separation = angular_distance(first_longitude, second_longitude);
            let aspect = aspect(first_body, second_body, separation);
            let (finding, signed_strength, aspect_name, orb) = match aspect {
                Some((name, maximum_orb, signed)) => {
                    let delta = aspect_distance(separation, name);
                    let strength = (1.0 - delta / maximum_orb).clamp(0.0, 1.0);
                    (
                        RuleFinding::MajorAspect,
                        signed * strength,
                        name,
                        Some(maximum_orb),
                    )
                }
                None => (
                    RuleFinding::NoMajorAspectWithinOrb,
                    0.0,
                    "no major aspect",
                    None,
                ),
            };
            let id = format!("western.{first_body}.{second_body}");
            let contribution = weight * signed_strength;
            evaluation.contribution += contribution;
            evaluation.rules.push(RuleEvidence {
                id,
                domain: RuleDomain::WesternSynastry,
                finding,
                detail: format!("{aspect_name}; separation {separation:.2} degrees"),
                evidence: vec![
                    evidence_reference(
                        "first",
                        "western.natal",
                        &first_fact.id,
                        &first_fact.key,
                        first_fact.status,
                    ),
                    evidence_reference(
                        "second",
                        "western.natal",
                        &second_fact.id,
                        &second_fact.key,
                        second_fact.status,
                    ),
                ],
                weight,
                contribution,
                orb_degrees: orb,
            });
        }
    }
}

fn find_fact<'a>(chart: &'a ChartRevision, key: &str) -> Option<&'a ChartFact> {
    chart.facts.iter().find(|fact| fact.key == key)
}

fn unknown(
    evaluation: &mut Evaluation,
    participant: &str,
    chart: &ChartRevision,
    key: &str,
    fact: Option<&ChartFact>,
) {
    let (status, reason) = fact_reason(fact);
    evaluation.unknowns.push(UnknownEvidence {
        participant: participant.into(),
        chart_system: chart.system.clone(),
        fact_id: fact.map(|value| value.id.clone()).unwrap_or_default(),
        fact_key: key.into(),
        status,
        reason,
    });
}

fn angular_distance(first: f64, second: f64) -> f64 {
    let delta = (first - second).rem_euclid(360.0);
    delta.min(360.0 - delta)
}

fn aspect(
    first_body: &str,
    second_body: &str,
    separation: f64,
) -> Option<(&'static str, f64, f64)> {
    let luminary = matches!(first_body, "sun" | "moon") || matches!(second_body, "sun" | "moon");
    let candidates = [
        ("conjunction", 0.0, if luminary { 8.0 } else { 6.0 }, 0.0),
        ("sextile", 60.0, 4.0, 1.0),
        ("square", 90.0, 6.0, -1.0),
        ("trine", 120.0, 6.0, 1.0),
        (
            "opposition",
            180.0,
            if luminary { 8.0 } else { 6.0 },
            -1.0,
        ),
    ];
    candidates
        .into_iter()
        .filter_map(|(name, angle, orb, sign)| {
            let distance = (separation - angle).abs();
            (distance <= orb).then_some((name, orb, sign, distance))
        })
        .min_by(|left, right| left.3.total_cmp(&right.3))
        .map(|(name, orb, sign, _)| (name, orb, sign))
}

fn aspect_distance(separation: f64, name: &str) -> f64 {
    let angle = match name {
        "conjunction" => 0.0,
        "sextile" => 60.0,
        "square" => 90.0,
        "trine" => 120.0,
        "opposition" => 180.0,
        _ => return 0.0,
    };
    (separation - angle).abs()
}
