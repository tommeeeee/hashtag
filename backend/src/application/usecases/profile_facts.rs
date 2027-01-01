use super::super::{
    ports::ProfileFactsPort,
    services::{support::user, AppResult, Services},
};
use crate::domain::{
    error::{AppError, ErrorKind},
    profile_facts::{
        FactConsent, FactVisibility, IncomeRange, ProfileFact, ProfileFactKey, ProfileFactValue,
    },
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::json;

const DEFAULT_EXPIRY_DAYS: u16 = 180;
const MAX_EXPIRY_DAYS: u16 = 365;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateProfileFactInput {
    pub key: ProfileFactKey,
    pub value: ProfileFactValue,
    #[serde(default)]
    pub visibility: FactVisibility,
    #[serde(default)]
    pub consent: FactConsent,
    pub expires_in_days: Option<u16>,
}

fn port(service: &Services) -> Result<&dyn ProfileFactsPort, AppError> {
    service.profile_facts.as_deref().ok_or_else(|| {
        AppError(
            ErrorKind::Unavailable,
            "Typed profile facts are unavailable".into(),
        )
    })
}

pub async fn create(
    service: &Services,
    token: Option<&str>,
    input: CreateProfileFactInput,
) -> AppResult {
    let owner_id = user(service.repository.as_ref(), token).await?;
    let expiry_days = input.expires_in_days.unwrap_or(DEFAULT_EXPIRY_DAYS);
    if !(1..=MAX_EXPIRY_DAYS).contains(&expiry_days) {
        return Err(AppError(
            ErrorKind::Invalid,
            format!("expires_in_days must be between 1 and {MAX_EXPIRY_DAYS}"),
        ));
    }

    let now = Utc::now();
    let fact = ProfileFact::new(
        owner_id,
        input.key,
        input.value,
        input.visibility,
        input.consent,
        now + Duration::days(i64::from(expiry_days)),
        now,
    )
    .map_err(|message| AppError(ErrorKind::Invalid, message))?;
    port(service)?.create_profile_fact(&fact).await?;
    Ok(json!(fact))
}

pub async fn list(service: &Services, token: Option<&str>) -> AppResult {
    let owner_id = user(service.repository.as_ref(), token).await?;
    let now = Utc::now();
    let mut facts = port(service)?.list_profile_facts(&owner_id, now).await?;
    for fact in &mut facts {
        fact.status = fact.status_at(now);
    }
    Ok(json!({ "facts": facts }))
}

pub async fn revoke(service: &Services, token: Option<&str>, fact_id: &str) -> AppResult {
    let owner_id = user(service.repository.as_ref(), token).await?;
    let revoked = port(service)?
        .revoke_profile_fact(&owner_id, fact_id, Utc::now())
        .await?;
    Ok(json!({ "revoked": revoked }))
}

pub async fn income_range_preview(
    service: &Services,
    token: Option<&str>,
    range: IncomeRange,
) -> AppResult {
    range
        .validate()
        .map_err(|message| AppError(ErrorKind::Invalid, message))?;
    let owner_id = user(service.repository.as_ref(), token).await?;
    let now = Utc::now();
    let facts = port(service)?.list_profile_facts(&owner_id, now).await?;
    let matches = facts.iter().any(|fact| {
        fact.revoked_at.is_none()
            && fact.expires_at > now
            && fact.key == ProfileFactKey::Income
            && matches!(&fact.value, ProfileFactValue::Income(income) if range.matches(income))
    });
    Ok(json!({ "matches": matches }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::profile_facts::{CurrencyCode, IncomeBand, IncomeBracket, PayPeriod};

    #[test]
    fn create_request_cannot_claim_verification_or_supply_an_exact_amount() {
        let value = serde_json::to_value(ProfileFactValue::Income(IncomeBand {
            bracket: IncomeBracket::From80kTo120k,
            currency: CurrencyCode::parse("THB").unwrap(),
            period: PayPeriod::Monthly,
        }))
        .unwrap();
        let mut input = serde_json::json!({
            "key": ProfileFactKey::Income,
            "value": value,
            "status": "verified"
        });
        assert!(serde_json::from_value::<CreateProfileFactInput>(input.clone()).is_err());
        input.as_object_mut().unwrap().remove("status");
        input["value"]["value"]["amount"] = serde_json::json!(80000);
        assert!(serde_json::from_value::<CreateProfileFactInput>(input).is_err());
    }
}
