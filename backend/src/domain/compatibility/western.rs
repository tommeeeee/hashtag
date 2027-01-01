use super::*;
use crate::domain::chart_generation::ChartFact;

const PLANETS: [(&str, f64); 10] = [
    ("sun", 1.4),
    ("moon", 1.4),
    ("mercury", 1.0),
    ("venus", 1.2),
    ("mars", 1.2),
    ("jupiter", 0.8),
    ("saturn", 1.0),
    ("uranus", 0.5),
    ("neptune", 0.5),
    ("pluto", 0.5),
];

#[derive(Clone, Copy)]
struct Aspect {
    name: &'static str,
    angle: f64,
    factor: f64,
    polarity: f64,
    orb: f64,
}

pub(super) fn evaluate(
    first: &ChartRevision,
    second: &ChartRevision,
    evaluation: &mut Evaluation,
) {
    let pairs = PLANETS
        .iter()
        .flat_map(|(first_name, first_weight)| {
            PLANETS.iter().map(move |(second_name, second_weight)| {
                (first_name, *first_weight, second_name, *second_weight)
            })
        })
        .collect::<Vec<_>>();
    evaluation.western_possible += pairs
        .iter()
        .map(|(_, first_weight, _, second_weight)| {
            WESTERN_DOMAIN_WEIGHT * *first_weight * *second_weight
        })
        .sum::<f64>();

    let first_time_is_exact = exact_time(first);
    let second_time_is_exact = exact_time(second);
    for (first_name, first_weight, second_name, second_weight) in pairs {
        let first_fact = find_fact(first, &format!("western.{first_name}.position"));
        let second_fact = find_fact(second, &format!("western.{second_name}.position"));
        let first_longitude = if first_time_is_exact {
            longitude(first_fact)
        } else {
            None
        };
        let second_longitude = if second_time_is_exact {
            longitude(second_fact)
        } else {
            None
        };
        let pair_weight = first_weight * second_weight;

        let (Some(first_longitude), Some(second_longitude)) =
            (first_longitude, second_longitude)
        else {
            if first_longitude.is_none() {
                record_unknown(
                    "first",
                    first_name,
                    first_fact,
                    first_time_is_exact,
                    evaluation,
                );
            }
            if second_longitude.is_none() {
                record_unknown(
                    "second",
                    second_name,
                    second_fact,
                    second_time_is_exact,
                    evaluation,
                );
            }
            continue;
        };

        let weight = WESTERN_DOMAIN_WEIGHT * pair_weight;
        evaluation.western_available += weight;
        let separation = angular_separation(first_longitude, second_longitude);
        let refs = vec![
            evidence_reference(
                "first",
                "western.natal",
                &first_fact.unwrap().id,
                &first_fact.unwrap().key,
                first_fact.unwrap().status,
            ),
            evidence_reference(
                "second",
                "western.natal",
                &second_fact.unwrap().id,
                &second_fact.unwrap().key,
                second_fact.unwrap().status,
            ),
        ];
        let aspect = nearest_aspect(separation, first_name, second_name);
        let (finding, aspect_name, description, orb, orb_deviation, contribution) = match aspect {
            Some((aspect, deviation)) => {
                let tightness = (1.0 - deviation / aspect.orb).clamp(0.0, 1.0);
                let contribution = weight * aspect.factor * aspect.polarity * tightness;
                (
                    RuleFinding::MajorAspect,
                    Some(aspect.name.to_owned()),
                    format!(
                        "{first_name} to {second_name}: {} at {:.2}° separation; {:.2}° from exact (orb {:.1}°).",
                        aspect.name, separation, deviation, aspect.orb
                    ),
                    Some(aspect.orb),
                    Some(deviation),
                    contribution,
                )
            }
            None => (
                RuleFinding::NoMajorAspectWithinOrb,
                None,
                format!(
                    "{first_name} to {second_name}: {:.2}° separation; no configured major aspect is within orb.",
                    separation
                ),
                None,
                None,
                0.0,
            ),
        };
        evaluation.western_contribution += contribution;
        evaluation.rules.push(RuleEvidence {
            id: format!("western.{first_name}.{second_name}"),
            domain: RuleDomain::WesternSynastry,
            finding,
            aspect: aspect_name,
            detail: description,
            evidence: refs,
            weight,
            contribution,
            orb_degrees: orb,
            orb_deviation_degrees: orb_deviation,
        });
    }
}

