//! A conservative, source-labelled adapter for the documented Drik Panchang
//! Ashtakuta rules. Unverified scoring tables remain explicit abstentions.
use serde::{Deserialize, Serialize};

pub const RULE_VERSION: &str = "jyotisha.ashtakuta.drik.v1";
pub const MAXIMUM_POINTS: u8 = 36;
const NAKSHATRA_COUNT: f64 = 27.0;
const NAKSHATRA_DEGREES: f64 = 360.0 / NAKSHATRA_COUNT;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rashi {
    Aries,
    Taurus,
    Gemini,
    Cancer,
    Leo,
    Virgo,
    Libra,
    Scorpio,
    Sagittarius,
    Capricorn,
    Aquarius,
    Pisces,
}

impl Rashi {
    fn from_longitude(longitude: f64) -> Self {
        match (longitude / 30.0).floor() as u8 {
            0 => Self::Aries,
            1 => Self::Taurus,
            2 => Self::Gemini,
            3 => Self::Cancer,
            4 => Self::Leo,
            5 => Self::Virgo,
            6 => Self::Libra,
            7 => Self::Scorpio,
            8 => Self::Sagittarius,
            9 => Self::Capricorn,
            10 => Self::Aquarius,
            _ => Self::Pisces,
        }
    }

    fn varna(self) -> AstrologicalVarna {
        match self {
            Self::Cancer | Self::Scorpio | Self::Pisces => AstrologicalVarna::Brahmin,
            Self::Aries | Self::Leo | Self::Sagittarius => AstrologicalVarna::Kshatriya,
            Self::Taurus | Self::Virgo | Self::Capricorn => AstrologicalVarna::Vaishya,
            Self::Gemini | Self::Libra | Self::Aquarius => AstrologicalVarna::Shudra,
        }
    }
}

/// Horoscope-only Varna label; it does not describe a person's social caste.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AstrologicalVarna {
    Shudra,
    Vaishya,
    Kshatriya,
    Brahmin,
}

