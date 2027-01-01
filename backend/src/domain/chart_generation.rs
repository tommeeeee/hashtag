use astronomy_engine_bindings::{
    astro_aberration_t_ABERRATION, astro_body_t_BODY_JUPITER, astro_body_t_BODY_MARS,
    astro_body_t_BODY_MERCURY, astro_body_t_BODY_MOON, astro_body_t_BODY_NEPTUNE,
    astro_body_t_BODY_PLUTO, astro_body_t_BODY_SATURN, astro_body_t_BODY_SUN,
    astro_body_t_BODY_URANUS, astro_body_t_BODY_VENUS, Astronomy_GeoVector, Astronomy_MakeTime,
    Astronomy_RotateVector, Astronomy_Rotation_EQD_ECL, Astronomy_Rotation_EQJ_EQD,
    Astronomy_SunPosition,
};
use chrono::{
    DateTime, Datelike, Duration, LocalResult, NaiveDate, NaiveTime, Offset, TimeZone, Timelike,
    Utc,
};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::str::FromStr;
use uuid::Uuid;

pub const CHART_SCHEMA_VERSION: &str = "1.0";
pub const WESTERN_CALCULATION_VERSION: &str =
    "astronomy-engine-2.1.19/geocentric-tropical-ecliptic-of-date-v1";
pub const BAZI_CALCULATION_VERSION: &str = "solar-longitude-sexagenary-v1";

#[derive(Clone, Debug)]
pub struct BirthRecordInput {
    pub birth_date: String,
    pub birth_time: Option<String>,
    pub timezone: String,
    pub utc_offset_seconds: Option<i32>,
    pub birth_date_entered: Option<String>,
    pub birth_date_precision: String,
    pub birth_calendar: String,
    pub birth_time_entered: Option<String>,
    pub birth_time_precision: String,
    pub birth_place: BirthPlaceInput,
    pub astrology_consent: bool,
    pub birth_chart_matching_consent: bool,
}

