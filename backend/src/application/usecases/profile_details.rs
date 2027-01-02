use super::super::services::{
    support::{invalid, user},
    AppResult, Services,
};
use crate::{
    application::ports::Repository,
    domain::{
        error::{AppError, ErrorKind},
        profile_details::{BirthPlace, ProfileDetails, ProfileDetailsInput},
    },
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};

const DETAILS: &str = "profile_details";
const BIRTH_PLACE: &str = "birth_place";
const NATAL_CHART: &str = "natal_chart";

#[derive(Debug, Deserialize)]
pub struct BirthPlaceSearch {
    pub q: String,
}

pub async fn get(service: &Services, token: Option<&str>) -> AppResult {
    let repo = service.repository.as_ref();
    let uid = user(repo, token).await?;
    let details = match repo.get(DETAILS, &uid).await? {
        Some(value) => serde_json::from_value::<ProfileDetails>(value)
            .map_err(|_| invalid("Invalid saved profile details"))?,
        None => ProfileDetails::default(),
    };
    let age_eligible = details.age_eligible(Utc::now().date_naive());
    Ok(json!({"details": details, "age_eligible": age_eligible}))
}

pub async fn search_birth_places(
    service: &Services,
    token: Option<&str>,
    query: &str,
) -> AppResult {
    let repo = service.repository.as_ref();
    let _uid = user(repo, token).await?;
    let query = query.trim().to_lowercase();
    if query.chars().count() < 2 || query.chars().count() > 80 {
        return Err(invalid("Search for a birth city using 2–80 characters"));
    }

    let places = repo.list(BIRTH_PLACE, None).await?;
    let results: Vec<BirthPlace> = places
        .into_iter()
        .filter_map(|value| serde_json::from_value::<BirthPlace>(value).ok())
        .filter(|place| {
            place.city.to_lowercase().contains(&query)
                || place.country.to_lowercase().contains(&query)
                || place
                    .aliases
                    .iter()
                    .any(|alias| alias.to_lowercase().contains(&query))
        })
        .take(20)
        .collect();
    Ok(json!(results))
}

pub async fn put(service: &Services, token: Option<&str>, input: ProfileDetailsInput) -> AppResult {
    let repo = service.repository.as_ref();
    let uid = user(repo, token).await?;
    let place = if input.astrology_consent {
        match input
            .birth_place_id
            .as_deref()
            .filter(|id| !id.trim().is_empty())
        {
            Some(id) => {
                let value = repo
                    .get(BIRTH_PLACE, id)
                    .await?
                    .ok_or_else(|| invalid("Choose a birth city from the location search"))?;
                Some(
                    serde_json::from_value::<BirthPlace>(value)
                        .map_err(|_| invalid("Invalid birth city catalog entry"))?,
                )
            }
            None => None,
        }
    } else {
        None
    };
    let details = ProfileDetails::from_input(input, place).map_err(|message| invalid(&message))?;
    let today = Utc::now().date_naive();
    if details.birth_date_precision == crate::domain::profile_details::DatePrecision::Exact
        && !details.age_eligible(today)
    {
        return Err(invalid(
            "The exact birth date must show an age from 18 through 120",
        ));
    }

    let prior = repo
        .get(DETAILS, &uid)
        .await?
        .map(|value| {
            serde_json::from_value::<ProfileDetails>(value)
                .map_err(|_| invalid("Invalid saved profile details"))
        })
        .transpose()?;
    let prior_consented = prior
        .as_ref()
        .is_some_and(|previous| previous.astrology_consent);
    let legacy_chart_data_present = if !details.astrology_consent || !prior_consented {
        repo.get(NATAL_CHART, &uid)
            .await?
            .is_some_and(|chart| !chart.is_null())
            || !repo
                .list("birth_chart_revision", Some(&uid))
                .await?
                .is_empty()
    } else {
        false
    };
    let astrology_revoked = prior_consented && !details.astrology_consent;
    let birth_inputs_changed = prior.as_ref().is_some_and(|previous| {
        previous.astrology_consent
            && details.astrology_consent
            && (previous.birth_date != details.birth_date
                || previous.birth_date_entered != details.birth_date_entered
                || previous.birth_date_precision != details.birth_date_precision
                || previous.birth_calendar != details.birth_calendar
                || previous.birth_time_local != details.birth_time_local
                || previous.birth_time_precision != details.birth_time_precision
                || previous.birth_place != details.birth_place
                || previous.dst_occurrence != details.dst_occurrence
                || previous.birth_utc_offset_seconds != details.birth_utc_offset_seconds)
    });
    let chart_matching_consent_changed = prior.as_ref().is_some_and(|previous| {
        previous.birth_chart_matching_consent != details.birth_chart_matching_consent
    });
    let chart_data_invalidated =
        astrology_revoked || legacy_chart_data_present || birth_inputs_changed;
    let mbti_changed = prior.as_ref().map_or_else(
        || {
            details.mbti_type.is_some()
                || details.mbti_display_consent
                || details.mbti_matching_consent
        },
        |previous| {
            previous.mbti_type != details.mbti_type
                || previous.mbti_display_consent != details.mbti_display_consent
                || previous.mbti_matching_consent != details.mbti_matching_consent
        },
    );
    let chart_recommendations_invalidated =
        chart_data_invalidated || chart_matching_consent_changed;
    let search_results_invalidated = chart_recommendations_invalidated || mbti_changed;
    if chart_recommendations_invalidated {
        invalidate_chart_search_results(service, &uid).await?;
    } else if search_results_invalidated {
        if let Some(cache) = &service.query_cache {
            cache
                .invalidate_search_results_for_user(&uid)
                .await
                .map_err(|error| {
                    AppError(
                        ErrorKind::Internal,
                        format!("Could not invalidate cached search results: {error}"),
                    )
                })?;
        }
        service.matcher.invalidate_user_search_cache(&uid).await?;
    }
    if chart_data_invalidated {
        // A structured revision contains its observed facts and derived values;
        // there are no separate persisted evaluation or interpretation records.
        repo.delete_owner_records("birth_chart_revision", &uid)
            .await?;
        repo.delete(NATAL_CHART, &uid).await?;
        if let Some(mut profile) = repo.get("profile", &uid).await? {
            profile["birth_chart"] = Value::Null;
            repo.put("profile", &uid, &uid, "", profile).await?;
        }
    }
    repo.put(DETAILS, &uid, &uid, "", json!(details)).await?;

    Ok(json!({
        "details": details,
        "age_eligible": details.age_eligible(today),
        "astrology_data_cleared": astrology_revoked,
        "charts_invalidated": chart_data_invalidated,
        "chart_matching_consent_changed": chart_matching_consent_changed,
        "search_results_invalidated": search_results_invalidated
    }))
}

pub async fn invalidate_chart_search_results(
    service: &Services,
    _uid: &str,
) -> Result<(), AppError> {
    if let Some(cache) = &service.query_cache {
        cache
            .invalidate_all_search_results()
            .await
            .map_err(|error| {
                AppError(
                    ErrorKind::Internal,
                    format!("Could not invalidate cached search results: {error}"),
                )
            })?;
    }
    service.matcher.invalidate_all_search_cache().await
}

pub async fn require_astrology_consent(repo: &dyn Repository, uid: &str) -> Result<(), AppError> {
    let allowed = repo
        .get(DETAILS, uid)
        .await?
        .and_then(|value| value["astrology_consent"].as_bool())
        .unwrap_or(false);
    if allowed {
        Ok(())
    } else {
        Err(AppError(
            ErrorKind::Forbidden,
            "Opt in to astrology use separately from age eligibility".into(),
        ))
    }
}
