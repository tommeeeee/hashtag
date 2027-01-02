//! Reciprocal, deterministic scoring of explicitly supplied match preferences.
//!
//! The scorer never infers missing facts or compatibility. It returns only scores,
//! coverage, and criterion identifiers; input facts such as income are not copied
//! into the result.

use std::fmt;

const BASIS_POINTS: u16 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MbtiType {
    Intj,
    Intp,
    Entj,
    Entp,
    Infj,
    Infp,
    Enfj,
    Enfp,
    Istj,
    Isfj,
    Estj,
    Esfj,
    Istp,
    Isfp,
    Estp,
    Esfp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Criterion {
    Age,
    Income,
    Country,
    Occupation,
    University,
    Interests,
    Goals,
    ExplicitStyles,
    OtherPreferences,
    Mbti,
    NatalSynastry,
    BaZi,
}

/// Values which the profile owner has explicitly permitted for matching.
///
/// `None` means unavailable. `Some(vec![])` means the value was supplied and
/// contains no entries; this distinction is important for coverage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchingConsent {
    pub mbti: bool,
    pub natal_synastry: bool,
    pub bazi: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetPreference {
    /// Every required value must be present in the other profile.
    pub required: Vec<String>,
    /// A soft preference: its score is the proportion of these values present.
    pub preferred: Vec<String>,
    pub weight_bps: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgePreference {
    pub min_years: Option<u8>,
    pub max_years: Option<u8>,
    /// If true, missing age or an out-of-range age makes the direction ineligible.
    pub required: bool,
    pub weight_bps: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IncomePreference {
    pub min_monthly_thb: Option<u32>,
    pub max_monthly_thb: Option<u32>,
    /// If true, missing income or income outside the range makes the direction
    /// ineligible.
    pub required: bool,
    pub weight_bps: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UniversityPreference {
    pub required: Option<String>,
    pub preferred: Option<String>,
    pub weight_bps: u32,
}

pub type TextPreference = UniversityPreference;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MbtiPreference {
    /// Exact types selected by the preference owner; no type-to-type affinity is
    /// inferred.
    pub preferred_types: Vec<MbtiType>,
    /// If true, a missing/non-consented type or a type outside the list rejects
    /// this direction.
    pub required: bool,
    pub weight_bps: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChartPreference {
    pub weight_bps: u32,
    /// A hard minimum chart score; requires mutual consent and chart evidence.
    pub hard_min_score_bps: Option<u16>,
    /// Minimum evidence coverage for the hard minimum to be evaluated.
    pub min_coverage_bps: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchPreferences {
    pub age: Option<AgePreference>,
    pub income: Option<IncomePreference>,
    pub country: Option<TextPreference>,
    pub occupation: Option<TextPreference>,
    pub university: Option<UniversityPreference>,
    pub interests: Option<SetPreference>,
    pub goals: Option<SetPreference>,
    /// Only self-reported/explicitly selected style values belong here.
    pub explicit_styles: Option<SetPreference>,
    pub other: Option<SetPreference>,
    pub mbti: Option<MbtiPreference>,
    pub natal_synastry: Option<ChartPreference>,
    pub bazi: Option<ChartPreference>,
}

/// A profile's matchable facts, consent, and preferences for the other person.
///
/// Self-declared matching facts only; birth dates and inferred appearance are not
/// part of this interface.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchProfile {
    pub age_years: Option<u8>,
    pub monthly_income_thb: Option<u32>,
    pub country: Option<String>,
    pub occupation: Option<String>,
    pub university: Option<String>,
    pub interests: Option<Vec<String>>,
    pub goals: Option<Vec<String>>,
    pub explicit_styles: Option<Vec<String>>,
    pub other: Option<Vec<String>>,
    pub mbti: Option<MbtiType>,
    pub consent: MatchingConsent,
    pub preferences: MatchPreferences,
}

/// A separately produced pairwise score. Each method can be absent independently.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChartEvidence {
    pub score_bps: u16,
    pub coverage_bps: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PairEvidence {
    pub natal_synastry: Option<ChartEvidence>,
    pub bazi: Option<ChartEvidence>,
}

/// The scoring result contains no raw profile facts or chart inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairScore {
    /// True only when both people pass all of their own hard requirements.
    pub eligible: bool,
    /// Symmetric mean of directional scores, or zero if either direction fails.
    pub score_bps: u16,
    /// Symmetric mean of directional coverage, independent of eligibility.
    pub coverage_bps: u16,
    /// A's preferences evaluated against B.
    pub a_to_b: DirectionalScore,
    /// B's preferences evaluated against A.
    pub b_to_a: DirectionalScore,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectionalScore {
    pub eligible: bool,
    pub score_bps: u16,
    pub coverage_bps: u16,
    pub dimensions: Vec<DimensionScore>,
    pub hard_failures: Vec<Criterion>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DimensionScore {
    pub criterion: Criterion,
    /// The requester's configured importance weight. Zero-weight dimensions can
    /// still explain a hard filter but do not affect aggregate score/coverage.
    pub weight_bps: u32,
    pub score_bps: u16,
    pub coverage_bps: u16,
    /// None means this criterion has no hard condition.
    pub hard_passed: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoringError {
    InvalidRange(Criterion),
    EmptyPreference(Criterion),
    InvalidBasisPoints(Criterion),
    DuplicatePreference(Criterion),
}

impl fmt::Display for ScoringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange(c) => write!(f, "invalid range for {c:?}"),
            Self::EmptyPreference(c) => write!(f, "empty preference for {c:?}"),
            Self::InvalidBasisPoints(c) => write!(f, "basis points out of range for {c:?}"),
            Self::DuplicatePreference(c) => write!(f, "duplicate preference for {c:?}"),
        }
    }
}

impl std::error::Error for ScoringError {}

/// Score both preference directions. The operation has no I/O or side effects.
pub fn score_pair(
    a: &MatchProfile,
    b: &MatchProfile,
    evidence: &PairEvidence,
) -> Result<PairScore, ScoringError> {
    validate_profile(a)?;
    validate_profile(b)?;
    validate_evidence(evidence)?;

    let a_to_b = score_direction(a, b, evidence);
    let b_to_a = score_direction(b, a, evidence);
    let eligible = a_to_b.eligible && b_to_a.eligible;
    let score_bps = if eligible {
        mean(a_to_b.score_bps, b_to_a.score_bps)
    } else {
        0
    };

    Ok(PairScore {
        eligible,
        score_bps,
        coverage_bps: mean(a_to_b.coverage_bps, b_to_a.coverage_bps),
        a_to_b,
        b_to_a,
    })
}

fn validate_profile(profile: &MatchProfile) -> Result<(), ScoringError> {
    let preferences = &profile.preferences;

    if let Some(p) = &preferences.age {
        validate_weight(p.weight_bps, Criterion::Age)?;
        validate_range(p.min_years, p.max_years, Criterion::Age)?;
    }
    if let Some(p) = &preferences.income {
        validate_weight(p.weight_bps, Criterion::Income)?;
        validate_range(p.min_monthly_thb, p.max_monthly_thb, Criterion::Income)?;
    }
    for (p, criterion) in [
        (&preferences.country, Criterion::Country),
        (&preferences.occupation, Criterion::Occupation),
    ] {
        if let Some(p) = p {
            validate_text_pair(p.required.as_deref(), p.preferred.as_deref(), criterion)?;
            validate_weight(p.weight_bps, criterion)?;
        }
    }
    if let Some(p) = &preferences.university {
        validate_text_pair(
            p.required.as_deref(),
            p.preferred.as_deref(),
            Criterion::University,
        )?;
        validate_weight(p.weight_bps, Criterion::University)?;
    }
    for (p, criterion) in [
        (&preferences.interests, Criterion::Interests),
        (&preferences.goals, Criterion::Goals),
        (&preferences.explicit_styles, Criterion::ExplicitStyles),
        (&preferences.other, Criterion::OtherPreferences),
    ] {
        if let Some(p) = p {
            validate_set(p, criterion)?;
        }
    }
    if let Some(p) = &preferences.mbti {
        validate_weight(p.weight_bps, Criterion::Mbti)?;
        if p.preferred_types.is_empty() {
            return Err(ScoringError::EmptyPreference(Criterion::Mbti));
        }
        let mut types = p.preferred_types.clone();
        types.sort_by_key(|value| format!("{value:?}"));
        types.dedup();
        if types.len() != p.preferred_types.len() {
            return Err(ScoringError::DuplicatePreference(Criterion::Mbti));
        }
    }
    for (p, criterion) in [
        (&preferences.natal_synastry, Criterion::NatalSynastry),
        (&preferences.bazi, Criterion::BaZi),
    ] {
        if let Some(p) = p {
            validate_weight(p.weight_bps, criterion)?;
            validate_bps(p.min_coverage_bps, criterion)?;
            if p.hard_min_score_bps.is_none() && p.weight_bps == 0 {
                return Err(ScoringError::EmptyPreference(criterion));
            }
            if let Some(minimum) = p.hard_min_score_bps {
                validate_bps(minimum, criterion)?;
            }
        }
    }
    Ok(())
}

fn validate_range<T: Copy + Ord>(
    min: Option<T>,
    max: Option<T>,
    criterion: Criterion,
) -> Result<(), ScoringError> {
    if min.is_none() && max.is_none() || min.zip(max).is_some_and(|(lo, hi)| lo > hi) {
        return Err(ScoringError::InvalidRange(criterion));
    }
    Ok(())
}

fn validate_text_pair(
    required: Option<&str>,
    preferred: Option<&str>,
    criterion: Criterion,
) -> Result<(), ScoringError> {
    if required.is_none() && preferred.is_none() {
        return Err(ScoringError::EmptyPreference(criterion));
    }
    if [required, preferred]
        .into_iter()
        .flatten()
        .any(|value| normalize(value).is_empty())
    {
        return Err(ScoringError::EmptyPreference(criterion));
    }
    Ok(())
}

fn validate_set(p: &SetPreference, criterion: Criterion) -> Result<(), ScoringError> {
    validate_weight(p.weight_bps, criterion)?;
    if p.required.is_empty() && p.preferred.is_empty() {
        return Err(ScoringError::EmptyPreference(criterion));
    }
    for values in [&p.required, &p.preferred] {
        let mut normalized = Vec::with_capacity(values.len());
        for value in values {
            let value = normalize(value);
            if value.is_empty() {
                return Err(ScoringError::EmptyPreference(criterion));
            }
            if normalized.contains(&value) {
                return Err(ScoringError::DuplicatePreference(criterion));
            }
            normalized.push(value);
        }
    }
    Ok(())
}

fn validate_weight(weight: u32, criterion: Criterion) -> Result<(), ScoringError> {
    if weight > u32::from(BASIS_POINTS) {
        return Err(ScoringError::InvalidBasisPoints(criterion));
    }
    Ok(())
}

fn validate_bps(value: u16, criterion: Criterion) -> Result<(), ScoringError> {
    if value > BASIS_POINTS {
        return Err(ScoringError::InvalidBasisPoints(criterion));
    }
    Ok(())
}

fn validate_evidence(evidence: &PairEvidence) -> Result<(), ScoringError> {
    for (input, criterion) in [
        (evidence.natal_synastry, Criterion::NatalSynastry),
        (evidence.bazi, Criterion::BaZi),
    ] {
        if let Some(input) = input {
            validate_bps(input.score_bps, criterion)?;
            validate_bps(input.coverage_bps, criterion)?;
        }
    }
    Ok(())
}

fn score_direction(
    requester: &MatchProfile,
    candidate: &MatchProfile,
    evidence: &PairEvidence,
) -> DirectionalScore {
    let p = &requester.preferences;
    let mut dimensions = Vec::new();

    if let Some(pref) = &p.age {
        let value = candidate.age_years;
        let matched = value.is_some_and(|v| in_range(v, pref.min_years, pref.max_years));
        add_dimension(
            &mut dimensions,
            Criterion::Age,
            pref.weight_bps,
            if matched { BASIS_POINTS } else { 0 },
            if value.is_some() { BASIS_POINTS } else { 0 },
            pref.required.then_some(matched),
        );
    }
    if let Some(pref) = &p.income {
        let value = candidate.monthly_income_thb;
        let matched =
            value.is_some_and(|v| in_range(v, pref.min_monthly_thb, pref.max_monthly_thb));
        add_dimension(
            &mut dimensions,
            Criterion::Income,
            pref.weight_bps,
            if matched { BASIS_POINTS } else { 0 },
            if value.is_some() { BASIS_POINTS } else { 0 },
            pref.required.then_some(matched),
        );
    }
    for (pref, observed, criterion) in [
        (&p.country, candidate.country.as_deref(), Criterion::Country),
        (
            &p.occupation,
            candidate.occupation.as_deref(),
            Criterion::Occupation,
        ),
    ] {
        if let Some(pref) = pref {
            let observed = observed.filter(|value| !normalize(value).is_empty());
            let required_match = pref
                .required
                .as_deref()
                .is_none_or(|required| observed.is_some_and(|value| same_text(value, required)));
            let score = if let Some(preferred) = pref.preferred.as_deref() {
                if observed.is_some_and(|value| same_text(value, preferred)) {
                    BASIS_POINTS
                } else {
                    0
                }
            } else if required_match {
                BASIS_POINTS
            } else {
                0
            };
            add_dimension(
                &mut dimensions,
                criterion,
                pref.weight_bps,
                score,
                if observed.is_some() { BASIS_POINTS } else { 0 },
                pref.required.as_deref().map(|_| required_match),
            );
        }
    }

    if let Some(pref) = &p.university {
        let observed = candidate
            .university
            .as_deref()
            .filter(|v| !normalize(v).is_empty());
        let required_match = pref
            .required
            .as_deref()
            .is_none_or(|required| observed.is_some_and(|v| same_text(v, required)));
        let score = if let Some(preferred) = pref.preferred.as_deref() {
            if observed.is_some_and(|v| same_text(v, preferred)) {
                BASIS_POINTS
            } else {
                0
            }
        } else if required_match {
            BASIS_POINTS
        } else {
            0
        };
        add_dimension(
            &mut dimensions,
            Criterion::University,
            pref.weight_bps,
            score,
            if observed.is_some() { BASIS_POINTS } else { 0 },
            pref.required.as_deref().map(|_| required_match),
        );
    }

    for (pref, candidate_values, criterion) in [
        (
            p.interests.as_ref(),
            candidate.interests.as_deref(),
            Criterion::Interests,
        ),
        (
            p.goals.as_ref(),
            candidate.goals.as_deref(),
            Criterion::Goals,
        ),
        (
            p.explicit_styles.as_ref(),
            candidate.explicit_styles.as_deref(),
            Criterion::ExplicitStyles,
        ),
        (
            p.other.as_ref(),
            candidate.other.as_deref(),
            Criterion::OtherPreferences,
        ),
    ] {
        if let Some(pref) = pref {
            add_set_dimension(&mut dimensions, pref, candidate_values, criterion);
        }
    }

    if let Some(pref) = &p.mbti {
        let visible_type = candidate.consent.mbti.then_some(candidate.mbti).flatten();
        let matched = visible_type.is_some_and(|value| pref.preferred_types.contains(&value));
        add_dimension(
            &mut dimensions,
            Criterion::Mbti,
            pref.weight_bps,
            if matched { BASIS_POINTS } else { 0 },
            if visible_type.is_some() {
                BASIS_POINTS
            } else {
                0
            },
            pref.required.then_some(matched),
        );
    }

    add_chart_dimension(
        &mut dimensions,
        p.natal_synastry.as_ref(),
        evidence.natal_synastry,
        requester.consent.natal_synastry && candidate.consent.natal_synastry,
        Criterion::NatalSynastry,
    );
    add_chart_dimension(
        &mut dimensions,
        p.bazi.as_ref(),
        evidence.bazi,
        requester.consent.bazi && candidate.consent.bazi,
        Criterion::BaZi,
    );

    let hard_failures = dimensions
        .iter()
        .filter(|dimension| dimension.hard_passed == Some(false))
        .map(|dimension| dimension.criterion)
        .collect::<Vec<_>>();
    let (score_bps, coverage_bps) = weighted_totals(&dimensions);
    DirectionalScore {
        eligible: hard_failures.is_empty(),
        score_bps,
        coverage_bps,
        dimensions,
        hard_failures,
    }
}

fn add_set_dimension(
    dimensions: &mut Vec<DimensionScore>,
    preference: &SetPreference,
    candidate_values: Option<&[String]>,
    criterion: Criterion,
) {
    let known_values = candidate_values.map(|values| {
        values
            .iter()
            .map(|value| normalize(value))
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
    });
    let required_match = preference.required.iter().all(|required| {
        known_values
            .as_ref()
            .is_some_and(|values| values.contains(&normalize(required)))
    });
    let score = if preference.preferred.is_empty() {
        if required_match {
            BASIS_POINTS
        } else {
            0
        }
    } else {
        let matched = preference
            .preferred
            .iter()
            .filter(|preferred| {
                known_values
                    .as_ref()
                    .is_some_and(|values| values.contains(&normalize(preferred)))
            })
            .count();
        ratio_bps(matched as u64, preference.preferred.len() as u64)
    };
    add_dimension(
        dimensions,
        criterion,
        preference.weight_bps,
        score,
        if candidate_values.is_some() {
            BASIS_POINTS
        } else {
            0
        },
        (!preference.required.is_empty()).then_some(required_match),
    );
}

fn add_chart_dimension(
    dimensions: &mut Vec<DimensionScore>,
    preference: Option<&ChartPreference>,
    evidence: Option<ChartEvidence>,
    mutual_consent: bool,
    criterion: Criterion,
) {
    let Some(preference) = preference else {
        return;
    };
    let available = mutual_consent
        .then_some(evidence)
        .flatten()
        .filter(|input| input.coverage_bps > 0);
    let hard_passed = preference.hard_min_score_bps.map(|minimum| {
        available.is_some_and(|input| {
            input.score_bps >= minimum && input.coverage_bps >= preference.min_coverage_bps
        })
    });
    add_dimension(
        dimensions,
        criterion,
        preference.weight_bps,
        available.map_or(0, |input| input.score_bps),
        available.map_or(0, |input| input.coverage_bps),
        hard_passed,
    );
}

fn add_dimension(
    dimensions: &mut Vec<DimensionScore>,
    criterion: Criterion,
    weight_bps: u32,
    score_bps: u16,
    coverage_bps: u16,
    hard_passed: Option<bool>,
) {
    dimensions.push(DimensionScore {
        criterion,
        weight_bps,
        score_bps,
        coverage_bps,
        hard_passed,
    });
}

fn weighted_totals(dimensions: &[DimensionScore]) -> (u16, u16) {
    let total_weight = dimensions
        .iter()
        .map(|dimension| u64::from(dimension.weight_bps))
        .sum::<u64>();
    if total_weight == 0 {
        return (0, 0);
    }

    let weighted_score = dimensions
        .iter()
        .map(|dimension| {
            u64::from(dimension.weight_bps)
                * u64::from(dimension.score_bps)
                * u64::from(dimension.coverage_bps)
        })
        .sum::<u64>();
    let weighted_coverage = dimensions
        .iter()
        .map(|dimension| u64::from(dimension.weight_bps) * u64::from(dimension.coverage_bps))
        .sum::<u64>();
    let score = (weighted_score + total_weight * u64::from(BASIS_POINTS) / 2)
        / (total_weight * u64::from(BASIS_POINTS));
    let coverage = (weighted_coverage + total_weight / 2) / total_weight;
    (score as u16, coverage as u16)
}

fn in_range<T: Copy + Ord>(value: T, min: Option<T>, max: Option<T>) -> bool {
    min.is_none_or(|minimum| value >= minimum) && max.is_none_or(|maximum| value <= maximum)
}

fn normalize(value: &str) -> String {
    value.trim().to_lowercase()
}

fn same_text(left: &str, right: &str) -> bool {
    normalize(left) == normalize(right)
}

fn ratio_bps(numerator: u64, denominator: u64) -> u16 {
    if denominator == 0 {
        return 0;
    }
    ((numerator * u64::from(BASIS_POINTS) + denominator / 2) / denominator) as u16
}

fn mean(left: u16, right: u16) -> u16 {
    ((u32::from(left) + u32::from(right) + 1) / 2) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(values: &[&str]) -> Option<Vec<String>> {
        Some(values.iter().map(|value| (*value).to_owned()).collect())
    }

    #[test]
    fn missing_requested_facts_reduce_score_and_coverage() {
        let a = MatchProfile {
            preferences: MatchPreferences {
                interests: Some(SetPreference {
                    preferred: vec!["hiking".into(), "cooking".into()],
                    weight_bps: 5_000,
                    ..Default::default()
                }),
                goals: Some(SetPreference {
                    preferred: vec!["long-term".into()],
                    weight_bps: 5_000,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let b = MatchProfile {
            interests: set(&["hiking"]),
            goals: None,
            ..Default::default()
        };

        let score = score_pair(&a, &b, &PairEvidence::default()).unwrap();
        assert_eq!(score.a_to_b.score_bps, 2_500);
        assert_eq!(score.a_to_b.coverage_bps, 5_000);
        assert_eq!(score.a_to_b.dimensions[0].score_bps, 5_000);
        assert_eq!(score.a_to_b.dimensions[1].coverage_bps, 0);
    }

    #[test]
    fn hard_requirements_reject_missing_data_in_each_direction() {
        let mut a = MatchProfile {
            preferences: MatchPreferences {
                age: Some(AgePreference {
                    min_years: Some(25),
                    max_years: Some(40),
                    required: true,
                    ..Default::default()
                }),
                income: Some(IncomePreference {
                    min_monthly_thb: Some(30_000),
                    required: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let b = MatchProfile::default();
        let result = score_pair(&a, &b, &PairEvidence::default()).unwrap();
        assert!(!result.a_to_b.eligible);
        assert_eq!(
            result.a_to_b.hard_failures,
            [Criterion::Age, Criterion::Income]
        );
        assert!(!result.eligible);
        assert_eq!(result.score_bps, 0);

        a.preferences = MatchPreferences::default();
        let b = MatchProfile {
            preferences: MatchPreferences {
                university: Some(UniversityPreference {
                    required: Some("Example University".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let a_without_university = MatchProfile::default();
        let result = score_pair(&a_without_university, &b, &PairEvidence::default()).unwrap();
        assert!(!result.b_to_a.eligible);
        assert_eq!(result.b_to_a.hard_failures, [Criterion::University]);
    }

    #[test]
    fn country_and_occupation_preferences_are_reciprocal_and_reject_unknown_hard_facts() {
        let requester = MatchProfile {
            country: Some("Thailand".into()),
            occupation: Some("Designer".into()),
            preferences: MatchPreferences {
                country: Some(TextPreference {
                    required: Some("Japan".into()),
                    weight_bps: 10_000,
                    ..Default::default()
                }),
                occupation: Some(TextPreference {
                    required: Some("Architect".into()),
                    weight_bps: 10_000,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let candidate = MatchProfile {
            country: Some("Japan".into()),
            occupation: Some("Architect".into()),
            preferences: MatchPreferences {
                country: Some(TextPreference {
                    required: Some("Thailand".into()),
                    weight_bps: 10_000,
                    ..Default::default()
                }),
                occupation: Some(TextPreference {
                    required: Some("Designer".into()),
                    weight_bps: 10_000,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let reciprocal = score_pair(&requester, &candidate, &PairEvidence::default()).unwrap();
        assert!(reciprocal.eligible);
        for direction in [&reciprocal.a_to_b, &reciprocal.b_to_a] {
            for criterion in [Criterion::Country, Criterion::Occupation] {
                let dimension = direction
                    .dimensions
                    .iter()
                    .find(|dimension| dimension.criterion == criterion)
                    .unwrap();
                assert_eq!(dimension.score_bps, BASIS_POINTS);
                assert_eq!(dimension.coverage_bps, BASIS_POINTS);
                assert_eq!(dimension.hard_passed, Some(true));
            }
        }

        let unknown = MatchProfile::default();
        let rejected = score_pair(&requester, &unknown, &PairEvidence::default()).unwrap();
        assert!(!rejected.eligible);
        assert_eq!(
            rejected.a_to_b.hard_failures,
            [Criterion::Country, Criterion::Occupation]
        );
        assert!(rejected
            .a_to_b
            .dimensions
            .iter()
            .filter(|dimension| {
                matches!(
                    dimension.criterion,
                    Criterion::Country | Criterion::Occupation
                )
            })
            .all(|dimension| dimension.coverage_bps == 0));

        let soft_requester = MatchProfile {
            preferences: MatchPreferences {
                country: Some(TextPreference {
                    preferred: Some("Japan".into()),
                    weight_bps: 4_000,
                    ..Default::default()
                }),
                occupation: Some(TextPreference {
                    preferred: Some("Architect".into()),
                    weight_bps: 6_000,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let soft_candidate = MatchProfile {
            country: Some("Japan".into()),
            occupation: Some("Architect".into()),
            ..Default::default()
        };
        let preferred =
            score_pair(&soft_requester, &soft_candidate, &PairEvidence::default()).unwrap();
        assert!(preferred.eligible);
        assert_eq!(preferred.a_to_b.score_bps, BASIS_POINTS);
        assert_eq!(preferred.a_to_b.coverage_bps, BASIS_POINTS);

        let soft_unknown = score_pair(
            &soft_requester,
            &MatchProfile::default(),
            &PairEvidence::default(),
        )
        .unwrap();
        assert!(soft_unknown.eligible);
        assert_eq!(soft_unknown.a_to_b.score_bps, 0);
        assert_eq!(soft_unknown.a_to_b.coverage_bps, 0);
        assert!(soft_unknown
            .a_to_b
            .dimensions
            .iter()
            .all(|dimension| dimension.hard_passed.is_none()));
    }

    #[test]
    fn mbti_is_exact_preferred_type_only_and_requires_candidate_consent() {
        let requester = MatchProfile {
            preferences: MatchPreferences {
                mbti: Some(MbtiPreference {
                    preferred_types: vec![MbtiType::Intj],
                    weight_bps: 10_000,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let other = MatchProfile {
            mbti: Some(MbtiType::Infj),
            consent: MatchingConsent {
                mbti: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let result = score_pair(&requester, &other, &PairEvidence::default()).unwrap();
        assert_eq!(result.a_to_b.dimensions[0].score_bps, 0);
        assert_eq!(result.a_to_b.dimensions[0].coverage_bps, BASIS_POINTS);

        let without_consent = MatchProfile {
            consent: MatchingConsent::default(),
            ..other.clone()
        };
        let result = score_pair(&requester, &without_consent, &PairEvidence::default()).unwrap();
        assert_eq!(result.a_to_b.dimensions[0].coverage_bps, 0);

        let hard_requester = MatchProfile {
            preferences: MatchPreferences {
                mbti: Some(MbtiPreference {
                    preferred_types: vec![MbtiType::Intj],
                    required: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let result =
            score_pair(&hard_requester, &without_consent, &PairEvidence::default()).unwrap();
        assert_eq!(result.a_to_b.hard_failures, [Criterion::Mbti]);
    }

    #[test]
    fn natal_and_bazi_are_independent_and_hard_chart_requests_need_evidence() {
        let requester = MatchProfile {
            consent: MatchingConsent {
                natal_synastry: true,
                bazi: true,
                ..Default::default()
            },
            preferences: MatchPreferences {
                natal_synastry: Some(ChartPreference {
                    weight_bps: 5_000,
                    ..Default::default()
                }),
                bazi: Some(ChartPreference {
                    weight_bps: 5_000,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let candidate = MatchProfile {
            consent: MatchingConsent {
                natal_synastry: true,
                bazi: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let evidence = PairEvidence {
            natal_synastry: Some(ChartEvidence {
                score_bps: 8_000,
                coverage_bps: 5_000,
            }),
            bazi: Some(ChartEvidence {
                score_bps: 9_000,
                coverage_bps: BASIS_POINTS,
            }),
        };
        let result = score_pair(&requester, &candidate, &evidence).unwrap();
        assert_eq!(
            result.a_to_b.dimensions[0].criterion,
            Criterion::NatalSynastry
        );
        assert_eq!(result.a_to_b.dimensions[0].coverage_bps, 5_000);
        assert_eq!(result.a_to_b.dimensions[1].criterion, Criterion::BaZi);
        assert_eq!(result.a_to_b.dimensions[1].coverage_bps, 0);

        let hard_requester = MatchProfile {
            preferences: MatchPreferences {
                bazi: Some(ChartPreference {
                    hard_min_score_bps: Some(7_000),
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let no_mutual_bazi_consent = MatchProfile::default();
        let result = score_pair(&hard_requester, &no_mutual_bazi_consent, &evidence).unwrap();
        assert_eq!(result.a_to_b.hard_failures, [Criterion::BaZi]);
    }

    #[test]
    fn output_is_symmetric_and_contains_no_raw_income_or_birth_date() {
        let a = MatchProfile {
            monthly_income_thb: Some(987_654),
            preferences: MatchPreferences {
                income: Some(IncomePreference {
                    min_monthly_thb: Some(900_000),
                    max_monthly_thb: Some(1_000_000),
                    weight_bps: 10_000,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let b = MatchProfile {
            monthly_income_thb: Some(950_000),
            ..Default::default()
        };
        let ab = score_pair(&a, &b, &PairEvidence::default()).unwrap();
        let ba = score_pair(&b, &a, &PairEvidence::default()).unwrap();
        assert_eq!(ab.score_bps, ba.score_bps);
        assert_eq!(ab.coverage_bps, ba.coverage_bps);
        assert!(!format!("{ab:?}").contains("987654"));
        assert!(!format!("{ab:?}").contains("950000"));
        assert!(!format!("{ab:?}").contains("birth_date"));
    }

    #[test]
    fn invalid_ranges_and_empty_preferences_are_rejected() {
        let invalid = MatchProfile {
            preferences: MatchPreferences {
                age: Some(AgePreference {
                    min_years: Some(40),
                    max_years: Some(20),
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            score_pair(&invalid, &MatchProfile::default(), &PairEvidence::default()),
            Err(ScoringError::InvalidRange(Criterion::Age))
        );

        let empty = MatchProfile {
            preferences: MatchPreferences {
                interests: Some(SetPreference::default()),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            score_pair(&empty, &MatchProfile::default(), &PairEvidence::default()),
            Err(ScoringError::EmptyPreference(Criterion::Interests))
        );
    }
}