#[derive(Clone, Debug)]
pub struct BirthPlaceInput {
    pub id: String,
    pub city: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FactStatus {
    Observed,
    Computed,
    UserCorrected,
    Unknown,
    Ambiguous,
    Conflicting,
    NotApplicable,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartFactType {
    Angle,
    Enum,
    Object,
    OrderedList,
    Text,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChartFact {
    pub id: String,
    pub key: String,
    #[serde(rename = "type")]
    pub fact_type: ChartFactType,
    pub value: Option<Value>,
    pub status: FactStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DerivedFact {
    pub id: String,
    pub key: String,
    #[serde(rename = "type")]
    pub fact_type: ChartFactType,
    pub value: Option<Value>,
    pub status: FactStatus,
    pub inputs: Vec<String>,
    pub rule_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChartRevision {
    pub schema_version: String,
    pub chart_id: String,
    pub revision: u32,
    pub subject_ref: String,
    pub system: String,
    pub school: String,
    pub source: Value,
    pub context: Value,
    pub calculation_version: String,
    pub facts: Vec<ChartFact>,
    pub derived: Vec<DerivedFact>,
    pub uncertainties: Vec<String>,
    pub review: Value,
    pub consent: Value,
}

#[derive(Clone, Debug)]
pub struct GeneratedCharts {
    pub western: ChartRevision,
    pub bazi: ChartRevision,
}

#[derive(Clone, Debug)]
struct ResolvedBirth {
    date: NaiveDate,
    timezone: Tz,
    local_time: Option<NaiveTime>,
    instant: Option<DateTime<Utc>>,
    precision: &'static str,
    utc_offset_minutes: Option<i32>,
    utc_offset_seconds: Option<i32>,
}

const SIGNS: [&str; 12] = [
    "aries",
    "taurus",
    "gemini",
    "cancer",
    "leo",
    "virgo",
    "libra",
    "scorpio",
    "sagittarius",
    "capricorn",
    "aquarius",
    "pisces",
];
const STEMS: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
const BRANCHES: [&str; 12] = [
    "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥",
];
const ELEMENTS: [&str; 5] = ["wood", "fire", "earth", "metal", "water"];
const BRANCH_ELEMENTS: [&str; 12] = [
    "water", "earth", "wood", "wood", "earth", "fire", "fire", "earth", "metal", "metal", "earth",
    "water",
];
const BODY_NAMES: [(&str, i32); 10] = [
    ("sun", astro_body_t_BODY_SUN),
    ("moon", astro_body_t_BODY_MOON),
    ("mercury", astro_body_t_BODY_MERCURY),
    ("venus", astro_body_t_BODY_VENUS),
    ("mars", astro_body_t_BODY_MARS),
    ("jupiter", astro_body_t_BODY_JUPITER),
    ("saturn", astro_body_t_BODY_SATURN),
    ("uranus", astro_body_t_BODY_URANUS),
    ("neptune", astro_body_t_BODY_NEPTUNE),
    ("pluto", astro_body_t_BODY_PLUTO),
];

pub fn generate(
    input: &BirthRecordInput,
    owner_ref: &str,
    western_revision: u32,
    bazi_revision: u32,
) -> Result<GeneratedCharts, String> {
    let birth = resolve_input(input)?;
    let western = western_chart(&birth, input, owner_ref, western_revision)?;
    let bazi = bazi_chart(&birth, input, owner_ref, bazi_revision)?;
    Ok(GeneratedCharts { western, bazi })
}

fn resolve_input(input: &BirthRecordInput) -> Result<ResolvedBirth, String> {
    let date = NaiveDate::parse_from_str(&input.birth_date, "%Y-%m-%d")
        .map_err(|_| "birth_date must use YYYY-MM-DD and be a valid Gregorian date".to_owned())?;
    if !(1800..=2200).contains(&date.year()) {
        return Err("Supported birth dates are from 1800 through 2200".into());
    }
    if date > Utc::now().date_naive() {
        return Err("birth_date cannot be in the future".into());
    }
    let timezone = Tz::from_str(input.timezone.trim())
        .map_err(|_| "timezone must be a valid IANA timezone such as Asia/Bangkok".to_owned())?;
    if input
        .utc_offset_seconds
        .is_some_and(|offset| !(-14 * 60 * 60..=14 * 60 * 60).contains(&offset))
    {
        return Err("utc_offset_seconds must be within the IANA timezone range of UTC-14:00 through UTC+14:00".into());
    }
    let Some(time_value) = input.birth_time.as_deref().filter(|s| !s.trim().is_empty()) else {
        if input.utc_offset_seconds.is_some() {
            return Err("utc_offset_seconds is only valid when birth_time is provided".into());
        }
        return Ok(ResolvedBirth {
            date,
            timezone,
            local_time: None,
            instant: None,
            precision: "unknown",
            utc_offset_minutes: None,
            utc_offset_seconds: None,
        });
    };
    let local_time = NaiveTime::parse_from_str(time_value, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(time_value, "%H:%M"))
        .map_err(|_| "birth_time must use HH:MM or HH:MM:SS local time".to_owned())?;
    let local = date.and_time(local_time);
    let instant = match timezone.from_local_datetime(&local) {
        LocalResult::Single(value) => {
            if input
                .utc_offset_seconds
                .is_some_and(|offset| offset != value.offset().fix().local_minus_utc())
            {
                return Err(
                    "utc_offset_seconds does not match the IANA timezone at this time".into(),
                );
            }
            value.with_timezone(&Utc)
        }
        LocalResult::Ambiguous(first, second) => {
            let Some(offset) = input.utc_offset_seconds else {
                return Err("This local time occurs twice during a daylight-saving transition; saved birth details must include the selected UTC offset".into());
            };
            [first, second]
                .into_iter()
                .find(|value| value.offset().fix().local_minus_utc() == offset)
                .ok_or_else(|| {
                    "utc_offset_seconds does not match either occurrence in this IANA timezone"
                        .to_owned()
                })?
                .with_timezone(&Utc)
        }
        LocalResult::None => {
            return Err(
                "This local time does not exist because the timezone clock skipped it".into(),
            )
        }
    };
    let offset_seconds = timezone
        .offset_from_utc_datetime(&instant.naive_utc())
        .fix()
        .local_minus_utc();
    Ok(ResolvedBirth {
        date,
        timezone,
        local_time: Some(local_time),
        instant: Some(instant),
        precision: if time_value.len() == 8 {
            "second"
        } else {
            "minute"
        },
        utc_offset_minutes: (offset_seconds % 60 == 0).then_some(offset_seconds / 60),
        utc_offset_seconds: Some(offset_seconds),
    })
}

fn chart_base(
    birth: &ResolvedBirth,
    input: &BirthRecordInput,
    owner_ref: &str,
    revision: u32,
    system: &str,
    school: &str,
    calculation_version: &str,
) -> ChartRevision {
    let mut conventions = serde_json::Map::new();
    conventions.insert("birth_time_basis".into(), json!("local_wall_time"));
    conventions.insert(
        "timezone_database".into(),
        json!("chrono-tz 0.10.4 with bundled IANA rules"),
    );
    if system == "western.natal" {
        conventions.insert(
            "planet_coordinates".into(),
            json!("geocentric tropical ecliptic of date"),
        );
        conventions.insert(
            "house_system".into(),
            json!("not_calculated_without_configured_house_system"),
        );
    } else {
        conventions.insert(
            "year_boundary".into(),
            json!("Li Chun, solar longitude 315 degrees"),
        );
        conventions.insert(
            "month_boundary".into(),
            json!("solar Jie terms, 30-degree solar-longitude sectors"),
        );
        conventions.insert("day_rollover".into(), json!("local civil midnight"));
        conventions.insert(
            "hour_branch".into(),
            json!("two-hour local civil intervals; Zi begins 23:00"),
        );
        conventions.insert(
            "ten_gods".into(),
            json!("day-master relative five-element generation/control and yin-yang polarity"),
        );
        conventions.insert(
            "hidden_stems".into(),
            json!("traditional branch-to-hidden-stem table, ordered as stored in this calculation version"),
        );
    }
    let time_local = birth.local_time.map(|t| t.format("%H:%M:%S").to_string());
    ChartRevision {
        schema_version: CHART_SCHEMA_VERSION.into(),
        chart_id: Uuid::new_v4().to_string(),
        revision,
        subject_ref: owner_ref.to_owned(),
        system: system.into(),
        school: school.into(),
        source: json!({
            "kind":"profile_details",
            "birth_date":birth.date.to_string(),
            "birth_date_entered":input.birth_date_entered,
            "birth_date_precision":input.birth_date_precision,
            "birth_calendar":input.birth_calendar,
            "birth_time_local":input.birth_time_entered,
            "birth_time_precision":input.birth_time_precision,
            "timezone":birth.timezone.name(),
            "birth_place":{
                "id":input.birth_place.id,
                "city":input.birth_place.city,
                "country":input.birth_place.country,
                "latitude":input.birth_place.latitude,
                "longitude":input.birth_place.longitude
            }
        }),
        context: json!({
            "calendar":input.birth_calendar,
            "birth_date":birth.date.to_string(),
            "birth_time_local":time_local,
            "time_precision":birth.precision,
            "timezone":birth.timezone.name(),
            "utc_offset_minutes":birth.utc_offset_minutes,
            "utc_offset_seconds":birth.utc_offset_seconds,
            "birth_date_precision":input.birth_date_precision,
            "birth_time_precision":input.birth_time_precision,
            "birth_place":{
                "id":input.birth_place.id,
                "city":input.birth_place.city,
                "country":input.birth_place.country,
                "latitude":input.birth_place.latitude,
                "longitude":input.birth_place.longitude
            },
            "zodiac": if system == "western.natal" { Some("tropical") } else { None },
            "house_system": if system == "western.natal" { Some("not_calculated_no_house_system_configured") } else { None },
            "conventions":conventions,
            "input_time_precision":input.birth_time_precision
        }),
        calculation_version: calculation_version.into(),
        facts: Vec::new(),
        derived: Vec::new(),
        uncertainties: Vec::new(),
        review: json!({"status":"pending","confirmed_revision":null}),
        consent: json!({
            "astrology_consent":input.astrology_consent,
            "use_for_matching":input.birth_chart_matching_consent,
            "allow_external_vision":false
        }),
    }
}

fn fact(
    id: &str,
    key: &str,
    fact_type: ChartFactType,
    value: Option<Value>,
    status: FactStatus,
    unit: Option<&str>,
    reason: Option<&str>,
) -> ChartFact {
    ChartFact {
        id: id.into(),
        key: key.into(),
        fact_type,
        value,
        status,
        unit: unit.map(str::to_owned),
        reason: reason.map(str::to_owned),
    }
}

fn derived(
    id: &str,
    key: &str,
    fact_type: ChartFactType,
    value: Option<Value>,
    status: FactStatus,
    inputs: Vec<String>,
    rule_id: &str,
    reason: Option<&str>,
) -> DerivedFact {
    DerivedFact {
        id: id.into(),
        key: key.into(),
        fact_type,
        value,
        status,
        inputs,
        rule_id: rule_id.into(),
        reason: reason.map(str::to_owned),
    }
}

fn western_chart(
    birth: &ResolvedBirth,
    input: &BirthRecordInput,
    owner_ref: &str,
    revision: u32,
) -> Result<ChartRevision, String> {
    let mut chart = chart_base(
        birth,
        input,
        owner_ref,
        revision,
        "western.natal",
        "tropical.geocentric.no-houses",
        WESTERN_CALCULATION_VERSION,
    );
    if let Some(instant) = birth.instant {
        for (name, body) in BODY_NAMES {
            let longitude = if body == astro_body_t_BODY_SUN {
                sun_longitude(instant)
            } else {
                body_longitude(body, instant)
            }?;
            let sign = (longitude / 30.0).floor() as usize % 12;
            let position_id = format!("western.{name}.position");
            let sign_id = format!("western.{name}.sign");
            chart.facts.push(fact(
                &position_id,
                &position_id,
                ChartFactType::Angle,
                Some(json!(longitude)),
                FactStatus::Computed,
                Some("degree"),
                None,
            ));
            chart.derived.push(derived(
                &sign_id,
                &sign_id,
                ChartFactType::Enum,
                Some(json!(SIGNS[sign])),
                FactStatus::Computed,
                vec![position_id],
                "western.tropical_longitude_to_sign.v1",
                None,
            ));
        }
        chart.uncertainties.push(
            "Natal axes and houses are omitted because no axis or house calculation is configured."
                .into(),
        );
    } else {
        let (start, end) = local_day_utc_range(birth.date, birth.timezone)?;
        let start_lon = sun_longitude(start)?;
        let end_lon = sun_longitude(end - Duration::seconds(1))?;
        let start_sign = (start_lon / 30.0).floor() as usize % 12;
        let end_sign = (end_lon / 30.0).floor() as usize % 12;
        let possible: Vec<&str> = if start_sign == end_sign {
            vec![SIGNS[start_sign]]
        } else {
            vec![SIGNS[start_sign], SIGNS[end_sign]]
        };
        chart.derived.push(derived(
            "western.sun.sign",
            "western.sun.sign",
            ChartFactType::Enum,
            Some(if possible.len() == 1 { json!(possible[0]) } else { json!({"possible":possible}) }),
            if possible.len() == 1 { FactStatus::Computed } else { FactStatus::Ambiguous },
            vec!["birth_record.birth_date".into()],
            "western.sun_sign.date_interval.v1",
            Some("Date-only range across the local civil day; no representative time or degree is assumed."),
        ));
        for (name, _) in BODY_NAMES.into_iter().skip(1) {
            chart.facts.push(fact(
                &format!("western.{name}.position"),
                &format!("western.{name}.position"),
                ChartFactType::Angle,
                None,
                FactStatus::Unknown,
                Some("degree"),
                Some("birth_time_unavailable"),
            ));
        }
        chart.uncertainties.push(
            "Birth time is unknown; planetary positions other than a date-stable Sun sign, natal axes, and houses are not calculated."
                .into(),
        );
    }
    record_nonexact_time_uncertainty(&mut chart, input);
    Ok(chart)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Pillar {
    stem: usize,
    branch: usize,
}

impl Pillar {
    fn value(&self, day_master: Option<usize>) -> Value {
        json!({
            "stem":STEMS[self.stem],
            "stem_index":self.stem,
            "stem_element":ELEMENTS[self.stem / 2],
            "yin_yang":if self.stem % 2 == 0 {"yang"} else {"yin"},
            "branch":BRANCHES[self.branch],
            "branch_index":self.branch,
            "branch_element":BRANCH_ELEMENTS[self.branch],
            "branch_yin_yang":if self.branch % 2 == 0 {"yang"} else {"yin"},
            "ten_god":day_master.map(|master| ten_god(master, self.stem)),
            "hidden_stems":hidden_stems(self.branch).iter().map(|i| json!({
                "stem":STEMS[*i],
                "element":ELEMENTS[*i / 2],
                "yin_yang":if i % 2 == 0 {"yang"} else {"yin"},
                "ten_god":day_master.map(|master| ten_god(master, *i))
            })).collect::<Vec<_>>()
        })
    }
}

fn hidden_stems(branch: usize) -> &'static [usize] {
    const HIDDEN: [&[usize]; 12] = [
        &[9],
        &[5, 9, 7],
        &[0, 2, 4],
        &[1],
        &[4, 1, 9],
        &[2, 4, 6],
        &[3, 5],
        &[5, 3, 1],
        &[6, 8, 4],
        &[7],
        &[4, 7, 3],
        &[8, 0],
    ];
    HIDDEN[branch]
}

fn ten_god(day_master: usize, target: usize) -> Value {
    let day_element = day_master / 2;
    let target_element = target / 2;
    let same_polarity = day_master % 2 == target % 2;
    let (english, chinese) = if target_element == day_element {
        if same_polarity {
            ("peer", "比肩")
        } else {
            ("rob_wealth", "劫财")
        }
    } else if target_element == (day_element + 1) % 5 {
        if same_polarity {
            ("eating_god", "食神")
        } else {
            ("hurting_officer", "伤官")
        }
    } else if target_element == (day_element + 2) % 5 {
        if same_polarity {
            ("indirect_wealth", "偏财")
        } else {
            ("direct_wealth", "正财")
        }
    } else if target_element == (day_element + 3) % 5 {
        if same_polarity {
            ("seven_killings", "七杀")
        } else {
            ("direct_officer", "正官")
        }
    } else if same_polarity {
        ("indirect_resource", "偏印")
    } else {
        ("direct_resource", "正印")
    };
    json!({"en":english,"zh":chinese})
}

fn sexagenary(index: i64) -> Pillar {
    let index = index.rem_euclid(60) as usize;
    Pillar {
        stem: index % 10,
        branch: index % 12,
    }
}

fn jia_zi_day_index(date: NaiveDate) -> i64 {
    let a = (14 - date.month() as i64) / 12;
    let y = date.year() as i64 + 4800 - a;
    let m = date.month() as i64 + 12 * a - 3;
    let jdn = date.day() as i64 + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045;
    (jdn + 49).rem_euclid(60)
}

fn year_pillar(date: NaiveDate, instant: DateTime<Utc>) -> Result<Pillar, String> {
    let li_chun = solar_longitude_event(date.year(), 315.0)?;
    let pillar_year = if instant < li_chun {
        date.year() - 1
    } else {
        date.year()
    };
    Ok(sexagenary((pillar_year - 1984) as i64))
}

fn month_pillar(longitude: f64, year: &Pillar) -> Pillar {
    let sector = (((longitude + 45.0).rem_euclid(360.0)) / 30.0).floor() as usize % 12;
    let month_offset = sector;
    let branch = (2 + month_offset) % 12;
    let tiger_stem = ((year.stem % 5) * 2 + 2) % 10;
    Pillar {
        stem: (tiger_stem + month_offset) % 10,
        branch,
    }
}

fn bazi_chart(
    birth: &ResolvedBirth,
    input: &BirthRecordInput,
    owner_ref: &str,
    revision: u32,
) -> Result<ChartRevision, String> {
    let mut chart = chart_base(
        birth,
        input,
        owner_ref,
        revision,
        "bazi.four-pillars",
        "solar-terms.local-midnight",
        BAZI_CALCULATION_VERSION,
    );
    let (start, end) = local_day_utc_range(birth.date, birth.timezone)?;
    let day = sexagenary(jia_zi_day_index(birth.date));
    let ten_god_day_master = (birth.precision != "unknown").then_some(day.stem);
    let (year_value, year_status, year_reason) = if let Some(instant) = birth.instant {
        (
            year_pillar(birth.date, instant)?.value(ten_god_day_master),
            FactStatus::Computed,
            None,
        )
    } else {
        let start_year = year_pillar(birth.date, start)?;
        let end_year = year_pillar(birth.date, end - Duration::seconds(1))?;
        if start_year == end_year {
            (
                start_year.value(ten_god_day_master),
                FactStatus::Computed,
                None,
            )
        } else {
            (
                json!({"possible":[start_year.value(ten_god_day_master),end_year.value(ten_god_day_master)]}),
                FactStatus::Ambiguous,
                Some("local_day_crosses_li_chun"),
            )
        }
    };
    chart.facts.push(fact(
        "bazi.year_pillar",
        "bazi.year_pillar",
        ChartFactType::Object,
        Some(year_value.clone()),
        year_status,
        None,
        year_reason,
    ));
    chart.derived.push(derived(
        "bazi.year_pillar.derived",
        "bazi.year_pillar",
        ChartFactType::Object,
        Some(year_value),
        year_status,
        vec![
            "birth_record.birth_date".into(),
            "birth_record.timezone".into(),
        ],
        "bazi.year_boundary.li_chun.v1",
        None,
    ));

    let (month_value, month_status, month_reason) = if let Some(instant) = birth.instant {
        let year = year_pillar(birth.date, instant)?;
        (
            month_pillar(sun_longitude(instant)?, &year).value(ten_god_day_master),
            FactStatus::Computed,
            None,
        )
    } else {
        let start_year = year_pillar(birth.date, start)?;
        let end_year = year_pillar(birth.date, end - Duration::seconds(1))?;
        let start_month = month_pillar(sun_longitude(start)?, &start_year);
        let end_month = month_pillar(sun_longitude(end - Duration::seconds(1))?, &end_year);
        if start_month == end_month {
            (
                start_month.value(ten_god_day_master),
                FactStatus::Computed,
                None,
            )
        } else {
            (
                json!({"possible":[start_month.value(ten_god_day_master),end_month.value(ten_god_day_master)]}),
                FactStatus::Ambiguous,
                Some("local_day_crosses_solar_month_boundary"),
            )
        }
    };
    chart.facts.push(fact(
        "bazi.month_pillar",
        "bazi.month_pillar",
        ChartFactType::Object,
        Some(month_value.clone()),
        month_status,
        None,
        month_reason,
    ));
    chart.derived.push(derived(
        "bazi.month_pillar.derived",
        "bazi.month_pillar",
        ChartFactType::Object,
        Some(month_value),
        month_status,
        vec![
            "birth_record.birth_date".into(),
            "birth_record.timezone".into(),
        ],
        "bazi.month_boundary.solar_jie.v1",
        None,
    ));

    let day_value = if birth.precision == "unknown" {
        let alternate = sexagenary(jia_zi_day_index(birth.date + Duration::days(1)));
        json!({"selected_convention":"local_midnight","pillar":day.value(Some(day.stem)),"possible_under_23h_zi_rollover":alternate.value(Some(alternate.stem))})
    } else {
        day.value(Some(day.stem))
    };
    let day_status = if birth.precision == "unknown" {
        FactStatus::Ambiguous
    } else {
        FactStatus::Computed
    };
    chart.facts.push(fact(
        "bazi.day_pillar",
        "bazi.day_pillar",
        ChartFactType::Object,
        Some(day_value.clone()),
        day_status,
        None,
        if day_status == FactStatus::Ambiguous {
            Some("unknown_time_prevents_resolving_alternate_zi_hour_day_rollover")
        } else {
            None
        },
    ));
    chart.derived.push(derived(
        "bazi.day_pillar.derived",
        "bazi.day_pillar",
        ChartFactType::Object,
        Some(day_value),
        day_status,
        vec!["birth_record.birth_date".into()],
        "bazi.sexagenary_day.jdn.v1",
        None,
    ));

    if let Some(time) = birth.local_time {
        let hour_branch = ((time.hour() + 1) / 2 % 12) as usize;
        let hour_stem = ((day.stem % 5) * 2 + hour_branch) % 10;
        let hour = Pillar {
            stem: hour_stem,
            branch: hour_branch,
        };
        chart.facts.push(fact(
            "bazi.hour_pillar",
            "bazi.hour_pillar",
            ChartFactType::Object,
            Some(hour.value(Some(day.stem))),
            FactStatus::Computed,
            None,
            None,
        ));
        chart.derived.push(derived(
            "bazi.hour_pillar.derived",
            "bazi.hour_pillar",
            ChartFactType::Object,
            Some(hour.value(Some(day.stem))),
            FactStatus::Computed,
            vec![
                "bazi.day_pillar".into(),
                "birth_record.birth_time_local".into(),
            ],
            "bazi.hour_stem_branch.local_civil.v1",
            None,
        ));
        if time.hour() >= 23 {
            chart.uncertainties.push(
                "The selected local-midnight day rollover differs from schools that advance the day at 23:00 (Zi hour)."
                    .into(),
            );
        }
    } else {
        chart.facts.push(fact(
            "bazi.hour_pillar",
            "bazi.hour_pillar",
            ChartFactType::Text,
            None,
            FactStatus::Unknown,
            None,
            Some("birth_time_unavailable"),
        ));
        chart.derived.push(derived(
            "bazi.hour_pillar.derived",
            "bazi.hour_pillar",
            ChartFactType::Text,
            None,
            FactStatus::Unknown,
            vec!["birth_record.birth_time_local".into()],
            "bazi.hour_stem_branch.local_civil.v1",
            Some("birth_time_unavailable"),
        ));
        chart.uncertainties.push(
            "Birth time is unknown: the hour pillar is omitted, and the day pillar is marked ambiguous because an alternate 23:00 Zi-hour rollover cannot be ruled out."
                .into(),
        );
    }
    chart.uncertainties.push(
        "Useful/favorable elements and relationship interpretations are school-dependent and are not inferred by this calculation version."
            .into(),
    );
    if birth.precision == "unknown" {
        chart.uncertainties.push(
            "Ten Gods are omitted from year/month stem details because the Day Master changes under the unresolved 23:00 Zi-hour rollover."
                .into(),
        );
    }
    record_nonexact_time_uncertainty(&mut chart, input);
    Ok(chart)
}

fn record_nonexact_time_uncertainty(chart: &mut ChartRevision, input: &BirthRecordInput) {
    if input.birth_time_precision == "approximate" {
        chart.uncertainties.push(
            "The saved birth time is approximate and was not used for time-dependent chart facts."
                .into(),
        );
    }
}

fn local_day_utc_range(
    date: NaiveDate,
    timezone: Tz,
) -> Result<(DateTime<Utc>, DateTime<Utc>), String> {
    fn first_instant(date: NaiveDate, timezone: Tz) -> Result<DateTime<Utc>, String> {
        for minute in 0..=24 * 60 {
            let local = date
                .and_hms_opt(0, 0, 0)
                .ok_or_else(|| "invalid local date".to_owned())?
                + Duration::minutes(minute);
            match timezone.from_local_datetime(&local) {
                LocalResult::Single(value) => return Ok(value.with_timezone(&Utc)),
                LocalResult::Ambiguous(first, second) => {
                    return Ok(first.min(second).with_timezone(&Utc))
                }
                LocalResult::None => continue,
            }
        }
        Err("Could not resolve the start of the local civil day in this timezone".into())
    }
    let next_day = date
        .succ_opt()
        .ok_or_else(|| "birth date is outside the supported range".to_owned())?;
    let start = first_instant(date, timezone)?;
    let end = first_instant(next_day, timezone)?;
    if start >= end {
        return Err("This civil date was skipped entirely by the IANA timezone rules".into());
    }
    Ok((start, end))
}

fn astro_time(instant: DateTime<Utc>) -> astronomy_engine_bindings::astro_time_t {
    unsafe {
        Astronomy_MakeTime(
            instant.year(),
            instant.month() as i32,
            instant.day() as i32,
            instant.hour() as i32,
            instant.minute() as i32,
            instant.second() as f64 + f64::from(instant.nanosecond()) / 1_000_000_000.0,
        )
    }
}

fn sun_longitude(instant: DateTime<Utc>) -> Result<f64, String> {
    let position = unsafe { Astronomy_SunPosition(astro_time(instant)) };
    if position.elon.is_finite() {
        Ok(position.elon.rem_euclid(360.0))
    } else {
        Err("The local ephemeris could not calculate the Sun position".into())
    }
}

fn body_longitude(body: i32, instant: DateTime<Utc>) -> Result<f64, String> {
    let mut time = astro_time(instant);
    let vector = unsafe { Astronomy_GeoVector(body, time, astro_aberration_t_ABERRATION) };
    let equatorial_rotation = unsafe { Astronomy_Rotation_EQJ_EQD(&mut time) };
    let ecliptic_rotation = unsafe { Astronomy_Rotation_EQD_ECL(&mut time) };
    let equator_of_date = unsafe { Astronomy_RotateVector(equatorial_rotation, vector) };
    let ecliptic_of_date = unsafe { Astronomy_RotateVector(ecliptic_rotation, equator_of_date) };
    let longitude = ecliptic_of_date
        .y
        .atan2(ecliptic_of_date.x)
        .to_degrees()
        .rem_euclid(360.0);
    if longitude.is_finite() {
        Ok(longitude)
    } else {
        Err("The local ephemeris could not calculate a geocentric planet position".into())
    }
}

fn solar_longitude_event(year: i32, target: f64) -> Result<DateTime<Utc>, String> {
    let start_date =
        NaiveDate::from_ymd_opt(year, 1, 1).ok_or_else(|| "invalid solar-term year".to_owned())?;
    let mut left = Utc.from_utc_datetime(
        &start_date
            .and_hms_opt(0, 0, 0)
            .ok_or_else(|| "invalid solar-term start date".to_owned())?,
    );
    let mut left_longitude = sun_longitude(left)?;
    for day in 1..=90 {
        let right = left + Duration::days(1);
        let right_longitude = sun_longitude(right)?;
        let advance = (right_longitude - left_longitude).rem_euclid(360.0);
        let distance = (target - left_longitude).rem_euclid(360.0);
        if distance <= advance {
            let mut low = left;
            let mut high = right;
            for _ in 0..36 {
                let mid = low + (high - low) / 2;
                let mid_longitude = sun_longitude(mid)?;
                let from_left = (mid_longitude - left_longitude).rem_euclid(360.0);
                if from_left < distance {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            return Ok(high);
        }
        left = right;
        left_longitude = right_longitude;
        if day == 90 {
            break;
        }
    }
    Err("Could not locate the Li Chun solar-longitude boundary".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(date: &str, time: Option<&str>, timezone: &str) -> BirthRecordInput {
        BirthRecordInput {
            birth_date: date.into(),
            birth_time: time.map(str::to_owned),
            timezone: timezone.into(),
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
                id: "test-place".into(),
                city: "Test City".into(),
                country: "Test Country".into(),
                latitude: 0.0,
                longitude: 0.0,
            },
            astrology_consent: true,
            birth_chart_matching_consent: false,
        }
    }

    #[test]
    fn tropical_sun_fixture_uses_ephemeris_not_profile_sign_fallback() {
        let input = input("2000-01-01", Some("12:00"), "UTC");
        let charts = generate(&input, "owner", 1, 1).unwrap();
        let sun = charts
            .western
            .facts
            .iter()
            .find(|f| f.key == "western.sun.position")
            .unwrap();
        let longitude = sun.value.as_ref().unwrap().as_f64().unwrap();
        assert!((longitude - 280.0).abs() < 3.0, "longitude={longitude}");
        assert_eq!(
            charts
                .western
                .derived
                .iter()
                .find(|f| f.key == "western.sun.sign")
                .unwrap()
                .value,
            Some(json!("capricorn"))
        );
    }

    #[test]
    fn revisions_keep_auditable_system_school_and_consent_metadata_separate() {
        let mut birth = input("2000-01-01", Some("12:00"), "UTC");
        birth.birth_chart_matching_consent = true;
        let charts = generate(&birth, "owner", 3, 5).unwrap();
        let western = serde_json::to_value(charts.western).unwrap();
        let bazi = serde_json::to_value(charts.bazi).unwrap();
        assert_eq!(western["schema_version"], CHART_SCHEMA_VERSION);
        assert_eq!(western["system"], "western.natal");
        assert_eq!(bazi["system"], "bazi.four-pillars");
        assert_eq!(western["revision"], 3);
        assert_eq!(bazi["revision"], 5);
        assert!(western["source"]["timezone"].as_str().is_some());
        assert_eq!(western["context"]["time_precision"], "minute");
        assert!(western["context"]["conventions"].is_object());
        assert_eq!(western["review"]["status"], "pending");
        assert_eq!(western["consent"]["use_for_matching"], true);
        assert_eq!(western["consent"]["allow_external_vision"], false);
        assert!(bazi["facts"][0]["id"].as_str().is_some());
        assert!(bazi["derived"][0]["rule_id"].as_str().is_some());
    }

    #[test]
    fn date_only_does_not_invent_time_or_axes_and_keeps_possible_sun_signs() {
        let charts = generate(
            &input("2000-03-20", None, "America/New_York"),
            "owner",
            1,
            1,
        )
        .unwrap();
        assert_eq!(charts.western.context["time_precision"], "unknown");
        assert!(!charts
            .western
            .facts
            .iter()
            .any(|f| f.key == "western.ascendant.position"));
        assert!(charts
            .western
            .facts
            .iter()
            .any(|f| f.key == "western.moon.position" && f.status == FactStatus::Unknown));
        assert!(charts
            .western
            .uncertainties
            .iter()
            .any(|u| u.contains("unknown")));
        let sun = charts
            .western
            .derived
            .iter()
            .find(|f| f.key == "western.sun.sign")
            .unwrap();
        assert!(sun.value.as_ref().unwrap().is_object() || sun.value.as_ref().unwrap().is_string());
    }

    #[test]
    fn bazi_year_uses_li_chun_not_january_first_or_lunar_new_year() {
        let before = generate(
            &input("2024-01-25", Some("12:00"), "Asia/Bangkok"),
            "owner",
            1,
            1,
        )
        .unwrap();
        let after = generate(
            &input("2024-02-10", Some("12:00"), "Asia/Bangkok"),
            "owner",
            1,
            1,
        )
        .unwrap();
        let before_year = &before
            .bazi
            .facts
            .iter()
            .find(|f| f.key == "bazi.year_pillar")
            .unwrap()
            .value;
        let after_year = &after
            .bazi
            .facts
            .iter()
            .find(|f| f.key == "bazi.year_pillar")
            .unwrap()
            .value;
        assert_eq!(before_year.as_ref().unwrap()["stem"], "癸");
        assert_eq!(before_year.as_ref().unwrap()["branch"], "卯");
        assert_eq!(after_year.as_ref().unwrap()["stem"], "甲");
        assert_eq!(after_year.as_ref().unwrap()["branch"], "辰");
    }

    #[test]
    fn known_time_resolves_year_and_month_on_li_chun_boundary_day() {
        let timezone: Tz = "Asia/Bangkok".parse().unwrap();
        let event = solar_longitude_event(2024, 315.0).unwrap();
        let before_local = (event - Duration::seconds(1)).with_timezone(&timezone);
        let after_local = (event + Duration::seconds(1)).with_timezone(&timezone);
        let before = input(
            &before_local.date_naive().to_string(),
            Some(&before_local.time().format("%H:%M:%S").to_string()),
            "Asia/Bangkok",
        );
        let after = input(
            &after_local.date_naive().to_string(),
            Some(&after_local.time().format("%H:%M:%S").to_string()),
            "Asia/Bangkok",
        );
        let before_chart = generate(&before, "owner", 1, 1).unwrap().bazi;
        let after_chart = generate(&after, "owner", 1, 1).unwrap().bazi;
        let before_year = before_chart
            .facts
            .iter()
            .find(|f| f.key == "bazi.year_pillar")
            .unwrap();
        let after_year = after_chart
            .facts
            .iter()
            .find(|f| f.key == "bazi.year_pillar")
            .unwrap();
        let before_month = before_chart
            .facts
            .iter()
            .find(|f| f.key == "bazi.month_pillar")
            .unwrap();
        let after_month = after_chart
            .facts
            .iter()
            .find(|f| f.key == "bazi.month_pillar")
            .unwrap();
        assert_eq!(before_year.status, FactStatus::Computed);
        assert_eq!(before_year.value.as_ref().unwrap()["branch"], "卯");
        assert_eq!(after_year.value.as_ref().unwrap()["branch"], "辰");
        assert_eq!(before_month.value.as_ref().unwrap()["branch"], "丑");
        assert_eq!(after_month.value.as_ref().unwrap()["branch"], "寅");
    }

    #[test]
    fn known_time_marks_the_selected_midnight_rollover_at_zi_hour() {
        let before = generate(&input("2000-01-07", Some("22:59"), "UTC"), "owner", 1, 1).unwrap();
        let zi = generate(&input("2000-01-07", Some("23:00"), "UTC"), "owner", 1, 1).unwrap();
        let before_hour = before
            .bazi
            .facts
            .iter()
            .find(|f| f.key == "bazi.hour_pillar")
            .unwrap();
        let zi_hour = zi
            .bazi
            .facts
            .iter()
            .find(|f| f.key == "bazi.hour_pillar")
            .unwrap();
        assert_eq!(before_hour.value.as_ref().unwrap()["branch"], "亥");
        assert_eq!(zi_hour.value.as_ref().unwrap()["branch"], "子");
        assert!(zi
            .bazi
            .uncertainties
            .iter()
            .any(|value| value.contains("23:00")));
    }

    #[test]
    fn day_reference_and_unknown_hour_are_explicitly_uncertain() {
        assert_eq!(
            jia_zi_day_index(NaiveDate::from_ymd_opt(2000, 1, 7).unwrap()),
            0
        );
        let charts = generate(&input("2000-01-07", None, "UTC"), "owner", 1, 1).unwrap();
        let day = charts
            .bazi
            .facts
            .iter()
            .find(|f| f.key == "bazi.day_pillar")
            .unwrap();
        assert_eq!(day.status, FactStatus::Ambiguous);
        let year = charts
            .bazi
            .facts
            .iter()
            .find(|f| f.key == "bazi.year_pillar")
            .unwrap();
        assert_eq!(year.value.as_ref().unwrap()["ten_god"], Value::Null);
        let hour = charts
            .bazi
            .facts
            .iter()
            .find(|f| f.key == "bazi.hour_pillar")
            .unwrap();
        assert_eq!(hour.status, FactStatus::Unknown);
    }

    #[test]
    fn pillar_facts_include_hidden_stems_elements_and_ten_gods() {
        let chou = Pillar { stem: 0, branch: 1 }.value(Some(0));
        assert_eq!(chou["branch_element"], "earth");
        assert_eq!(chou["hidden_stems"][0]["stem"], "己");
        assert_eq!(chou["hidden_stems"][0]["ten_god"]["en"], "direct_wealth");
        assert_eq!(chou["ten_god"]["zh"], "比肩");
        assert_eq!(
            Pillar { stem: 0, branch: 1 }.value(None)["ten_god"],
            Value::Null
        );
    }

    #[test]
    fn daylight_saving_gap_is_rejected_and_fold_requires_an_offset() {
        assert!(resolve_input(&input("2024-03-10", Some("02:30"), "America/New_York")).is_err());
        let fold = input("2024-11-03", Some("01:30"), "America/New_York");
        assert!(resolve_input(&fold).unwrap_err().contains("occurs twice"));
        let mut selected = fold;
        selected.utc_offset_seconds = Some(-300 * 60);
        assert!(resolve_input(&selected).is_ok());
    }

    #[test]
    fn leap_day_is_valid_and_bad_iana_zones_are_rejected() {
        assert!(resolve_input(&input("2000-02-29", None, "Asia/Bangkok")).is_ok());
        assert!(resolve_input(&input("2001-02-29", None, "Asia/Bangkok")).is_err());
        assert!(resolve_input(&input("2000-02-29", None, "Mars/Olympus")).is_err());
    }

    #[test]
    fn future_birth_dates_are_rejected() {
        let future_date = (Utc::now().date_naive() + Duration::days(1)).to_string();
        assert!(resolve_input(&input(&future_date, None, "Asia/Bangkok")).is_err());
    }

    #[test]
    fn skipped_local_dates_and_impossible_offsets_are_rejected() {
        assert!(local_day_utc_range(
            NaiveDate::from_ymd_opt(2011, 12, 30).unwrap(),
            "Pacific/Apia".parse().unwrap(),
        )
        .is_err());
        let mut bad_offset = input("2024-01-01", Some("12:00"), "Asia/Bangkok");
        bad_offset.utc_offset_seconds = Some(i32::MAX);
        assert!(resolve_input(&bad_offset).is_err());
    }
}
