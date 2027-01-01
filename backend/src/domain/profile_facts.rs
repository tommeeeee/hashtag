use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const MAX_TEXT_LEN: usize = 200;
const MAX_ALIASES: usize = 20;
const MAX_TAGS: usize = 30;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProfileFactKey {
    Institution,
    Course,
    EducationStatus,
    Occupation,
    Income,
    City,
    DistanceKm,
    RelationshipIntent,
    MarriageIntent,
    ChildrenIntent,
    RelocationIntent,
    Values,
    Finance,
    Lifestyle,
    Dealbreaker,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", tag = "type", content = "value")]
pub enum ProfileFactValue {
    Institution {
        canonical_name: String,
        aliases: Vec<String>,
    },
    Course {
        name: String,
        aliases: Vec<String>,
    },
    EducationStatus(EducationStatus),
    Occupation {
        title: String,
        field: Option<String>,
    },
    Income(IncomeBand),
    City {
        name: String,
        country_code: String,
    },
    DistanceKm(u16),
    RelationshipIntent(RelationshipIntent),
    MarriageIntent(MarriageIntent),
    ChildrenIntent(ChildrenIntent),
    RelocationIntent(RelocationIntent),
    Values(Vec<String>),
    Finance(Vec<FinancialStyle>),
    Lifestyle(Vec<String>),
    Dealbreaker(Vec<String>),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EducationStatus {
    InProgress,
    Completed,
    Withdrawn,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RelationshipIntent {
    Dating,
    LongTerm,
    Marriage,
    Friendship,
    Unsure,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MarriageIntent {
    Wants,
    DoesNotWant,
    Unsure,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChildrenIntent {
    Wants,
    DoesNotWant,
    HasChildren,
    Unsure,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RelocationIntent {
    WillRelocate,
    OpenToRelocate,
    WillNotRelocate,
    Unsure,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FinancialStyle {
    BudgetConscious,
    Saver,
    Spender,
    SharedFinances,
    SeparateFinances,
    EqualSplit,
    ProportionalSplit,
    ProviderDynamic,
    FinancialTransparency,
    InvestsRegularly,
    DebtAware,
    Unsure,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct IncomeBand {
    pub bracket: IncomeBracket,
    pub currency: CurrencyCode,
    pub period: PayPeriod,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct CurrencyCode(String);

impl CurrencyCode {
    pub fn parse(value: impl Into<String>) -> Result<Self, String> {
        let value = value.into();
        if !Self::is_valid(&value) {
            return Err("Currency must be a three-letter uppercase code".into());
        }
        Ok(Self(value))
    }

    fn is_valid(value: &str) -> bool {
        value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_uppercase())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PayPeriod {
    Monthly,
    Annual,
    Hourly,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum IncomeBracket {
    Under30k,
    From30kTo50k,
    From50kTo80k,
    From80kTo120k,
    From120kTo200k,
    Over200k,
}

impl IncomeBracket {
    pub fn in_range(self, minimum: Self, maximum: Self) -> bool {
        minimum <= self && self <= maximum
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FactVisibility {
    #[default]
    Private,
    Matches,
    Public,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactAudience {
    Owner,
    Match,
    Public,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct FactConsent {
    #[serde(default)]
    pub use_for_matching: bool,
    #[serde(default)]
    pub disclose_value: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    SelfDeclared,
    EvidenceReviewed,
    Verified,
    Expired,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FactEvidence {
    pub reference: String,
    pub kind: String,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub verified_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfileFact {
    pub id: String,
    pub owner_id: String,
    pub key: ProfileFactKey,
    pub value: ProfileFactValue,
    pub status: VerificationStatus,
    pub evidence: Option<FactEvidence>,
    #[serde(default)]
    pub visibility: FactVisibility,
    #[serde(default)]
    pub consent: FactConsent,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub retention_until: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

impl ProfileFact {
    pub fn new(
        owner_id: impl Into<String>,
        key: ProfileFactKey,
        value: ProfileFactValue,
        visibility: FactVisibility,
        consent: FactConsent,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<Self, String> {
        let fact = Self {
            id: Uuid::new_v4().to_string(),
            owner_id: owner_id.into(),
            key,
            value,
            status: VerificationStatus::SelfDeclared,
            evidence: None,
            visibility,
            consent,
            created_at: now,
            expires_at,
            retention_until: expires_at + Duration::days(30),
            revoked_at: None,
        };
        fact.validate(now)?;
        Ok(fact)
    }

    pub fn review_evidence(
        &mut self,
        reference: impl Into<String>,
        kind: impl Into<String>,
        reviewed_at: DateTime<Utc>,
    ) -> Result<(), String> {
        let reference = reference.into();
        let kind = kind.into();
        if reference.trim().is_empty() || kind.trim().is_empty() {
            return Err("Reviewed evidence requires a reference and kind".into());
        }
        if reference.len() > MAX_TEXT_LEN
            || kind.len() > MAX_TEXT_LEN
            || reviewed_at > Utc::now() + Duration::minutes(5)
        {
            return Err("Evidence review metadata is invalid".into());
        }
        self.evidence = Some(FactEvidence {
            reference,
            kind,
            reviewed_at: Some(reviewed_at),
            verified_at: None,
        });
        self.status = VerificationStatus::EvidenceReviewed;
        Ok(())
    }

    pub fn verify_evidence(&mut self, verified_at: DateTime<Utc>) -> Result<(), String> {
        let evidence = self
            .evidence
            .as_mut()
            .filter(|evidence| evidence.reviewed_at.is_some())
            .ok_or_else(|| "Verification requires reviewed evidence".to_owned())?;
        if evidence
            .reviewed_at
            .is_some_and(|reviewed_at| reviewed_at > verified_at)
            || verified_at > Utc::now() + Duration::minutes(5)
        {
            return Err("Evidence verification timestamp is invalid".into());
        }
        evidence.verified_at = Some(verified_at);
        self.status = VerificationStatus::Verified;
        Ok(())
    }

    pub fn status_at(&self, now: DateTime<Utc>) -> VerificationStatus {
        if self.expires_at <= now {
            VerificationStatus::Expired
        } else {
            self.status.clone()
        }
    }

    pub fn is_match_eligible(&self, now: DateTime<Utc>) -> bool {
        self.revoked_at.is_none() && self.expires_at > now && self.consent.use_for_matching
    }

    pub fn is_visible_to(&self, audience: FactAudience, now: DateTime<Utc>) -> bool {
        if audience == FactAudience::Owner {
            return true;
        }
        if self.revoked_at.is_some() || self.expires_at <= now || !self.consent.disclose_value {
            return false;
        }
        match (self.visibility, audience) {
            (FactVisibility::Private, _) | (FactVisibility::Matches, FactAudience::Public) => false,
            (FactVisibility::Matches, FactAudience::Match)
            | (FactVisibility::Public, FactAudience::Match | FactAudience::Public) => true,
            _ => false,
        }
    }

    pub fn validate(&self, now: DateTime<Utc>) -> Result<(), String> {
        if self.id.trim().is_empty() || self.owner_id.trim().is_empty() {
            return Err("Fact and owner IDs are required".into());
        }
        if self.expires_at <= self.created_at
            || self.retention_until < self.expires_at
            || self.retention_until > self.created_at + Duration::days(395)
        {
            return Err("Fact expiry and retention must be bounded".into());
        }
        if self.created_at > now + Duration::minutes(5) {
            return Err("Fact creation time cannot be in the future".into());
        }
        if !key_matches_value(&self.key, &self.value) {
            return Err("Fact key and typed value do not match".into());
        }
        validate_value(&self.value)?;
        match &self.status {
            VerificationStatus::SelfDeclared if self.evidence.is_some() => {
                return Err("Self-declared facts cannot claim reviewed evidence".into())
            }
            VerificationStatus::EvidenceReviewed
                if self.evidence.as_ref().is_none_or(|evidence| {
                    evidence.reference.trim().is_empty()
                        || evidence.kind.trim().is_empty()
                        || evidence.reviewed_at.is_none()
                        || evidence.verified_at.is_some()
                        || evidence
                            .reviewed_at
                            .is_some_and(|reviewed_at| reviewed_at > now + Duration::minutes(5))
                }) =>
            {
                return Err("Evidence-reviewed facts require reviewed evidence".into())
            }
            VerificationStatus::Verified
                if self.evidence.as_ref().is_none_or(|evidence| {
                    evidence.reference.trim().is_empty()
                        || evidence.kind.trim().is_empty()
                        || evidence.reviewed_at.is_none()
                        || evidence.verified_at.is_none()
                        || evidence
                            .reviewed_at
                            .is_some_and(|reviewed_at| reviewed_at > now + Duration::minutes(5))
                        || evidence.verified_at.is_some_and(|verified_at| {
                            verified_at > now + Duration::minutes(5)
                                || evidence
                                    .reviewed_at
                                    .is_some_and(|reviewed_at| verified_at < reviewed_at)
                        })
                }) =>
            {
                return Err("Verified facts require reviewed and verified evidence".into())
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct IncomeRange {
    pub minimum: IncomeBracket,
    pub maximum: IncomeBracket,
    pub currency: CurrencyCode,
    pub period: PayPeriod,
}

impl IncomeRange {
    pub fn validate(&self) -> Result<(), String> {
        if !CurrencyCode::is_valid(self.currency.as_str()) {
            return Err("Income currency must be a three-letter uppercase code".into());
        }
        if self.minimum > self.maximum {
            return Err("Income range minimum must not exceed its maximum".into());
        }
        Ok(())
    }

    pub fn matches(&self, income: &IncomeBand) -> bool {
        income.currency == self.currency
            && income.period == self.period
            && income.bracket.in_range(self.minimum, self.maximum)
    }
}

fn key_matches_value(key: &ProfileFactKey, value: &ProfileFactValue) -> bool {
    matches!(
        (key, value),
        (
            ProfileFactKey::Institution,
            ProfileFactValue::Institution { .. }
        ) | (ProfileFactKey::Course, ProfileFactValue::Course { .. })
            | (
                ProfileFactKey::EducationStatus,
                ProfileFactValue::EducationStatus(_)
            )
            | (
                ProfileFactKey::Occupation,
                ProfileFactValue::Occupation { .. }
            )
            | (ProfileFactKey::Income, ProfileFactValue::Income(_))
            | (ProfileFactKey::City, ProfileFactValue::City { .. })
            | (ProfileFactKey::DistanceKm, ProfileFactValue::DistanceKm(_))
            | (
                ProfileFactKey::RelationshipIntent,
                ProfileFactValue::RelationshipIntent(_)
            )
            | (
                ProfileFactKey::MarriageIntent,
                ProfileFactValue::MarriageIntent(_)
            )
            | (
                ProfileFactKey::ChildrenIntent,
                ProfileFactValue::ChildrenIntent(_)
            )
            | (
                ProfileFactKey::RelocationIntent,
                ProfileFactValue::RelocationIntent(_)
            )
            | (ProfileFactKey::Values, ProfileFactValue::Values(_))
            | (ProfileFactKey::Finance, ProfileFactValue::Finance(_))
            | (ProfileFactKey::Lifestyle, ProfileFactValue::Lifestyle(_))
            | (
                ProfileFactKey::Dealbreaker,
                ProfileFactValue::Dealbreaker(_)
            )
    )
}

fn validate_value(value: &ProfileFactValue) -> Result<(), String> {
    let text_ok = |text: &str| !text.trim().is_empty() && text.len() <= MAX_TEXT_LEN;
    let aliases_ok = |aliases: &[String]| {
        aliases.len() <= MAX_ALIASES && aliases.iter().all(|alias| text_ok(alias))
    };
    match value {
        ProfileFactValue::Institution {
            canonical_name,
            aliases,
        } if !text_ok(canonical_name) || !aliases_ok(aliases) => {
            Err("Institution name or aliases are invalid".into())
        }
        ProfileFactValue::Course { name, aliases } if !text_ok(name) || !aliases_ok(aliases) => {
            Err("Course name or aliases are invalid".into())
        }
        ProfileFactValue::Occupation { title, field }
            if !text_ok(title) || field.as_ref().is_some_and(|field| !text_ok(field)) =>
        {
            Err("Occupation values are invalid".into())
        }
        ProfileFactValue::City { name, country_code }
            if !text_ok(name)
                || country_code.len() != 2
                || !country_code.bytes().all(|byte| byte.is_ascii_uppercase()) =>
        {
            Err("City and country code are invalid".into())
        }
        ProfileFactValue::DistanceKm(km) if *km == 0 || *km > 500 => {
            Err("Distance must be between 1 and 500 km".into())
        }
        ProfileFactValue::Income(income) if !CurrencyCode::is_valid(income.currency.as_str()) => {
            Err("Income currency must be a three-letter uppercase code".into())
        }
        ProfileFactValue::Values(tags)
        | ProfileFactValue::Lifestyle(tags)
        | ProfileFactValue::Dealbreaker(tags)
            if tags.is_empty() || tags.len() > MAX_TAGS || tags.iter().any(|tag| !text_ok(tag)) =>
        {
            Err("Provide 1 to 30 non-empty values, each at most 200 bytes".into())
        }
        ProfileFactValue::Finance(styles) if styles.is_empty() || styles.len() > MAX_TAGS => {
            Err("Provide 1 to 30 financial style values".into())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(value: ProfileFactValue) -> ProfileFact {
        let now = Utc::now();
        ProfileFact::new(
            "owner",
            match &value {
                ProfileFactValue::Income(_) => ProfileFactKey::Income,
                _ => ProfileFactKey::Lifestyle,
            },
            value,
            FactVisibility::Matches,
            FactConsent {
                use_for_matching: true,
                disclose_value: false,
            },
            now + Duration::days(30),
            now,
        )
        .unwrap()
    }

    #[test]
    fn verified_status_requires_reviewed_evidence() {
        let mut fact = fact(ProfileFactValue::Income(IncomeBand {
            bracket: IncomeBracket::From80kTo120k,
            currency: CurrencyCode::parse("THB").unwrap(),
            period: PayPeriod::Monthly,
        }));
        assert!(fact.verify_evidence(Utc::now()).is_err());
        fact.review_evidence("evidence-1", "document", Utc::now())
            .unwrap();
        fact.verify_evidence(Utc::now()).unwrap();
        fact.validate(Utc::now()).unwrap();
        assert_eq!(fact.status, VerificationStatus::Verified);
    }

    #[test]
    fn income_is_bucketed_and_range_matching_is_currency_and_period_scoped() {
        let band = IncomeBand {
            bracket: IncomeBracket::From80kTo120k,
            currency: CurrencyCode::parse("THB").unwrap(),
            period: PayPeriod::Monthly,
        };
        let query = IncomeRange {
            minimum: IncomeBracket::From50kTo80k,
            maximum: IncomeBracket::From80kTo120k,
            currency: CurrencyCode::parse("THB").unwrap(),
            period: PayPeriod::Monthly,
        };
        assert!(query.matches(&band));
        let annual = IncomeBand {
            period: PayPeriod::Annual,
            ..band.clone()
        };
        assert!(!query.matches(&annual));
        let invalid = IncomeRange {
            minimum: IncomeBracket::Over200k,
            maximum: IncomeBracket::Under30k,
            ..query
        };
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn consent_is_opt_in_and_revocation_disables_matching() {
        let now = Utc::now();
        let mut profile_fact = fact(ProfileFactValue::Lifestyle(vec!["hiking".into()]));
        assert!(profile_fact.is_match_eligible(now));
        assert!(!profile_fact.is_visible_to(FactAudience::Match, now));
        profile_fact.consent.disclose_value = true;
        assert!(profile_fact.is_visible_to(FactAudience::Match, now));
        assert!(!profile_fact.is_visible_to(FactAudience::Public, now));
        profile_fact.revoked_at = Some(now);
        profile_fact.consent.use_for_matching = false;
        assert!(!profile_fact.is_match_eligible(now));
        assert!(!profile_fact.is_visible_to(FactAudience::Match, now));

        let mut private = fact(ProfileFactValue::Lifestyle(vec!["hiking".into()]));
        private.visibility = FactVisibility::Private;
        assert!(private.is_match_eligible(now));
        assert!(!private.is_visible_to(FactAudience::Match, now));
    }

    #[test]
    fn key_value_mismatch_and_unbounded_distance_are_rejected() {
        let now = Utc::now();
        assert!(ProfileFact::new(
            "owner",
            ProfileFactKey::Income,
            ProfileFactValue::Lifestyle(vec!["hiking".into()]),
            FactVisibility::Private,
            FactConsent::default(),
            now + Duration::days(1),
            now,
        )
        .is_err());
        assert!(ProfileFact::new(
            "owner",
            ProfileFactKey::DistanceKm,
            ProfileFactValue::DistanceKm(501),
            FactVisibility::Private,
            FactConsent::default(),
            now + Duration::days(1),
            now,
        )
        .is_err());
        let invalid_currency = IncomeRange {
            minimum: IncomeBracket::Under30k,
            maximum: IncomeBracket::Over200k,
            currency: serde_json::from_str("\"$$$\"").unwrap(),
            period: PayPeriod::Monthly,
        };
        assert!(invalid_currency.validate().is_err());
    }

    #[test]
    fn exact_income_amounts_are_not_accepted_as_typed_income() {
        let value = serde_json::to_value(ProfileFactValue::Income(IncomeBand {
            bracket: IncomeBracket::From80kTo120k,
            currency: CurrencyCode::parse("THB").unwrap(),
            period: PayPeriod::Monthly,
        }))
        .unwrap();
        let mut income = value["value"].as_object().unwrap().clone();
        income.insert("amount".into(), serde_json::json!(80000));
        let mut value = value;
        value["value"] = serde_json::Value::Object(income);
        assert!(serde_json::from_value::<ProfileFactValue>(value).is_err());
    }
}