impl AstrologicalVarna {
    fn rank(self) -> u8 {
        match self {
            Self::Shudra => 1,
            Self::Vaishya => 2,
            Self::Kshatriya => 3,
            Self::Brahmin => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BirthTimePrecision {
    Unknown,
    Date,
    Hour,
    Minute,
    Exact,
}

impl BirthTimePrecision {
    fn supports_time_sensitive_facts(self) -> bool {
        matches!(self, Self::Minute | Self::Exact)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JyotishaChartInput {
    pub chart_id: String,
    pub revision: u32,
    pub sidereal_reference: Option<String>,
    pub ayanamsha: Option<String>,
    pub birth_time_precision: BirthTimePrecision,
    pub timezone: Option<String>,
    pub location_confirmed: bool,
    pub moon_sidereal_longitude_degrees: Option<f64>,
    pub moon_longitude_uncertainty_degrees: Option<f64>,
    pub lagna: Option<Rashi>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JyotishaScoringContext {
    pub sidereal_reference: Option<String>,
    pub ayanamsha: Option<String>,
    pub birth_time_precision: BirthTimePrecision,
    pub timezone: Option<String>,
    pub location_confirmed: bool,
    pub moon_longitude_uncertainty_degrees: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoonPosition {
    pub sidereal_longitude_degrees: f64,
    pub longitude_uncertainty_degrees: f64,
    pub rashi: Rashi,
    /// One-based position in the 27-nakshatra sequence.
    pub nakshatra: u8,
    /// One-based quarter within the nakshatra.
    pub pada: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DerivedJyotishaChart {
    pub chart_id: String,
    pub revision: u32,
    pub context: JyotishaScoringContext,
    pub moon: Option<MoonPosition>,
    pub lagna: Option<Rashi>,
    pub missing_prerequisites: Vec<String>,
}

impl JyotishaChartInput {
    /// Derive lunar labels only from a supplied sidereal longitude with a
    /// declared reference, ayanamsha, timezone, and minute-or-better birth time.
    pub fn derive(&self) -> Result<DerivedJyotishaChart, String> {
        if self.chart_id.trim().is_empty() || self.revision == 0 {
            return Err("Jyotisha chart id and positive revision are required".into());
        }

        let mut missing = Vec::new();
        if !has_text(&self.sidereal_reference) {
            missing.push("sidereal reference".into());
        }
        if !has_text(&self.ayanamsha) {
            missing.push("ayanamsha".into());
        }
        if !has_text(&self.timezone) {
            missing.push("timezone".into());
        }
        if !self.birth_time_precision.supports_time_sensitive_facts() {
            missing.push("birth time precise to at least one minute".into());
        }

        let longitude_uncertainty = match self.moon_longitude_uncertainty_degrees {
            Some(uncertainty) if !uncertainty.is_finite() || uncertainty < 0.0 => {
                return Err("Moon longitude uncertainty must be finite and non-negative".into());
            }
            Some(uncertainty) => Some(uncertainty),
            None => {
                missing.push("Moon longitude uncertainty bound".into());
                None
            }
        };

        let moon = match (self.moon_sidereal_longitude_degrees, longitude_uncertainty) {
            (Some(longitude), _)
                if !longitude.is_finite() || !(0.0..360.0).contains(&longitude) =>
            {
                return Err("Sidereal Moon longitude must be finite and in [0, 360)".into());
            }
            (Some(_), _) if !missing.is_empty() => None,
            (Some(longitude), Some(uncertainty))
                if uncertainty_crosses_pada_boundary(longitude, uncertainty) =>
            {
                missing.push(
                    "Moon longitude uncertainty must not cross a rashi, nakshatra, or pada boundary"
                        .into(),
                );
                None
            }
            (Some(longitude), Some(uncertainty)) => {
                Some(derive_moon_position(longitude, uncertainty))
            }
            (Some(_), None) => None,
            (None, _) => {
                missing.push("sidereal Moon longitude".into());
                None
            }
        };

        let lagna_prerequisites_known = has_text(&self.sidereal_reference)
            && has_text(&self.ayanamsha)
            && has_text(&self.timezone)
            && self.birth_time_precision.supports_time_sensitive_facts()
            && self.location_confirmed;
        if self.lagna.is_some() && !lagna_prerequisites_known {
            missing.push("confirmed location and minute-or-better birth time for lagna".into());
        }

        Ok(DerivedJyotishaChart {
            chart_id: self.chart_id.clone(),
            revision: self.revision,
            context: JyotishaScoringContext {
                sidereal_reference: self.sidereal_reference.clone(),
                ayanamsha: self.ayanamsha.clone(),
                birth_time_precision: self.birth_time_precision,
                timezone: self.timezone.clone(),
                location_confirmed: self.location_confirmed,
                moon_longitude_uncertainty_degrees: self.moon_longitude_uncertainty_degrees,
            },
            moon,
            lagna: self.lagna.filter(|_| lagna_prerequisites_known),
            missing_prerequisites: missing,
        })
    }
}

fn has_text(value: &Option<String>) -> bool {
    value.as_ref().is_some_and(|text| !text.trim().is_empty())
}

fn derive_moon_position(longitude: f64, uncertainty: f64) -> MoonPosition {
    let nakshatra_index = (longitude / NAKSHATRA_DEGREES).floor() as u8;
    let within_nakshatra = longitude - f64::from(nakshatra_index) * NAKSHATRA_DEGREES;
    let pada = (within_nakshatra / (NAKSHATRA_DEGREES / 4.0)).floor() as u8 + 1;
    MoonPosition {
        sidereal_longitude_degrees: longitude,
        longitude_uncertainty_degrees: uncertainty,
        rashi: Rashi::from_longitude(longitude),
        nakshatra: nakshatra_index + 1,
        pada: pada.min(4),
    }
}

fn uncertainty_crosses_pada_boundary(longitude: f64, uncertainty: f64) -> bool {
    let position_in_pada = (longitude / (NAKSHATRA_DEGREES / 4.0)).fract();
    let distance_to_boundary =
        position_in_pada.min(1.0 - position_in_pada) * (NAKSHATRA_DEGREES / 4.0);
    distance_to_boundary <= uncertainty
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kuta {
    Varna,
    Vashya,
    Tara,
    Yoni,
    GrahaMaitri,
    Gana,
    Bhakuta,
    Nadi,
}

impl Kuta {
    pub const ALL: [Self; 8] = [
        Self::Varna,
        Self::Vashya,
        Self::Tara,
        Self::Yoni,
        Self::GrahaMaitri,
        Self::Gana,
        Self::Bhakuta,
        Self::Nadi,
    ];

    pub const fn maximum(self) -> u8 {
        match self {
            Self::Varna => 1,
            Self::Vashya => 2,
            Self::Tara => 3,
            Self::Yoni => 4,
            Self::GrahaMaitri => 5,
            Self::Gana => 6,
            Self::Bhakuta => 7,
            Self::Nadi => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraditionalRole {
    Groom,
    Bride,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KutaScoreStatus {
    Calculated,
    Abstained,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KutaScore {
    pub kuta: Kuta,
    pub points: Option<u8>,
    pub maximum: u8,
    pub status: KutaScoreStatus,
    pub rule_id: String,
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoshaStatus {
    Present,
    Absent,
    Unknown,
}

/// Dosha evidence is kept separate from the eight Ashtakuta point buckets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoshaFinding {
    pub kind: String,
    pub status: DoshaStatus,
    pub evidence_fact_ids: Vec<String>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleException {
    /// `None` means the exception applies to the pair-level evaluation context.
    pub kuta: Option<Kuta>,
    pub rule_id: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AshtakutaReport {
    pub schema_version: String,
    pub rule_version: String,
    pub chart_a_id: String,
    pub chart_a_revision: u32,
    pub chart_b_id: String,
    pub chart_b_revision: u32,
    pub chart_a_context: JyotishaScoringContext,
    pub chart_b_context: JyotishaScoringContext,
    pub components: Vec<KutaScore>,
    pub total_points: Option<u8>,
    pub maximum_points: u8,
    pub dosha_status: DoshaStatus,
    pub dosha_findings: Vec<DoshaFinding>,
    pub exceptions: Vec<RuleException>,
}

impl AshtakutaReport {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version.trim().is_empty()
            || self.rule_version.trim().is_empty()
            || self.chart_a_id.trim().is_empty()
            || self.chart_b_id.trim().is_empty()
            || self.chart_a_revision == 0
            || self.chart_b_revision == 0
        {
            return Err(
                "Ashtakuta report is missing required identity or positive revision metadata"
                    .into(),
            );
        }
        if self.maximum_points != MAXIMUM_POINTS || self.components.len() != Kuta::ALL.len() {
            return Err(
                "Ashtakuta report must contain all eight components with a 36-point maximum".into(),
            );
        }
        for (component, expected_kuta) in self.components.iter().zip(Kuta::ALL) {
            if component.kuta != expected_kuta
                || component.maximum != expected_kuta.maximum()
                || component
                    .points
                    .is_some_and(|points| points > component.maximum)
            {
                return Err(format!("Invalid Ashtakuta component: {:?}", component.kuta));
            }
            match (component.status, component.points) {
                (KutaScoreStatus::Calculated, Some(_)) | (KutaScoreStatus::Abstained, None) => {}
                _ => {
                    return Err(format!(
                        "Inconsistent score status for {:?}",
                        component.kuta
                    ))
                }
            }
        }
        let compatible_context = has_text(&self.chart_a_context.sidereal_reference)
            && has_text(&self.chart_a_context.ayanamsha)
            && self.chart_a_context.sidereal_reference == self.chart_b_context.sidereal_reference
            && self.chart_a_context.ayanamsha == self.chart_b_context.ayanamsha;
        if !compatible_context
            && self.components[..2]
                .iter()
                .any(|component| component.status == KutaScoreStatus::Calculated)
        {
            return Err(
                "Calculated Ashtakuta scores require a shared sidereal reference and ayanamsha"
                    .into(),
            );
        }
        if self.exceptions.iter().any(|exception| {
            exception.rule_id.trim().is_empty() || exception.reason.trim().is_empty()
        }) {
            return Err("Ashtakuta rule exceptions need an id and explanation".into());
        }
        let expected_total = self
            .components
            .iter()
            .map(|component| component.points)
            .try_fold(0_u8, |total, points| Some(total + points?));
        if self.total_points != expected_total {
            return Err(
                "Ashtakuta total must be present only when every component is scored".into(),
            );
        }
        Ok(())
    }
}

/// Calculate only the rules whose selected source spells out an unambiguous
/// result. Unsupported tables stay abstentions rather than receiving defaults.
pub fn evaluate(
    chart_a: &DerivedJyotishaChart,
    role_a: Option<TraditionalRole>,
    chart_b: &DerivedJyotishaChart,
    role_b: Option<TraditionalRole>,
) -> AshtakutaReport {
    let mut components = Vec::with_capacity(Kuta::ALL.len());
    let same_sidereal_method = same_sidereal_method(chart_a, chart_b);
    let varna_exception_pending =
        varna_lord_exception_pending(chart_a, role_a, chart_b, role_b, same_sidereal_method);
    components.push(score_varna(
        chart_a,
        role_a,
        chart_b,
        role_b,
        same_sidereal_method,
    ));
    components.push(score_vashya(chart_a, chart_b, same_sidereal_method));
    for kuta in [
        Kuta::Tara,
        Kuta::Yoni,
        Kuta::GrahaMaitri,
        Kuta::Gana,
        Kuta::Bhakuta,
        Kuta::Nadi,
    ] {
        components.push(abstained(
            kuta,
            format!(
                "The selected source set does not provide a complete, verified scoring table for {}.",
                kuta_name(kuta)
            ),
            format!("{}.table.unverified.v1", kuta_name(kuta)),
        ));
    }

    let total_points = components
        .iter()
        .map(|component| component.points)
        .try_fold(0_u8, |total, points| Some(total + points?));
    let mut exceptions = Vec::new();
    if !same_sidereal_method {
        exceptions.push(RuleException {
            kuta: None,
            rule_id: "jyotisha.ashtakuta.sidereal_context.mismatch.v1".into(),
            reason: "Both charts must use the same declared sidereal reference and ayanamsha; affected scores abstain.".into(),
        });
    }
    if varna_exception_pending {
        exceptions.push(RuleException {
            kuta: Some(Kuta::Varna),
            rule_id: "jyotisha.ashtakuta.varna.lord_override.unresolved.v1".into(),
            reason: "The sign-rashi rule points to a lower groom rank; the cited planetary-lord last-resort exception is not implemented.".into(),
        });
    }
    AshtakutaReport {
        schema_version: "1.0".into(),
        rule_version: RULE_VERSION.into(),
        chart_a_id: chart_a.chart_id.clone(),
        chart_a_revision: chart_a.revision,
        chart_b_id: chart_b.chart_id.clone(),
        chart_b_revision: chart_b.revision,
        chart_a_context: chart_a.context.clone(),
        chart_b_context: chart_b.context.clone(),
        components,
        total_points,
        maximum_points: MAXIMUM_POINTS,
        dosha_status: DoshaStatus::Unknown,
        dosha_findings: Vec::new(),
        exceptions,
    }
}

fn same_sidereal_method(chart_a: &DerivedJyotishaChart, chart_b: &DerivedJyotishaChart) -> bool {
    has_text(&chart_a.context.sidereal_reference)
        && has_text(&chart_a.context.ayanamsha)
        && chart_a.context.sidereal_reference == chart_b.context.sidereal_reference
        && chart_a.context.ayanamsha == chart_b.context.ayanamsha
}

fn varna_lord_exception_pending(
    chart_a: &DerivedJyotishaChart,
    role_a: Option<TraditionalRole>,
    chart_b: &DerivedJyotishaChart,
    role_b: Option<TraditionalRole>,
    same_sidereal_method: bool,
) -> bool {
    if !same_sidereal_method {
        return false;
    }
    let (Some(position_a), Some(position_b), Some(role_a), Some(role_b)) =
        (&chart_a.moon, &chart_b.moon, role_a, role_b)
    else {
        return false;
    };
    if role_a == role_b {
        return false;
    }
    let (groom, bride) = if role_a == TraditionalRole::Groom {
        (position_a.rashi.varna(), position_b.rashi.varna())
    } else {
        (position_b.rashi.varna(), position_a.rashi.varna())
    };
    groom.rank() < bride.rank()
}

fn score_varna(
    chart_a: &DerivedJyotishaChart,
    role_a: Option<TraditionalRole>,
    chart_b: &DerivedJyotishaChart,
    role_b: Option<TraditionalRole>,
    same_sidereal_method: bool,
) -> KutaScore {
    if !same_sidereal_method {
        return abstained(
            Kuta::Varna,
            "Both charts must use the same declared sidereal reference and ayanamsha.",
            "jyotisha.ashtakuta.varna.sign_rank.v1".into(),
        );
    }
    let (Some(position_a), Some(position_b)) = (&chart_a.moon, &chart_b.moon) else {
        return abstained(
            Kuta::Varna,
            "Both charts need a source-qualified Moon rashi.",
            "jyotisha.ashtakuta.varna.sign_rank.v1".into(),
        );
    };
    let (Some(role_a), Some(role_b)) = (role_a, role_b) else {
        return abstained(
            Kuta::Varna,
            "The cited traditional Varna rule requires an explicitly supplied groom/bride orientation; roles are never inferred.",
            "jyotisha.ashtakuta.varna.sign_rank.v1".into(),
        );
    };
    if role_a == role_b {
        return abstained(
            Kuta::Varna,
            "The cited traditional Varna rule does not define this same-role pairing.",
            "jyotisha.ashtakuta.varna.sign_rank.v1".into(),
        );
    }

    let (groom, bride) = if role_a == TraditionalRole::Groom {
        (position_a.rashi.varna(), position_b.rashi.varna())
    } else {
        (position_b.rashi.varna(), position_a.rashi.varna())
    };
    if groom.rank() < bride.rank() {
        return abstained(
            Kuta::Varna,
            "The primary sign-rank rule would give zero, but the source mentions a planetary-lord override; that exception is not implemented, so this case abstains.",
            "jyotisha.ashtakuta.varna.sign_rank.v1".into(),
        );
    }
    calculated(Kuta::Varna, 1, "jyotisha.ashtakuta.varna.sign_rank.v1")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VashyaGroup {
    Biped,
    Quadruped,
    Jalchar,
    Vanchar,
    Keet,
}

fn score_vashya(
    chart_a: &DerivedJyotishaChart,
    chart_b: &DerivedJyotishaChart,
    same_sidereal_method: bool,
) -> KutaScore {
    if !same_sidereal_method {
        return abstained(
            Kuta::Vashya,
            "Both charts must use the same declared sidereal reference and ayanamsha.",
            "jyotisha.ashtakuta.vashya.same_group.v1".into(),
        );
    }
    let (Some(position_a), Some(position_b)) = (&chart_a.moon, &chart_b.moon) else {
        return abstained(
            Kuta::Vashya,
            "Both charts need a source-qualified Moon rashi and degree.",
            "jyotisha.ashtakuta.vashya.same_group.v1".into(),
        );
    };
    let (Some(group_a), Some(group_b)) = (vashya_group(position_a), vashya_group(position_b))
    else {
        return abstained(
            Kuta::Vashya,
            "The source omits a complete allocation or scoring rule for this sign segment/pair.",
            "jyotisha.ashtakuta.vashya.same_group.v1".into(),
        );
    };
    if group_a == group_b {
        return calculated(Kuta::Vashya, 2, "jyotisha.ashtakuta.vashya.same_group.v1");
    }
    abstained(
        Kuta::Vashya,
        "The source states that same-group pairs receive two points but does not publish a complete, unambiguous allocation table for other pairs.",
        "jyotisha.ashtakuta.vashya.same_group.v1".into(),
    )
}

fn vashya_group(position: &MoonPosition) -> Option<VashyaGroup> {
    let sign_index = (position.sidereal_longitude_degrees / 30.0).floor();
    let degrees_in_sign = position.sidereal_longitude_degrees - sign_index * 30.0;
    match position.rashi {
        Rashi::Gemini | Rashi::Virgo | Rashi::Libra => Some(VashyaGroup::Biped),
        Rashi::Sagittarius
            if (degrees_in_sign - 15.0).abs() <= position.longitude_uncertainty_degrees =>
        {
            None
        }
        Rashi::Sagittarius if degrees_in_sign < 15.0 => Some(VashyaGroup::Biped),
        Rashi::Sagittarius => Some(VashyaGroup::Quadruped),
        Rashi::Aquarius if degrees_in_sign + position.longitude_uncertainty_degrees < 15.0 => {
            Some(VashyaGroup::Biped)
        }
        Rashi::Aries | Rashi::Taurus => Some(VashyaGroup::Quadruped),
        Rashi::Capricorn
            if (degrees_in_sign - 15.0).abs() <= position.longitude_uncertainty_degrees =>
        {
            None
        }
        Rashi::Capricorn if degrees_in_sign < 15.0 => Some(VashyaGroup::Quadruped),
        Rashi::Capricorn => Some(VashyaGroup::Jalchar),
        Rashi::Cancer | Rashi::Pisces => Some(VashyaGroup::Jalchar),
        Rashi::Leo => Some(VashyaGroup::Vanchar),
        Rashi::Scorpio => Some(VashyaGroup::Keet),
        Rashi::Aquarius => None,
    }
}

fn calculated(kuta: Kuta, points: u8, rule_id: &str) -> KutaScore {
    KutaScore {
        kuta,
        points: Some(points),
        maximum: kuta.maximum(),
        status: KutaScoreStatus::Calculated,
        rule_id: rule_id.into(),
        reason: None,
    }
}

fn abstained(kuta: Kuta, reason: impl Into<String>, rule_id: String) -> KutaScore {
    KutaScore {
        kuta,
        points: None,
        maximum: kuta.maximum(),
        status: KutaScoreStatus::Abstained,
        rule_id,
        reason: Some(reason.into()),
    }
}

fn kuta_name(kuta: Kuta) -> &'static str {
    match kuta {
        Kuta::Varna => "varna",
        Kuta::Vashya => "vashya",
        Kuta::Tara => "tara",
        Kuta::Yoni => "yoni",
        Kuta::GrahaMaitri => "graha_maitri",
        Kuta::Gana => "gana",
        Kuta::Bhakuta => "bhakuta",
        Kuta::Nadi => "nadi",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn chart(chart_id: &str, moon_longitude: f64, lagna: Option<Rashi>) -> JyotishaChartInput {
        JyotishaChartInput {
            chart_id: chart_id.into(),
            revision: 1,
            sidereal_reference: Some("sidereal".into()),
            ayanamsha: Some("Lahiri".into()),
            birth_time_precision: BirthTimePrecision::Minute,
            timezone: Some("Asia/Kolkata".into()),
            location_confirmed: true,
            moon_sidereal_longitude_degrees: Some(moon_longitude),
            moon_longitude_uncertainty_degrees: Some(0.0),
            lagna,
        }
    }

    #[test]
    fn derives_rashi_nakshatra_and_pada_only_with_declared_prerequisites() {
        let mut input = chart("a", 10.1, Some(Rashi::Leo));
        input.revision = 4;
        let derived = input.derive().unwrap();
        let moon = derived.moon.unwrap();
        assert_eq!(derived.revision, 4);
        assert_eq!(moon.rashi, Rashi::Aries);
        assert_eq!(moon.nakshatra, 1);
        assert_eq!(moon.pada, 4);
        assert_eq!(derived.lagna, Some(Rashi::Leo));

        let mut incomplete = chart("b", 10.1, Some(Rashi::Leo));
        incomplete.birth_time_precision = BirthTimePrecision::Hour;
        incomplete.timezone = None;
        incomplete.location_confirmed = false;
        let derived = incomplete.derive().unwrap();
        assert!(derived.moon.is_none());
        assert!(derived.lagna.is_none());
        assert_eq!(derived.missing_prerequisites.len(), 3);
    }

    #[test]
    fn requires_positive_chart_revisions_and_carries_them_into_pair_reports() {
        let mut input_a = chart("chart-a", 10.1, None);
        input_a.revision = 7;
        let mut input_b = chart("chart-b", 20.1, None);
        input_b.revision = 3;
        let mut input_a: JyotishaChartInput =
            serde_json::from_value(serde_json::to_value(input_a).unwrap()).unwrap();
        let input_b: JyotishaChartInput =
            serde_json::from_value(serde_json::to_value(input_b).unwrap()).unwrap();
        let chart_a = input_a.derive().unwrap();
        let chart_b = input_b.derive().unwrap();
        let chart_a: DerivedJyotishaChart =
            serde_json::from_value(serde_json::to_value(chart_a).unwrap()).unwrap();
        let chart_b: DerivedJyotishaChart =
            serde_json::from_value(serde_json::to_value(chart_b).unwrap()).unwrap();
        let report = evaluate(&chart_a, None, &chart_b, None);

        assert_eq!(report.chart_a_revision, 7);
        assert_eq!(report.chart_b_revision, 3);
        report.validate().unwrap();
        let report: AshtakutaReport =
            serde_json::from_value(serde_json::to_value(report).unwrap()).unwrap();
        assert_eq!(report.chart_a_revision, 7);
        assert_eq!(report.chart_b_revision, 3);
        report.validate().unwrap();

        input_a.revision = 0;
        assert!(input_a.derive().is_err());
        let mut invalid_report = report;
        invalid_report.chart_b_revision = 0;
        assert!(invalid_report.validate().is_err());
    }

    #[test]
    fn rejects_invalid_longitude_instead_of_normalizing_it() {
        assert!(chart("a", 360.0, None).derive().is_err());
        assert!(chart("a", f64::NAN, None).derive().is_err());
    }

    #[test]
    fn abstains_when_longitude_uncertainty_crosses_a_classification_boundary() {
        let mut input = chart("near-boundary", 13.33, None);
        input.moon_longitude_uncertainty_degrees = Some(0.01);
        let derived = input.derive().unwrap();
        assert!(derived.moon.is_none());
        assert!(derived
            .missing_prerequisites
            .iter()
            .any(|reason| reason.contains("boundary")));
    }

    #[test]
    fn scores_only_documented_varna_and_same_vashya_cases() {
        let mut input_b = chart("chart-b", 20.1, None);
        input_b.revision = 2;
        let chart_b = input_b.derive().unwrap();
        let mut input_a = chart("chart-a", 10.1, None);
        input_a.revision = 5;
        let chart_a = input_a.derive().unwrap();
        let report = evaluate(
            &chart_a,
            Some(TraditionalRole::Groom),
            &chart_b,
            Some(TraditionalRole::Bride),
        );
        report.validate().unwrap();
        assert_eq!(report.chart_a_revision, 5);
        assert_eq!(report.chart_b_revision, 2);
        assert_eq!(report.components[0].points, Some(1));
        assert_eq!(report.components[1].points, Some(2));
        assert!(report.components[2..]
            .iter()
            .all(|component| component.points.is_none()));
        assert_eq!(report.total_points, None);
        assert_eq!(report.dosha_status, DoshaStatus::Unknown);
        assert!(report.dosha_findings.is_empty());
        assert!(!serde_json::to_string(&report)
            .unwrap()
            .contains("probability"));

        let fixture: AshtakutaReport = serde_json::from_str(include_str!(
            "../../fixtures/chart-platform/jyotisha_ashtakuta_pair.json"
        ))
        .unwrap();
        assert_eq!(
            serde_json::to_value(report).unwrap(),
            serde_json::to_value(fixture).unwrap()
        );
    }

    #[test]
    fn mismatched_ayanamsha_is_recorded_and_prevents_scoring() {
        let chart_a = chart("chart-a", 10.1, None).derive().unwrap();
        let mut input_b = chart("chart-b", 20.1, None);
        input_b.ayanamsha = Some("Raman".into());
        let chart_b = input_b.derive().unwrap();

        let report = evaluate(
            &chart_a,
            Some(TraditionalRole::Groom),
            &chart_b,
            Some(TraditionalRole::Bride),
        );
        assert_eq!(report.chart_a_context.ayanamsha.as_deref(), Some("Lahiri"));
        assert_eq!(report.chart_b_context.ayanamsha.as_deref(), Some("Raman"));
        assert_eq!(report.components[0].points, None);
        assert_eq!(report.components[1].points, None);
        assert_eq!(report.exceptions.len(), 1);
        report.validate().unwrap();
    }

    #[test]
    fn varna_abstains_when_roles_or_source_exception_are_unresolved() {
        let groom_chart = chart("groom", 10.1, None).derive().unwrap();
        let bride_chart = chart("bride", 100.1, None).derive().unwrap();
        let no_roles = evaluate(&groom_chart, None, &bride_chart, None);
        assert_eq!(no_roles.components[0].status, KutaScoreStatus::Abstained);

        let possible_lord_exception = evaluate(
            &groom_chart,
            Some(TraditionalRole::Groom),
            &bride_chart,
            Some(TraditionalRole::Bride),
        );
        assert_eq!(possible_lord_exception.components[0].points, None);
        assert!(possible_lord_exception
            .exceptions
            .iter()
            .any(|exception| exception.kuta == Some(Kuta::Varna)));
    }

    #[test]
    fn vashya_midpoint_and_undocumented_segments_abstain() {
        let midpoint = chart("a", 255.0, None).derive().unwrap();
        let ordinary = chart("b", 20.1, None).derive().unwrap();
        let midpoint_result = evaluate(&midpoint, None, &ordinary, None);
        assert_eq!(midpoint_result.components[1].points, None);

        let aquarius_unlisted_half = chart("c", 315.5, None).derive().unwrap();
        let aquarius_result = evaluate(&aquarius_unlisted_half, None, &ordinary, None);
        assert_eq!(aquarius_result.components[1].points, None);

        let mut near_midpoint = chart("near-midpoint", 254.99, None);
        near_midpoint.moon_longitude_uncertainty_degrees = Some(0.02);
        let near_midpoint = near_midpoint.derive().unwrap();
        let uncertain_result = evaluate(&near_midpoint, None, &ordinary, None);
        assert_eq!(uncertain_result.components[1].points, None);
    }

    #[test]
    fn report_validation_requires_each_separate_kuta_and_respects_maxima() {
        let chart_a = chart("chart-a", 10.1, None).derive().unwrap();
        let chart_b = chart("chart-b", 20.1, None).derive().unwrap();
        let mut report = evaluate(&chart_a, None, &chart_b, None);
        report.components[1].maximum = 3;
        assert!(report.validate().is_err());

        let mut incompatible = evaluate(
            &chart_a,
            Some(TraditionalRole::Groom),
            &chart_b,
            Some(TraditionalRole::Bride),
        );
        incompatible.chart_b_context.ayanamsha = Some("Raman".into());
        assert!(incompatible.validate().is_err());
    }

    #[test]
    fn serialized_report_matches_fixture_without_collapsing_components() {
        let fixture: AshtakutaReport = serde_json::from_str(include_str!(
            "../../fixtures/chart-platform/jyotisha_ashtakuta_pair.json"
        ))
        .unwrap();
        fixture.validate().unwrap();
        let json = serde_json::to_value(fixture).unwrap();
        assert_eq!(json["components"].as_array().unwrap().len(), 8);
        assert_eq!(json["maximum_points"], Value::from(36));
        assert!(json["total_points"].is_null());
        assert_eq!(json["dosha_status"], "unknown");
        assert!(json.get("dosha_findings").is_some());
    }
}
