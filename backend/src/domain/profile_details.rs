use chrono::{DateTime, Datelike, LocalResult, NaiveDate, NaiveTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DatePrecision {
    Exact,
    Approximate,
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BirthCalendar {
    #[default]
    Gregorian,
    ThaiBuddhist,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DstOccurrence {
    Earlier,
    Later,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum MbtiType {
    #[serde(rename = "INTJ")]
    Intj,
    #[serde(rename = "INTP")]
    Intp,
    #[serde(rename = "ENTJ")]
    Entj,
    #[serde(rename = "ENTP")]
    Entp,
    #[serde(rename = "INFJ")]
    Infj,
    #[serde(rename = "INFP")]
    Infp,
    #[serde(rename = "ENFJ")]
    Enfj,
    #[serde(rename = "ENFP")]
    Enfp,
    #[serde(rename = "ISTJ")]
    Istj,
    #[serde(rename = "ISFJ")]
    Isfj,
    #[serde(rename = "ESTJ")]
    Estj,
    #[serde(rename = "ESFJ")]
    Esfj,
    #[serde(rename = "ISTP")]
    Istp,
    #[serde(rename = "ISFP")]
    Isfp,
    #[serde(rename = "ESTP")]
    Estp,
    #[serde(rename = "ESFP")]
    Esfp,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct BirthPlace {
    pub id: String,
    pub city: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
    pub time_zone: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct ProfileDetails {
    pub mbti_type: Option<MbtiType>,
    pub mbti_display_consent: bool,
    pub mbti_matching_consent: bool,
    pub birth_date: Option<String>,
    pub birth_date_entered: Option<String>,
    pub birth_date_precision: DatePrecision,
    pub birth_calendar: BirthCalendar,
    pub birth_time_local: Option<String>,
    pub birth_time_precision: DatePrecision,
    pub birth_place: Option<BirthPlace>,
    pub dst_occurrence: Option<DstOccurrence>,
    pub birth_utc_offset_seconds: Option<i32>,
    pub birth_instant_utc: Option<DateTime<Utc>>,
    pub astrology_consent: bool,
    pub birth_chart_matching_consent: bool,
    pub chart_story_external_provider_consent: bool,
    pub chart_story_consent_generation: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProfileDetailsInput {
    pub mbti_type: Option<MbtiType>,
    pub mbti_display_consent: bool,
    pub mbti_matching_consent: bool,
    pub birth_date: Option<String>,
    pub birth_date_precision: DatePrecision,
    pub birth_calendar: BirthCalendar,
    pub birth_time_local: Option<String>,
    pub birth_time_precision: DatePrecision,
    pub birth_place_id: Option<String>,
    pub dst_occurrence: Option<DstOccurrence>,
    pub astrology_consent: bool,
    pub birth_chart_matching_consent: bool,
    pub chart_story_external_provider_consent: bool,
}

impl ProfileDetails {
    pub fn from_input(
        mut input: ProfileDetailsInput,
        place: Option<BirthPlace>,
    ) -> Result<Self, String> {
        let birth_date_entered = input.birth_date.clone();
        let birth_date = normalize_birth_date(
            input.birth_date.take(),
            input.birth_date_precision,
            input.birth_calendar,
        )?;

        if !input.astrology_consent {
            input.birth_time_local = None;
            input.birth_time_precision = DatePrecision::Unknown;
            input.birth_place_id = None;
            input.dst_occurrence = None;
            input.birth_chart_matching_consent = false;
            input.chart_story_external_provider_consent = false;
        }

        let (place, offset, instant, dst_occurrence) = resolve_birth_time(
            birth_date.as_deref(),
            input.birth_date_precision,
            input.birth_time_local.as_deref(),
            input.birth_time_precision,
            place,
            input.dst_occurrence,
        )?;

        Ok(Self {
            mbti_type: input.mbti_type,
            mbti_display_consent: input.mbti_display_consent,
            mbti_matching_consent: input.mbti_matching_consent,
            birth_date,
            birth_date_entered,
            birth_date_precision: input.birth_date_precision,
            birth_calendar: input.birth_calendar,
            birth_time_local: input.birth_time_local,
            birth_time_precision: input.birth_time_precision,
            birth_place: place,
            dst_occurrence,
            birth_utc_offset_seconds: offset,
            birth_instant_utc: instant,
            astrology_consent: input.astrology_consent,
            birth_chart_matching_consent: input.birth_chart_matching_consent,
            chart_story_external_provider_consent: input.chart_story_external_provider_consent,
            chart_story_consent_generation: 0,
        })
    }

    pub fn age_eligible(&self, today: NaiveDate) -> bool {
        if self.birth_date_precision != DatePrecision::Exact {
            return false;
        }
        self.birth_date
            .as_deref()
            .and_then(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
            .is_some_and(|date| (18..=120).contains(&age_on(date, today)))
    }
}

pub fn age_on(birth_date: NaiveDate, today: NaiveDate) -> i32 {
    today.year()
        - birth_date.year()
        - i32::from((today.month(), today.day()) < (birth_date.month(), birth_date.day()))
}

fn normalize_birth_date(
    date: Option<String>,
    precision: DatePrecision,
    calendar: BirthCalendar,
) -> Result<Option<String>, String> {
    match (precision, date) {
        (DatePrecision::Unknown, None) => Ok(None),
        (DatePrecision::Unknown, Some(_)) => {
            Err("An unknown birth date must not include a date value".into())
        }
        (_, None) => Err("Provide a birth date or select unknown precision".into()),
        (_, Some(date)) => {
            let (year, month, day) = date
                .trim()
                .split_once('-')
                .and_then(|(year, rest)| {
                    let (month, day) = rest.split_once('-')?;
                    Some((
                        year.parse::<i32>().ok()?,
                        month.parse::<u32>().ok()?,
                        day.parse::<u32>().ok()?,
                    ))
                })
                .ok_or_else(|| "Birth date must be a valid YYYY-MM-DD date".to_string())?;
            let year = if calendar == BirthCalendar::ThaiBuddhist {
                year.checked_sub(543).ok_or_else(|| {
                    "Thai Buddhist year is outside the supported range".to_string()
                })?
            } else {
                year
            };
            let parsed = NaiveDate::from_ymd_opt(year, month, day)
                .ok_or_else(|| "Birth date must be a valid YYYY-MM-DD date".to_string())?;
            Ok(Some(parsed.format("%Y-%m-%d").to_string()))
        }
    }
}

fn resolve_birth_time(
    birth_date: Option<&str>,
    date_precision: DatePrecision,
    local_time: Option<&str>,
    time_precision: DatePrecision,
    place: Option<BirthPlace>,
    dst_occurrence: Option<DstOccurrence>,
) -> Result<
    (
        Option<BirthPlace>,
        Option<i32>,
        Option<DateTime<Utc>>,
        Option<DstOccurrence>,
    ),
    String,
> {
    match (time_precision, local_time) {
        (DatePrecision::Unknown, None) => return Ok((place, None, None, None)),
        (DatePrecision::Unknown, Some(_)) => {
            return Err("Unknown birth time must not include a time value".into())
        }
        (_, None) => return Err("Provide local birth time or select unknown precision".into()),
        (_, Some(_)) => {}
    }

    let local_date = birth_date.ok_or_else(|| {
        "A known birth time requires a known birth date to resolve daylight saving time".to_string()
    })?;
    let parsed_date = NaiveDate::parse_from_str(local_date, "%Y-%m-%d")
        .map_err(|_| "Birth date must be a valid YYYY-MM-DD date".to_string())?;
    let local_time = NaiveTime::parse_from_str(local_time.unwrap(), "%H:%M")
        .map_err(|_| "Birth time must use local HH:mm format".to_string())?;
    let place = place.ok_or_else(|| "Choose a birth city from the location search".to_string())?;
    let zone = place
        .time_zone
        .parse::<Tz>()
        .map_err(|_| "Birth city has an invalid IANA time zone".to_string())?;
    let local = parsed_date.and_time(local_time);
    let (offset, instant, resolved_occurrence) = match zone.from_local_datetime(&local) {
        LocalResult::None => {
            return Err(
                "That local birth time does not exist because of a daylight-saving transition"
                    .into(),
            )
        }
        LocalResult::Single(value) => (value.offset().fix().local_minus_utc(), Some(value), None),
        LocalResult::Ambiguous(first, second) => {
            let choice = dst_occurrence.ok_or_else(|| {
                "This local time occurs twice; choose the earlier or later daylight-saving occurrence".to_string()
            })?;
            let selected = match choice {
                DstOccurrence::Earlier if first <= second => first,
                DstOccurrence::Earlier => second,
                DstOccurrence::Later if first <= second => second,
                DstOccurrence::Later => first,
            };
            (
                selected.offset().fix().local_minus_utc(),
                Some(selected),
                Some(choice),
            )
        }
    };

    if date_precision != DatePrecision::Exact || time_precision != DatePrecision::Exact {
        return Ok((Some(place), None, None, resolved_occurrence));
    }

    Ok((
        Some(place),
        Some(offset),
        instant.map(|value| value.with_timezone(&Utc)),
        resolved_occurrence,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(time_zone: &str) -> BirthPlace {
        BirthPlace {
            id: "test-place".into(),
            city: "Test City".into(),
            country: "Test Country".into(),
            latitude: 0.0,
            longitude: 0.0,
            time_zone: time_zone.into(),
            aliases: vec![],
        }
    }

    fn input() -> ProfileDetailsInput {
        ProfileDetailsInput {
            birth_date: Some("2000-01-01".into()),
            birth_date_precision: DatePrecision::Exact,
            birth_time_precision: DatePrecision::Unknown,
            astrology_consent: true,
            ..Default::default()
        }
    }

    #[test]
    fn all_sixteen_mbti_types_round_trip_and_skip_is_unknown() {
        let all = [
            MbtiType::Intj,
            MbtiType::Intp,
            MbtiType::Entj,
            MbtiType::Entp,
            MbtiType::Infj,
            MbtiType::Infp,
            MbtiType::Enfj,
            MbtiType::Enfp,
            MbtiType::Istj,
            MbtiType::Isfj,
            MbtiType::Estj,
            MbtiType::Esfj,
            MbtiType::Istp,
            MbtiType::Isfp,
            MbtiType::Estp,
            MbtiType::Esfp,
        ];
        let json = serde_json::to_value(all).unwrap();
        assert_eq!(json.as_array().unwrap().len(), 16);
        assert_eq!(serde_json::from_value::<[MbtiType; 16]>(json).unwrap(), all);
        let skipped = ProfileDetails::from_input(
            ProfileDetailsInput {
                mbti_type: None,
                ..Default::default()
            },
            None,
        )
        .unwrap();
        assert_eq!(skipped.mbti_type, None);
    }

    #[test]
    fn leap_day_age_changes_on_march_first() {
        let birth = NaiveDate::from_ymd_opt(2008, 2, 29).unwrap();
        assert_eq!(
            age_on(birth, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()),
            17
        );
        assert_eq!(
            age_on(birth, NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()),
            18
        );
    }

    #[test]
    fn approximate_and_underage_birth_dates_do_not_verify_adulthood() {
        let exact_minor = ProfileDetails::from_input(
            ProfileDetailsInput {
                birth_date: Some("2009-01-02".into()),
                birth_date_precision: DatePrecision::Exact,
                ..Default::default()
            },
            None,
        )
        .unwrap();
        assert!(!exact_minor.age_eligible(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()));

        let approximate_adult = ProfileDetails::from_input(
            ProfileDetailsInput {
                birth_date: Some("2000-01-01".into()),
                birth_date_precision: DatePrecision::Approximate,
                ..Default::default()
            },
            None,
        )
        .unwrap();
        assert!(!approximate_adult.age_eligible(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()));
    }

    #[test]
    fn thai_buddhist_year_normalizes_to_gregorian() {
        let details = ProfileDetails::from_input(
            ProfileDetailsInput {
                birth_date: Some("2543-02-29".into()),
                birth_date_precision: DatePrecision::Exact,
                birth_calendar: BirthCalendar::ThaiBuddhist,
                ..Default::default()
            },
            None,
        )
        .unwrap();
        assert_eq!(details.birth_date.as_deref(), Some("2000-02-29"));
        assert_eq!(details.birth_date_entered.as_deref(), Some("2543-02-29"));
        assert_eq!(details.birth_calendar, BirthCalendar::ThaiBuddhist);
    }

    #[test]
    fn daylight_saving_gap_is_rejected_and_overlap_requires_choice() {
        let mut data = input();
        data.birth_date = Some("2024-03-10".into());
        data.birth_time_local = Some("02:30".into());
        data.birth_time_precision = DatePrecision::Exact;
        assert!(
            ProfileDetails::from_input(data.clone(), Some(place("America/New_York")))
                .unwrap_err()
                .contains("does not exist")
        );

        data.birth_date = Some("2024-11-03".into());
        data.birth_time_local = Some("01:30".into());
        let error =
            ProfileDetails::from_input(data.clone(), Some(place("America/New_York"))).unwrap_err();
        assert!(error.contains("occurs twice"));

        data.dst_occurrence = Some(DstOccurrence::Earlier);
        let earlier =
            ProfileDetails::from_input(data.clone(), Some(place("America/New_York"))).unwrap();
        data.dst_occurrence = Some(DstOccurrence::Later);
        let later = ProfileDetails::from_input(data, Some(place("America/New_York"))).unwrap();
        assert_eq!(
            earlier.birth_utc_offset_seconds.unwrap() - later.birth_utc_offset_seconds.unwrap(),
            3600
        );
    }

    #[test]
    fn unknown_birth_time_has_no_derived_instant_but_exact_date_is_age_eligible() {
        let details = ProfileDetails::from_input(input(), Some(place("Asia/Bangkok"))).unwrap();
        assert!(details.birth_time_local.is_none());
        assert!(details.birth_utc_offset_seconds.is_none());
        assert!(details.birth_instant_utc.is_none());
        assert!(details.age_eligible(NaiveDate::from_ymd_opt(2020, 1, 1).unwrap()));
    }

    #[test]
    fn revoking_astrology_clears_place_and_time_but_keeps_age_and_mbti_scopes_separate() {
        let details = ProfileDetails::from_input(
            ProfileDetailsInput {
                mbti_type: Some(MbtiType::Infj),
                mbti_display_consent: true,
                mbti_matching_consent: false,
                birth_date: Some("2000-01-01".into()),
                birth_date_precision: DatePrecision::Exact,
                birth_time_local: Some("12:30".into()),
                birth_time_precision: DatePrecision::Exact,
                birth_place_id: Some("test-place".into()),
                astrology_consent: false,
                ..Default::default()
            },
            None,
        )
        .unwrap();
        assert!(details.age_eligible(NaiveDate::from_ymd_opt(2020, 1, 1).unwrap()));
        assert!(details.birth_place.is_none());
        assert!(details.birth_time_local.is_none());
        assert!(!details.astrology_consent);
        assert!(details.mbti_display_consent);
        assert!(!details.mbti_matching_consent);
        assert_eq!(details.mbti_type, Some(MbtiType::Infj));
    }
}