fn exact_time(chart: &ChartRevision) -> bool {
    chart.context["birth_time_precision"].as_str() == Some("exact")
        && matches!(
            chart.context["time_precision"].as_str(),
            Some("minute" | "second")
        )
}

fn find_fact<'a>(chart: &'a ChartRevision, key: &str) -> Option<&'a ChartFact> {
    chart.facts.iter().find(|fact| fact.key == key)
}

fn longitude(fact: Option<&ChartFact>) -> Option<f64> {
    let fact = fact?;
    let value = fact_value(fact)?.as_f64()?;
    (value.is_finite() && (0.0..360.0).contains(&value)).then_some(value)
}

fn record_unknown(
    participant: &str,
    planet: &str,
    fact: Option<&ChartFact>,
    exact_time: bool,
    evaluation: &mut Evaluation,
) {
    let (status, reason) = if !exact_time {
        (
            fact.map_or(FactStatus::Unknown, |fact| fact.status),
            "Exact birth time is unavailable; planet longitude is not used.".into(),
        )
    } else {
        match fact {
            Some(fact)
                if matches!(
                    fact.status,
                    FactStatus::Computed | FactStatus::UserCorrected
                ) && longitude(Some(fact)).is_none() =>
            {
                (
                    fact.status,
                    "The chart fact does not contain a finite longitude in the range [0, 360)."
                        .into(),
                )
            }
            _ => fact_reason(fact),
        }
    };
    add_unknown(
        evaluation,
        UnknownEvidence {
            participant: participant.into(),
            chart_system: "western.natal".into(),
            fact_id: fact
                .map_or_else(|| format!("western.{planet}.position"), |fact| fact.id.clone()),
            fact_key: format!("western.{planet}.position"),
            status,
            reason,
        },
    );
}

fn angular_separation(first: f64, second: f64) -> f64 {
    let distance = (first - second).abs().rem_euclid(360.0);
    distance.min(360.0 - distance)
}

fn nearest_aspect(separation: f64, first: &str, second: &str) -> Option<(Aspect, f64)> {
    let has_luminary = matches!(first, "sun" | "moon") || matches!(second, "sun" | "moon");
    let aspects = [
        Aspect {
            name: "conjunction",
            angle: 0.0,
            factor: 1.0,
            polarity: 0.0,
            orb: if has_luminary { 8.0 } else { 6.0 },
        },
        Aspect {
            name: "sextile",
            angle: 60.0,
            factor: 0.65,
            polarity: 1.0,
            orb: 4.0,
        },
        Aspect {
            name: "square",
            angle: 90.0,
            factor: 0.75,
            polarity: -1.0,
            orb: 6.0,
        },
        Aspect {
            name: "trine",
            angle: 120.0,
            factor: 0.8,
            polarity: 1.0,
            orb: 6.0,
        },
        Aspect {
            name: "opposition",
            angle: 180.0,
            factor: 0.8,
            polarity: -1.0,
            orb: if has_luminary { 8.0 } else { 6.0 },
        },
    ];
    aspects
        .into_iter()
        .filter_map(|aspect| {
            let deviation = (separation - aspect.angle).abs();
            (deviation <= aspect.orb).then_some((aspect, deviation))
        })
        .min_by(|(first, first_deviation), (second, second_deviation)| {
            (first_deviation / first.orb)
                .total_cmp(&(second_deviation / second.orb))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn major_aspect_orbs_have_distinct_inclusive_limits() {
        let luminary_conjunction = nearest_aspect(8.0, "sun", "moon").unwrap();
        assert_eq!(luminary_conjunction.0.name, "conjunction");
        assert_eq!(luminary_conjunction.1, 8.0);
        assert!(nearest_aspect(8.01, "sun", "moon").is_none());

        let personal_planet_sextile = nearest_aspect(64.0, "mercury", "venus").unwrap();
        assert_eq!(personal_planet_sextile.0.name, "sextile");
        assert_eq!(personal_planet_sextile.1, 4.0);
        assert!(nearest_aspect(64.01, "mercury", "venus").is_none());
    }
}
