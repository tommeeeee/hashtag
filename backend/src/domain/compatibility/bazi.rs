use super::*;
use crate::domain::chart_generation::ChartFact;
use serde_json::Value;

const PILLARS: [&str; 4] = ["year", "month", "day", "hour"];
const BRANCHES: [&str; 12] = [
    "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥",
];
const ELEMENTS: [&str; 5] = ["wood", "fire", "earth", "metal", "water"];
const COMBINATIONS: [(usize, usize); 6] = [(0, 1), (2, 11), (3, 10), (4, 9), (5, 8), (6, 7)];
const CLASHES: [(usize, usize); 6] = [(0, 6), (1, 7), (2, 8), (3, 9), (4, 10), (5, 11)];

pub(super) fn evaluate(
    first: &ChartRevision,
    second: &ChartRevision,
    evaluation: &mut Evaluation,
) {
    let day_master_weight = BAZI_DOMAIN_WEIGHT * 0.25;
    let branch_element_weight = BAZI_DOMAIN_WEIGHT * 0.375 / 16.0;
    let branch_interaction_weight = BAZI_DOMAIN_WEIGHT * 0.375 / 16.0;

    evaluate_day_master(first, second, evaluation, day_master_weight);

    for first_pillar in PILLARS {
        for second_pillar in PILLARS {
            let first_key = format!("bazi.{first_pillar}_pillar");
            let second_key = format!("bazi.{second_pillar}_pillar");
            evaluation.bazi_possible += branch_element_weight + branch_interaction_weight;
            let first_fact = find_fact(first, &first_key);
            let second_fact = find_fact(second, &second_key);
            let first_value = first_fact.and_then(fact_value);
            let second_value = second_fact.and_then(fact_value);
            let (Some(first_value), Some(second_value)) = (first_value, second_value) else {
                unknown(evaluation, "first", first, &first_key, first_fact);
                unknown(evaluation, "second", second, &second_key, second_fact);
                continue;
            };
            let (Some(first_branch), Some(second_branch)) =
                (branch_index(first_value), branch_index(second_value))
            else {
                continue;
            };
            let Some(first_fact) = first_fact else {
                continue;
            };
            let Some(second_fact) = second_fact else {
                continue;
            };
            let (Some(first_element), Some(second_element)) = (
                first_value["branch_element"].as_str(),
                second_value["branch_element"].as_str(),
            ) else {
                continue;
            };
            evaluation.bazi_available += branch_element_weight + branch_interaction_weight;
            let (element_finding, element_sign) = element_relation(first_element, second_element);
            add_rule(
                evaluation,
                format!("bazi.branch.elements.{first_pillar}.{second_pillar}"),
                RuleDomain::BaziBranchElements,
                element_finding,
                format!("{first_element} to {second_element}"),
                first_fact,
                second_fact,
                branch_element_weight,
                element_sign * 0.5,
            );
            let interaction = branch_interaction(first_branch, second_branch);
            let (finding, sign, description) = match interaction {
                Some(true) => (RuleFinding::SixCombination, 1.0, "six combination"),
                Some(false) => (RuleFinding::SixClash, -1.0, "six clash"),
                None => (
                    RuleFinding::NoSixCombinationOrClash,
                    0.0,
                    "no six combination or clash",
                ),
            };
            add_rule(
                evaluation,
                format!("bazi.branch.{}.{}", first_pillar, second_pillar),
                RuleDomain::BaziBranchInteraction,
                finding,
                format!("{description}: {} and {}", BRANCHES[first_branch], BRANCHES[second_branch]),
                first_fact,
                second_fact,
                branch_interaction_weight,
                sign,
            );
        }
    }
}

