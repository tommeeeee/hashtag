use super::*;
use crate::domain::chart_generation::ChartFact;

const PILLARS: [&str; 4] = ["year", "month", "day", "hour"];
const ELEMENTS: [&str; 5] = ["wood", "fire", "earth", "metal", "water"];
const STEMS: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
const BRANCHES: [&str; 12] = [
    "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥",
];
const BRANCH_ELEMENTS: [&str; 12] = [
    "water", "earth", "wood", "wood", "earth", "fire", "fire", "earth", "metal", "metal",
    "earth", "water",
];
const SIX_COMBINATIONS: [(usize, usize); 6] =
    [(0, 1), (2, 11), (3, 10), (4, 9), (5, 8), (6, 7)];
const SIX_CLASHES: [(usize, usize); 6] =
    [(0, 6), (1, 7), (2, 8), (3, 9), (4, 10), (5, 11)];
const ELEMENT_RELATION_WEIGHT: f64 = 0.25;
const BRANCH_INTERACTION_WEIGHT: f64 = 1.0;
const DAY_MASTER_WEIGHT: f64 = 1.0;

struct BranchFact<'a> {
    pillar: &'static str,
    name: &'static str,
    index: usize,
    element: &'static str,
    fact: &'a ChartFact,
}

#[derive(Clone, Copy)]
struct DayMasterFact<'a> {
    stem: &'a str,
    polarity: &'a str,
    element: &'static str,
    fact: &'a ChartFact,
}

pub(super) fn evaluate(
    first: &ChartRevision,
    second: &ChartRevision,
    evaluation: &mut Evaluation,
) {
    let first_master = day_master(first);
    let second_master = day_master(second);
    evaluation.bazi_possible += BAZI_DOMAIN_WEIGHT * DAY_MASTER_WEIGHT;
    if let (Some(first_master), Some(second_master)) =
        (first_master, second_master)
    {
        let (finding, polarity, relation) =
            element_relation(first_master.element, second_master.element);
        let weight = BAZI_DOMAIN_WEIGHT * DAY_MASTER_WEIGHT;
        let contribution = weight * polarity;
        evaluation.bazi_available += weight;
        evaluation.bazi_contribution += contribution;
        evaluation.rules.push(RuleEvidence {
            id: "bazi.day_master.element_relation".into(),
            domain: RuleDomain::BaziDayMaster,
            finding,
            aspect: None,
            detail: format!(
                "Day Masters {} ({}/{}) to {} ({}/{}): {relation}.",
                first_master.stem,
                first_master.element,
                first_master.polarity,
                second_master.stem,
                second_master.element,
                second_master.polarity
            ),
            evidence: vec![
                reference("first", first_master.fact),
                reference("second", second_master.fact),
            ],
            weight,
            contribution,
            orb_degrees: None,
            orb_deviation_degrees: None,
        });
    } else {
        if first_master.is_none() {
            record_pillar_unknown(first, "first", "day", evaluation);
        }
        if second_master.is_none() {
            record_pillar_unknown(second, "second", "day", evaluation);
        }
    }

    let first_branches = branches(first, "first", evaluation);
    let second_branches = branches(second, "second", evaluation);
    let pair_possible = (ELEMENT_RELATION_WEIGHT + BRANCH_INTERACTION_WEIGHT)
        * BAZI_DOMAIN_WEIGHT;
    evaluation.bazi_possible += 16.0 * pair_possible;
    for first_branch in &first_branches {
        for second_branch in &second_branches {
            element_rule(first_branch, second_branch, evaluation);
            branch_rule(first_branch, second_branch, evaluation);
        }
    }
}

fn day_master<'a>(
    chart: &'a ChartRevision,
) -> Option<DayMasterFact<'a>> {
    let fact = find_fact(chart, "bazi.day_pillar");
    let fact = fact?;
    let value = fact_value(fact)?;
    let stem = value["stem"].as_str()?;
    let polarity = value["yin_yang"].as_str()?;
    let stem_index = STEMS.iter().position(|known_stem| *known_stem == stem)?;
    let element = element_name(value["stem_element"].as_str()?)?;
    let expected_polarity = if stem_index % 2 == 0 { "yang" } else { "yin" };
    if element != ELEMENTS[stem_index / 2] || polarity != expected_polarity {
        return None;
    }
    Some(DayMasterFact {
        stem,
        polarity,
        element,
        fact,
    })
}

fn branches<'a>(
    chart: &'a ChartRevision,
    participant: &str,
    evaluation: &mut Evaluation,
) -> Vec<BranchFact<'a>> {
    let time_is_exact = chart.context["birth_time_precision"].as_str() == Some("exact")
        && matches!(
            chart.context["time_precision"].as_str(),
            Some("minute" | "second")
        );
    PILLARS
        .iter()
        .filter_map(|pillar| {
            let key = format!("bazi.{pillar}_pillar");
            let fact = find_fact(chart, &key);
            if *pillar == "hour" && !time_is_exact {
                record_pillar_unknown(chart, participant, pillar, evaluation);
                return None;
            }
            let parsed = fact.and_then(|fact| {
                let value = fact_value(fact)?;
                let name = value["branch"].as_str()?;
                let index = BRANCHES.iter().position(|branch| *branch == name)?;
                let element = element_name(value["branch_element"].as_str()?)?;
                Some((index, element, fact))
            });
            match parsed {
                Some((index, element, fact)) if element == BRANCH_ELEMENTS[index] =>
                {
                    Some(BranchFact {
                        pillar: *pillar,
                        name: BRANCHES[index],
                        index,
                        element,
                        fact,
                    })
                }
                _ => {
                    record_pillar_unknown(chart, participant, pillar, evaluation);
                    None
                }
            }
        })
        .collect()
}

