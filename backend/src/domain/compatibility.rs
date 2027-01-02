//! Deterministic, evidence-only compatibility analysis over confirmed chart revisions.
//! This is a symbolic index, not a relationship prediction or probability.

mod bazi;
mod western;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::chart_generation::{
    ChartRevision, FactStatus, BAZI_CALCULATION_VERSION, CHART_SCHEMA_VERSION,
    WESTERN_CALCULATION_VERSION,
};

const WESTERN_DOMAIN_WEIGHT: f64 = 0.60;
const BAZI_DOMAIN_WEIGHT: f64 = 0.40;
pub const COMPATIBILITY_ALGORITHM_VERSION: &str = "hashtag.chart-compatibility.v1";
pub const COMPATIBILITY_INTERPRETATION_VERSION: &str = "symbolic-index-not-prediction.v1";

#[derive(Clone, Copy, Debug)]
pub struct CompatibilityParticipant<'a> {
    pub western: &'a ChartRevision,
    pub bazi: &'a ChartRevision,
    pub expected_western_revision: u32,
    pub expected_bazi_revision: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MutualConsent {
    /// Explicit assent from the first chart owner to this pairwise use.
    pub first: bool,
    /// Explicit assent from the second chart owner to this pairwise use.
    pub second: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct CompatibilityRequest<'a> {
    pub first: CompatibilityParticipant<'a>,
    pub second: CompatibilityParticipant<'a>,
    pub mutual_consent: MutualConsent,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GateStatus {
    Ready,
    AwaitingMutualConsent,
    AwaitingConfirmation,
    RevisionMismatch,
    NotMatchingEligible,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EligibilityIssueCode {
    MutualConsentMissing,
    RevisionMismatch,
    RevisionUnconfirmed,
    MatchingConsentMissing,
    AstrologyConsentMissing,
    UnsupportedChart,
    InconsistentSubject,
    InconsistentChartInputs,
    DuplicateSubject,
    DatePrecisionInsufficient,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EligibilityIssue {
    pub participant: String,
    pub chart: Option<String>,
    pub code: EligibilityIssueCode,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuleDomain {
    WesternSynastry,
    BaziDayMaster,
    BaziBranchElements,
    BaziBranchInteraction,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuleFinding {
    MajorAspect,
    NoMajorAspectWithinOrb,
    SameElement,
    Generates,
    Controls,
    SixCombination,
    SixClash,
    NoSixCombinationOrClash,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct EvidenceReference {
    pub participant: String,
    pub chart_system: String,
    pub fact_id: String,
    pub fact_key: String,
    pub status: FactStatus,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RuleEvidence {
    pub id: String,
    pub domain: RuleDomain,
    pub finding: RuleFinding,
    pub aspect: Option<String>,
    pub detail: String,
    pub evidence: Vec<EvidenceReference>,
    /// Maximum absolute contribution under this rule's configured weighting.
    pub weight: f64,
    /// Signed symbolic-index contribution. This has no predictive interpretation.
    pub contribution: f64,
    /// Configured aspect orb, when this is a Western aspect rule.
    pub orb_degrees: Option<f64>,
    /// Actual distance from exact aspect, when an aspect was found.
    pub orb_deviation_degrees: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct UnknownEvidence {
    pub participant: String,
    pub chart_system: String,
    pub fact_id: String,
    pub fact_key: String,
    pub status: FactStatus,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DomainCoverage {
    pub available_weight: f64,
    pub possible_weight: f64,
    pub percent: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CompatibilityCoverage {
    pub western_synastry: DomainCoverage,
    pub bazi: DomainCoverage,
    pub overall: DomainCoverage,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChartSchool {
    pub participant: String,
    pub chart_system: String,
    pub school: String,
    pub calculation_version: String,
    pub date_precision: String,
    pub time_precision: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CompatibilityMethod {
    pub western_domain_weight: f64,
    pub bazi_domain_weight: f64,
    pub western_aspects: Vec<String>,
    pub bazi_conventions: Vec<String>,
    pub interpretation: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CompatibilityReport {
    pub gate: GateStatus,
    pub eligibility_issues: Vec<EligibilityIssue>,
    pub schools: Vec<ChartSchool>,
    pub method: CompatibilityMethod,
    /// A deterministic symbolic index, not a probability, prediction, or ranking.
    /// `None` when the gate is closed or no weighted evidence is available.
    pub index: Option<f64>,
    pub coverage: CompatibilityCoverage,
    pub rules: Vec<RuleEvidence>,
    pub unknowns: Vec<UnknownEvidence>,
}

#[derive(Default)]
struct Evaluation {
    rules: Vec<RuleEvidence>,
    unknowns: Vec<UnknownEvidence>,
    western_available: f64,
    western_possible: f64,
    bazi_available: f64,
    bazi_possible: f64,
    western_contribution: f64,
    bazi_contribution: f64,
}

/// Evaluate charts without I/O. Both owners must explicitly assent, and both
/// systems for each owner must be confirmed at the caller's expected revisions.
pub fn evaluate(request: CompatibilityRequest<'_>) -> CompatibilityReport {
    let schools = vec![
        school("first", "western.natal", request.first.western),
        school("first", "bazi.four-pillars", request.first.bazi),
        school("second", "western.natal", request.second.western),
        school("second", "bazi.four-pillars", request.second.bazi),
    ];
    let eligibility_issues = eligibility_issues(&request);
    let gate = gate_status(&eligibility_issues);
    let method = method();
    let mut evaluation = Evaluation::default();
    if gate == GateStatus::Ready {
        western::evaluate(
            request.first.western,
            request.second.western,
            &mut evaluation,
        );
        bazi::evaluate(request.first.bazi, request.second.bazi, &mut evaluation);
    }

    let western = coverage(evaluation.western_available, evaluation.western_possible);
    let bazi = coverage(evaluation.bazi_available, evaluation.bazi_possible);
    let overall = if gate == GateStatus::Ready {
        let weighted_coverage = WESTERN_DOMAIN_WEIGHT * western.percent / 100.0
            + BAZI_DOMAIN_WEIGHT * bazi.percent / 100.0;
        coverage(weighted_coverage, 1.0)
    } else {
        coverage(0.0, 0.0)
    };
    let western_has_evidence = evaluation.western_available > 0.0;
    let bazi_has_evidence = evaluation.bazi_available > 0.0;
    let active_western_weight = if western_has_evidence {
        WESTERN_DOMAIN_WEIGHT
    } else {
        0.0
    };
    let active_bazi_weight = if bazi_has_evidence {
        BAZI_DOMAIN_WEIGHT
    } else {
        0.0
    };
    let active_domain_weight = active_western_weight + active_bazi_weight;
    let index = if gate == GateStatus::Ready && active_domain_weight > 0.0 {
        let western_contribution = if western_has_evidence {
            WESTERN_DOMAIN_WEIGHT * evaluation.western_contribution / evaluation.western_available
        } else {
            0.0
        };
        let bazi_contribution = if bazi_has_evidence {
            BAZI_DOMAIN_WEIGHT * evaluation.bazi_contribution / evaluation.bazi_available
        } else {
            0.0
        };
        let domain_contribution = western_contribution + bazi_contribution;
        Some((50.0 + 50.0 * domain_contribution / active_domain_weight).clamp(0.0, 100.0))
    } else {
        None
    };

    CompatibilityReport {
        gate,
        eligibility_issues,
        schools,
        method,
        index,
        coverage: CompatibilityCoverage {
            western_synastry: western,
            bazi,
            overall,
        },
        rules: evaluation.rules,
        unknowns: evaluation.unknowns,
    }
}

fn coverage(available_weight: f64, possible_weight: f64) -> DomainCoverage {
    DomainCoverage {
        available_weight,
        possible_weight,
        percent: if possible_weight > 0.0 {
            (100.0 * available_weight / possible_weight).clamp(0.0, 100.0)
        } else {
            0.0
        },
    }
}

fn school(participant: &str, chart_system: &str, chart: &ChartRevision) -> ChartSchool {
    ChartSchool {
        participant: participant.into(),
        chart_system: chart_system.into(),
        school: chart.school.clone(),
        calculation_version: chart.calculation_version.clone(),
        date_precision: chart.context["birth_date_precision"]
            .as_str()
            .unwrap_or("unknown")
            .into(),
        time_precision: chart.context["birth_time_precision"]
            .as_str()
            .unwrap_or("unknown")
            .into(),
    }
}

fn method() -> CompatibilityMethod {
    CompatibilityMethod {
        western_domain_weight: WESTERN_DOMAIN_WEIGHT,
        bazi_domain_weight: BAZI_DOMAIN_WEIGHT,
        western_aspects: vec![
            "Tropical geocentric ecliptic longitudes from confirmed western.natal facts only."
                .into(),
            "Conjunction, sextile, square, trine, and opposition; nearest eligible major aspect only."
                .into(),
            "Conjunction/opposition orb: 8 degrees when either body is Sun or Moon, otherwise 6; sextile 4; square/trine 6."
                .into(),
            "Trine/sextile contribution is positive, square/opposition negative, conjunction neutral; contribution fades linearly to zero at the orb limit."
                .into(),
            "Body salience weights: Sun/Moon 1.4, Venus/Mars 1.2, Mercury/Saturn 1.0, Jupiter 0.8, Uranus/Neptune/Pluto 0.5; pair weight is their product."
                .into(),
        ],
        bazi_conventions: vec![
            "Use the chart's bazi.four-pillars school and calculation facts; no pillar or stem is reconstructed."
                .into(),
            "Day-Master element relation uses wood -> fire -> earth -> metal -> water -> wood and the controls wood -> earth -> water -> fire -> metal -> wood."
                .into(),
            "Day-Master rule weight 1.0; same/generating relation contributes +0.5, controlling relation -0.5; recorded stem and polarity plus ordered direction are retained in evidence."
                .into(),
            "Compare all available cross-chart pillar branches for five-element relation (weight 0.25; same/generating +0.5, control -0.5) and the six traditional branch combinations/clashes (weight 1.0; combination +1, clash -1, other pair 0)."
                .into(),
            "BaZi domain weight 0.40; Western domain weight 0.60. Contributions normalize within each domain, then available domains are combined using those weights around a neutral-50 baseline."
                .into(),
        ],
        interpretation: "The index summarizes this implementation's declared symbolic conventions only. It is not empirical compatibility, advice, probability, or a prediction about either person or relationship.".into(),
    }
}

fn eligibility_issues(request: &CompatibilityRequest<'_>) -> Vec<EligibilityIssue> {
    let mut issues = Vec::new();
    for (participant_name, participant) in [("first", request.first), ("second", request.second)] {
        validate_chart(
            participant_name,
            "western.natal",
            participant.western,
            participant.expected_western_revision,
            "western.natal",
            "tropical.geocentric.no-houses",
            WESTERN_CALCULATION_VERSION,
            &mut issues,
        );
        validate_chart(
            participant_name,
            "bazi.four-pillars",
            participant.bazi,
            participant.expected_bazi_revision,
            "bazi.four-pillars",
            "solar-terms.local-midnight",
            BAZI_CALCULATION_VERSION,
            &mut issues,
        );
        if participant.western.subject_ref != participant.bazi.subject_ref {
            issues.push(issue(
                participant_name,
                None,
                EligibilityIssueCode::InconsistentSubject,
                "The Western and BaZi revisions do not belong to the same chart subject.",
            ));
        }
        if [
            "birth_date",
            "birth_date_precision",
            "birth_time_local",
            "birth_time_precision",
            "timezone",
            "utc_offset_seconds",
        ]
        .iter()
        .any(|key| participant.western.context[*key] != participant.bazi.context[*key])
        {
            issues.push(issue(
                participant_name,
                None,
                EligibilityIssueCode::InconsistentChartInputs,
                "The Western and BaZi revisions were generated with different birth-date or time inputs.",
            ));
        }
        if participant.western.context["birth_date_precision"].as_str() != Some("exact")
            || participant.bazi.context["birth_date_precision"].as_str() != Some("exact")
        {
            issues.push(issue(
                participant_name,
                None,
                EligibilityIssueCode::DatePrecisionInsufficient,
                "Compatibility requires an exact saved birth date.",
            ));
        }
    }
    if request.first.western.subject_ref == request.second.western.subject_ref {
        issues.push(issue(
            "pair",
            None,
            EligibilityIssueCode::DuplicateSubject,
            "The two chart subjects must be distinct.",
        ));
    }
    if !request.mutual_consent.first || !request.mutual_consent.second {
        issues.push(issue(
            "pair",
            None,
            EligibilityIssueCode::MutualConsentMissing,
            "Both chart owners must explicitly consent to this pairwise matching use.",
        ));
    }
    issues
}

fn validate_chart(
    participant: &str,
    chart_label: &str,
    chart: &ChartRevision,
    expected_revision: u32,
    expected_system: &str,
    expected_school: &str,
    expected_calculation_version: &str,
    issues: &mut Vec<EligibilityIssue>,
) {
    if chart.schema_version != CHART_SCHEMA_VERSION
        || chart.system != expected_system
        || chart.school != expected_school
        || chart.calculation_version != expected_calculation_version
    {
        issues.push(issue(
            participant,
            Some(chart_label),
            EligibilityIssueCode::UnsupportedChart,
            "The chart schema, system, school, or calculation version is outside this engine's declared scope.",
        ));
    }
    if chart.revision != expected_revision {
        issues.push(issue(
            participant,
            Some(chart_label),
            EligibilityIssueCode::RevisionMismatch,
            "The supplied revision differs from the caller's expected current revision.",
        ));
    }
    if chart.review["status"].as_str() != Some("confirmed")
        || chart.review["confirmed_revision"].as_u64() != Some(u64::from(chart.revision))
    {
        issues.push(issue(
            participant,
            Some(chart_label),
            EligibilityIssueCode::RevisionUnconfirmed,
            "The chart revision has not been explicitly confirmed as the same revision.",
        ));
    }
    if chart.consent["astrology_consent"].as_bool() != Some(true) {
        issues.push(issue(
            participant,
            Some(chart_label),
            EligibilityIssueCode::AstrologyConsentMissing,
            "The chart revision does not record astrology consent.",
        ));
    }
    if chart.consent["use_for_matching"].as_bool() != Some(true) {
        issues.push(issue(
            participant,
            Some(chart_label),
            EligibilityIssueCode::MatchingConsentMissing,
            "The chart revision is not marked eligible for matching use.",
        ));
    }
}

fn issue(
    participant: &str,
    chart: Option<&str>,
    code: EligibilityIssueCode,
    detail: &str,
) -> EligibilityIssue {
    EligibilityIssue {
        participant: participant.into(),
        chart: chart.map(str::to_owned),
        code,
        detail: detail.into(),
    }
}

fn gate_status(issues: &[EligibilityIssue]) -> GateStatus {
    if issues
        .iter()
        .any(|issue| issue.code == EligibilityIssueCode::MutualConsentMissing)
    {
        GateStatus::AwaitingMutualConsent
    } else if issues
        .iter()
        .any(|issue| issue.code == EligibilityIssueCode::RevisionMismatch)
    {
        GateStatus::RevisionMismatch
    } else if issues
        .iter()
        .any(|issue| issue.code == EligibilityIssueCode::RevisionUnconfirmed)
    {
        GateStatus::AwaitingConfirmation
    } else if !issues.is_empty() {
        GateStatus::NotMatchingEligible
    } else {
        GateStatus::Ready
    }
}

fn evidence_reference(
    participant: &str,
    chart_system: &str,
    fact_id: &str,
    fact_key: &str,
    status: FactStatus,
) -> EvidenceReference {
    EvidenceReference {
        participant: participant.into(),
        chart_system: chart_system.into(),
        fact_id: fact_id.into(),
        fact_key: fact_key.into(),
        status,
    }
}

fn fact_reason(fact: Option<&super::chart_generation::ChartFact>) -> (FactStatus, String) {
    match fact {
        Some(fact) => (
            fact.status,
            fact.reason
                .clone()
                .unwrap_or_else(|| format!("Fact status is {:?}.", fact.status)),
        ),
        None => (
            FactStatus::Unknown,
            "The generated chart contains no such fact.".into(),
        ),
    }
}

fn add_unknown(evaluation: &mut Evaluation, unknown: UnknownEvidence) {
    let already_recorded = evaluation.unknowns.iter().any(|existing| {
        existing.participant == unknown.participant
            && existing.chart_system == unknown.chart_system
            && existing.fact_key == unknown.fact_key
    });
    if !already_recorded {
        evaluation.unknowns.push(unknown);
    }
}

fn fact_value(fact: &super::chart_generation::ChartFact) -> Option<&Value> {
    if matches!(
        fact.status,
        FactStatus::Computed | FactStatus::UserCorrected
    ) {
        fact.value.as_ref()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::chart_generation::{
        generate, BirthPlaceInput, BirthRecordInput, GeneratedCharts,
    };
    use serde_json::json;

    fn generated_pair(
        first_date: &str,
        second_date: &str,
        time: Option<&str>,
    ) -> (GeneratedCharts, GeneratedCharts) {
        fn create(date: &str, time: Option<&str>, subject: &str) -> GeneratedCharts {
            let input = BirthRecordInput {
                birth_date: date.into(),
                birth_time: time.map(str::to_owned),
                timezone: "UTC".into(),
                utc_offset_seconds: None,
                birth_date_entered: Some(date.into()),
                birth_date_precision: "exact".into(),
                birth_calendar: "gregorian".into(),
                birth_time_entered: time.map(str::to_owned),
                birth_time_precision: if time.is_some() {
                    "exact".into()
                } else {
                    "unknown".into()
                },
                birth_place: BirthPlaceInput {
                    id: "fixture".into(),
                    city: "Fixture".into(),
                    country: "Fixture".into(),
                    latitude: 0.0,
                    longitude: 0.0,
                },
                astrology_consent: true,
                birth_chart_matching_consent: true,
            };
            let mut charts = generate(&input, subject, 1, 1).unwrap();
            for chart in [&mut charts.western, &mut charts.bazi] {
                chart.review = json!({
                    "status":"confirmed",
                    "confirmed_revision":chart.revision
                });
            }
            charts
        }
        (
            create(first_date, time, "first"),
            create(second_date, time, "second"),
        )
    }

    fn request<'a>(
        first: &'a GeneratedCharts,
        second: &'a GeneratedCharts,
    ) -> CompatibilityRequest<'a> {
        CompatibilityRequest {
            first: CompatibilityParticipant {
                western: &first.western,
                bazi: &first.bazi,
                expected_western_revision: 1,
                expected_bazi_revision: 1,
            },
            second: CompatibilityParticipant {
                western: &second.western,
                bazi: &second.bazi,
                expected_western_revision: 1,
                expected_bazi_revision: 1,
            },
            mutual_consent: MutualConsent {
                first: true,
                second: true,
            },
        }
    }

    #[test]
    fn generated_same_moment_charts_produce_auditable_cross_chart_synastry() {
        let (first, second) = generated_pair("2000-01-01", "2000-01-01", Some("12:00"));
        let report = evaluate(request(&first, &second));

        assert_eq!(report.gate, GateStatus::Ready);
        assert!(report.index.is_some());
        assert!(report.coverage.western_synastry.percent > 0.0);
        let sun_conjunction = report
            .rules
            .iter()
            .find(|rule| rule.id == "western.sun.sun" && rule.finding == RuleFinding::MajorAspect);
        assert!(sun_conjunction.is_some());
        let rule = sun_conjunction.unwrap();
        assert!(rule.detail.contains("conjunction"));
        assert_eq!(rule.aspect.as_deref(), Some("conjunction"));
        assert_eq!(rule.orb_degrees, Some(8.0));
        assert_eq!(rule.orb_deviation_degrees, Some(0.0));
        assert_eq!(rule.evidence.len(), 2);
        assert!(rule.evidence.iter().all(|evidence| {
            evidence.fact_key.ends_with(".position") && evidence.status == FactStatus::Computed
        }));
    }

    #[test]
    fn generated_adjacent_day_pillars_expose_real_branch_combination_evidence() {
        let (first, second) = generated_pair("2000-01-07", "2000-01-08", Some("12:00"));
        let report = evaluate(request(&first, &second));
        assert_eq!(report.gate, GateStatus::Ready);
        assert!(report.rules.iter().any(|rule| {
            rule.id == "bazi.day_master.element_relation"
                && rule.detail.contains("甲")
                && rule.detail.contains("乙")
        }));
        assert!(report.rules.iter().any(|rule| {
            rule.id == "bazi.branch.day.day"
                && rule.finding == RuleFinding::SixCombination
                && rule.evidence.len() == 2
        }));

        let (first, clash) = generated_pair("2000-01-07", "2000-01-13", Some("12:00"));
        let clash_report = evaluate(request(&first, &clash));
        assert!(clash_report.rules.iter().any(|rule| {
            rule.id == "bazi.branch.day.day" && rule.finding == RuleFinding::SixClash
        }));
    }

    #[test]
    fn changing_only_one_birth_date_changes_its_chart_evidence_and_pair_index() {
        let (original_first, original_second) =
            generated_pair("2000-01-07", "2000-01-13", Some("12:00"));
        let (changed_first, unchanged_second) =
            generated_pair("2000-01-13", "2000-01-13", Some("12:00"));
        let original = evaluate(request(&original_first, &original_second));
        let changed = evaluate(request(&changed_first, &unchanged_second));

        let evidence_signature = |report: &CompatibilityReport, domain| {
            report
                .rules
                .iter()
                .filter(|rule| rule.domain == domain)
                .map(|rule| (rule.id.clone(), rule.finding, rule.contribution))
                .collect::<Vec<_>>()
        };
        assert_ne!(
            evidence_signature(&original, RuleDomain::WesternSynastry),
            evidence_signature(&changed, RuleDomain::WesternSynastry)
        );
        assert_ne!(
            evidence_signature(&original, RuleDomain::BaziBranchInteraction),
            evidence_signature(&changed, RuleDomain::BaziBranchInteraction)
        );
        assert_ne!(original.index, changed.index);
    }

    #[test]
    fn consent_and_confirmation_gates_are_distinct_from_chart_mismatch() {
        let (mut first, second) = generated_pair("2000-01-01", "1994-06-15", Some("12:00"));
        let mut consent_request = request(&first, &second);
        consent_request.mutual_consent.first = false;
        let consent_report = evaluate(consent_request);
        assert_eq!(consent_report.gate, GateStatus::AwaitingMutualConsent);
        assert!(consent_report.rules.is_empty());

        first.western.review = json!({"status":"pending","confirmed_revision":null});
        let confirmation_report = evaluate(request(&first, &second));
        assert_eq!(confirmation_report.gate, GateStatus::AwaitingConfirmation);
        assert!(confirmation_report.index.is_none());

        first.western.review = json!({
            "status":"confirmed",
            "confirmed_revision":first.western.revision
        });
        let mut stale_request = request(&first, &second);
        stale_request.first.expected_western_revision = 2;
        let stale_report = evaluate(stale_request);
        assert_eq!(stale_report.gate, GateStatus::RevisionMismatch);

        first.western.consent["use_for_matching"] = json!(false);
        let ineligible_report = evaluate(request(&first, &second));
        assert_eq!(ineligible_report.gate, GateStatus::NotMatchingEligible);

        first.western.consent["use_for_matching"] = json!(true);
        first.bazi.context["birth_date"] = json!("2000-01-02");
        let inconsistent_report = evaluate(request(&first, &second));
        assert_eq!(inconsistent_report.gate, GateStatus::NotMatchingEligible);
    }

    #[test]
    fn generated_date_only_charts_keep_missing_time_facts_unknown() {
        let (first, second) = generated_pair("2000-03-20", "1994-06-15", None);
        let report = evaluate(request(&first, &second));

        assert_eq!(report.gate, GateStatus::Ready);
        assert!(report
            .rules
            .iter()
            .all(|rule| rule.domain != RuleDomain::WesternSynastry));
        assert!(report.unknowns.iter().any(|unknown| {
            unknown.chart_system == "western.natal" && unknown.fact_key == "western.moon.position"
        }));
        assert!(report.unknowns.iter().any(|unknown| {
            unknown.chart_system == "bazi.four-pillars" && unknown.fact_key == "bazi.day_pillar"
        }));
    }
}