fn evaluate_day_master(
    first: &ChartRevision,
    second: &ChartRevision,
    evaluation: &mut Evaluation,
    weight: f64,
) {
    evaluation.bazi_possible += weight;
    let first_key = "bazi.day_pillar";
    let second_key = "bazi.day_pillar";
    let first_fact = find_fact(first, first_key);
    let second_fact = find_fact(second, second_key);
    let first_value = first_fact.and_then(fact_value);
    let second_value = second_fact.and_then(fact_value);
    let (Some(first_value), Some(second_value)) = (first_value, second_value) else {
        unknown(evaluation, "first", first, first_key, first_fact);
        unknown(evaluation, "second", second, second_key, second_fact);
        return;
    };
    let (Some(first_element), Some(second_element)) = (
        first_value["stem_element"].as_str(),
        second_value["stem_element"].as_str(),
    ) else {
        return;
    };
    let (finding, sign) = element_relation(first_element, second_element);
    let (Some(first_fact), Some(second_fact)) = (first_fact, second_fact) else {
        return;
    };
    evaluation.bazi_available += weight;
    add_rule(
        evaluation,
        "bazi.day_master.element".into(),
        RuleDomain::BaziDayMaster,
        finding,
        format!("Day-Master element {first_element} to {second_element}"),
        first_fact,
        second_fact,
        weight,
        sign * 0.5,
    );
}

fn find_fact<'a>(chart: &'a ChartRevision, key: &str) -> Option<&'a ChartFact> {
    chart.facts.iter().find(|fact| fact.key == key)
}

fn fact_value(fact: &ChartFact) -> Option<&Value> {
    if matches!(fact.status, FactStatus::Computed | FactStatus::UserCorrected) {
        fact.value.as_ref()
    } else {
        None
    }
}

fn branch_index(value: &Value) -> Option<usize> {
    value["branch_index"]
        .as_u64()
        .and_then(|index| usize::try_from(index).ok())
        .filter(|index| *index < BRANCHES.len())
        .or_else(|| {
            let branch = value["branch"].as_str()?;
            BRANCHES.iter().position(|candidate| *candidate == branch)
        })
}

fn element_relation(first: &str, second: &str) -> (RuleFinding, f64) {
    let first_index = ELEMENTS.iter().position(|element| *element == first);
    let second_index = ELEMENTS.iter().position(|element| *element == second);
    match (first_index, second_index) {
        (Some(a), Some(b)) if a == b => (RuleFinding::SameElement, 1.0),
        (Some(a), Some(b))
            if (a + 1) % ELEMENTS.len() == b || (b + 1) % ELEMENTS.len() == a =>
        {
            (RuleFinding::Generates, 1.0)
        }
        (Some(a), Some(b)) if controls(a) == b || controls(b) == a => {
            (RuleFinding::Controls, -1.0)
        }
        _ => (RuleFinding::SameElement, 0.0),
    }
}

fn controls(index: usize) -> usize {
    [2, 3, 4, 0, 1][index]
}

fn branch_interaction(first: usize, second: usize) -> Option<bool> {
    if COMBINATIONS.contains(&(first, second)) || COMBINATIONS.contains(&(second, first)) {
        Some(true)
    } else if CLASHES.contains(&(first, second)) || CLASHES.contains(&(second, first)) {
        Some(false)
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn add_rule(
    evaluation: &mut Evaluation,
    id: String,
    domain: RuleDomain,
    finding: RuleFinding,
    detail: String,
    first_fact: &ChartFact,
    second_fact: &ChartFact,
    weight: f64,
    signed_strength: f64,
) {
    let contribution = weight * signed_strength;
    evaluation.contribution += contribution;
    evaluation.rules.push(RuleEvidence {
        id,
        domain,
        finding,
        detail,
        evidence: vec![
            evidence_reference(
                "first",
                "bazi.four-pillars",
                &first_fact.id,
                &first_fact.key,
                first_fact.status,
            ),
            evidence_reference(
                "second",
                "bazi.four-pillars",
                &second_fact.id,
                &second_fact.key,
                second_fact.status,
            ),
        ],
        weight,
        contribution,
        orb_degrees: None,
    });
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