fn element_rule(
    first: &BranchFact<'_>,
    second: &BranchFact<'_>,
    evaluation: &mut Evaluation,
) {
    let (finding, polarity, relation) = element_relation(first.element, second.element);
    let weight = BAZI_DOMAIN_WEIGHT * ELEMENT_RELATION_WEIGHT;
    let contribution = weight * polarity;
    evaluation.bazi_available += weight;
    evaluation.bazi_contribution += contribution;
    evaluation.rules.push(RuleEvidence {
        id: format!(
            "bazi.branch_elements.{}.{}",
            first.pillar, second.pillar
        ),
        domain: RuleDomain::BaziBranchElements,
        finding,
        aspect: None,
        detail: format!(
            "{} branch {} ({}) to {} branch {} ({}): {relation}.",
            first.pillar, first.name, first.element, second.pillar, second.name, second.element
        ),
        evidence: vec![reference("first", first.fact), reference("second", second.fact)],
        weight,
        contribution,
        orb_degrees: None,
        orb_deviation_degrees: None,
    });
}

fn branch_rule(
    first: &BranchFact<'_>,
    second: &BranchFact<'_>,
    evaluation: &mut Evaluation,
) {
    let (finding, polarity, relation) = if contains_pair(SIX_COMBINATIONS, first.index, second.index)
    {
        (RuleFinding::SixCombination, 1.0, "six-branch combination")
    } else if contains_pair(SIX_CLASHES, first.index, second.index) {
        (RuleFinding::SixClash, -1.0, "six-branch clash")
    } else {
        (
            RuleFinding::NoSixCombinationOrClash,
            0.0,
            "no six-combination or six-clash pair",
        )
    };
    let weight = BAZI_DOMAIN_WEIGHT * BRANCH_INTERACTION_WEIGHT;
    let contribution = weight * polarity;
    evaluation.bazi_available += weight;
    evaluation.bazi_contribution += contribution;
    evaluation.rules.push(RuleEvidence {
        id: format!("bazi.branch.{}.{}", first.pillar, second.pillar),
        domain: RuleDomain::BaziBranchInteraction,
        finding,
        aspect: None,
        detail: format!(
            "{} branch {} and {} branch {}: {relation}.",
            first.pillar, first.name, second.pillar, second.name
        ),
        evidence: vec![reference("first", first.fact), reference("second", second.fact)],
        weight,
        contribution,
        orb_degrees: None,
        orb_deviation_degrees: None,
    });
}

fn element_relation(
    first: &str,
    second: &str,
) -> (RuleFinding, f64, &'static str) {
    if first == second {
        return (RuleFinding::SameElement, 0.5, "same element");
    }
    let first_index = ELEMENTS.iter().position(|element| *element == first);
    let second_index = ELEMENTS.iter().position(|element| *element == second);
    let (Some(first_index), Some(second_index)) = (first_index, second_index) else {
        return (RuleFinding::Controls, 0.0, "unrecognized element relation");
    };
    if (first_index + 1) % ELEMENTS.len() == second_index {
        (
            RuleFinding::Generates,
            0.5,
            "first element generates second",
        )
    } else if (second_index + 1) % ELEMENTS.len() == first_index {
        (
            RuleFinding::Generates,
            0.5,
            "second element generates first",
        )
    } else if controls(first_index, second_index) {
        (
            RuleFinding::Controls,
            -0.5,
            "first element controls second",
        )
    } else {
        (
            RuleFinding::Controls,
            -0.5,
            "second element controls first",
        )
    }
}

fn controls(first: usize, second: usize) -> bool {
    matches!((first, second), (0, 2) | (2, 4) | (4, 1) | (1, 3) | (3, 0))
}

fn contains_pair(pairs: [(usize, usize); 6], first: usize, second: usize) -> bool {
    pairs
        .iter()
        .any(|(left, right)| (*left == first && *right == second) || (*left == second && *right == first))
}

fn element_name(element: &str) -> Option<&'static str> {
    ELEMENTS.iter().copied().find(|value| *value == element)
}

fn find_fact<'a>(chart: &'a ChartRevision, key: &str) -> Option<&'a ChartFact> {
    chart.facts.iter().find(|fact| fact.key == key)
}

fn reference(participant: &str, fact: &ChartFact) -> EvidenceReference {
    evidence_reference(
        participant,
        "bazi.four-pillars",
        &fact.id,
        &fact.key,
        fact.status,
    )
}

fn record_pillar_unknown(
    chart: &ChartRevision,
    participant: &str,
    pillar: &str,
    evaluation: &mut Evaluation,
) {
    let key = format!("bazi.{pillar}_pillar");
    let fact = find_fact(chart, &key);
    let (status, reason) = fact_reason(fact);
    add_unknown(
        evaluation,
        UnknownEvidence {
            participant: participant.into(),
            chart_system: "bazi.four-pillars".into(),
            fact_id: fact.map_or_else(|| key.clone(), |fact| fact.id.clone()),
            fact_key: key,
            status,
            reason,
        },
    );
}
