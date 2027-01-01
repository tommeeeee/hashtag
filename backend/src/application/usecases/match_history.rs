use crate::{
    application::{
        services::persona::PersonaServices,
        services::support::{retry_matching_invalidation, user},
    },
    domain::{
        error::{AppError, ErrorKind},
        match_history::MatchImpression,
    },
};
use chrono::{DateTime, Datelike, Duration, TimeZone, Utc};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language {
    En,
    Th,
}

impl Language {
    fn parse(value: Option<&str>) -> Result<Self, AppError> {
        match value.unwrap_or("en").trim().to_ascii_lowercase().as_str() {
            "en" => Ok(Self::En),
            "th" => Ok(Self::Th),
            _ => Err(AppError(
                ErrorKind::Invalid,
                "Only lang=en or lang=th is supported".into(),
            )),
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Th => "th",
        }
    }
}

#[tracing::instrument(
    skip(service, token),
    fields(user_id = tracing::field::Empty, lang = lang.unwrap_or("en"), limit)
)]
pub async fn history(
    service: &PersonaServices,
    token: Option<&str>,
    lang: Option<&str>,
    limit: Option<usize>,
) -> Result<Value, AppError> {
    let language = Language::parse(lang)?;
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    retry_matching_invalidation(
        service.repository.as_ref(),
        service.query_cache.as_deref(),
        Some(service.history.as_ref()),
        &uid,
    )
    .await?;
    let limit = limit.unwrap_or(50).clamp(1, 100);
    let impressions = service.history.list_latest(&uid, limit).await?;
    let items = impressions
        .into_iter()
        .map(|impression| {
            let mut item = impression.snapshot;
            // Legacy snapshots may predate redaction; strip private reverse preferences on
            // read so history never exposes the other user's desired values or evidence.
            crate::domain::persona::redact_private_preferences(&mut item);
            crate::domain::persona::redact_private_chart(&mut item);
            if let Some(object) = item.as_object_mut() {
                object.remove("privacy_version");
            }
            item["id"] = json!(impression.id);
            item["search_id"] = json!(impression.search_id);
            item["candidate_id"] = json!(impression.candidate_id);
            item["matched_at"] = json!(impression.matched_at);
            item["interest_required"] = json!(false);
            item
        })
        .collect::<Vec<_>>();
    let (title, empty_text, note) = match language {
        Language::En => (
            "Match history",
            "No matches yet. Your candidate list will be saved here for review.",
            "Candidates are saved whenever they appear; sending interest is not required.",
        ),
        Language::Th => (
            "ประวัติการ match",
            "ยังไม่มีการ match รายชื่อคนที่พบจะถูกบันทึกไว้ที่นี่เพื่อให้คุณกลับมาดูภายหลัง",
            "ระบบบันทึกรายชื่อทุกครั้งที่แสดงผล โดยไม่จำเป็นต้องกดสนใจ",
        ),
    };
    Ok(json!({
        "language": language.code(),
        "title": title,
        "empty_text": empty_text,
        "note": note,
        "count": items.len(),
        "items": items,
    }))
}

#[tracing::instrument(
    skip(service, token),
    fields(user_id = tracing::field::Empty, lang = lang.unwrap_or("en"))
)]
pub async fn insights(
    service: &PersonaServices,
    token: Option<&str>,
    lang: Option<&str>,
) -> Result<Value, AppError> {
    let language = Language::parse(lang)?;
    let uid = user(service.repository.as_ref(), token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    retry_matching_invalidation(
        service.repository.as_ref(),
        service.query_cache.as_deref(),
        Some(service.history.as_ref()),
        &uid,
    )
    .await?;
    let now = Utc::now();
    let (week_start, week_end) = utc_week(now);
    let impressions = service
        .history
        .list_between(&uid, week_start, week_end)
        .await?;
    Ok(weekly_insights(language, &impressions, now))
}

fn utc_week(now: DateTime<Utc>) -> (DateTime<Utc>, DateTime<Utc>) {
    let monday = now.date_naive() - Duration::days(i64::from(now.weekday().num_days_from_monday()));
    let start = Utc.from_utc_datetime(
        &monday
            .and_hms_opt(0, 0, 0)
            .expect("midnight is a valid time"),
    );
    (start, start + Duration::weeks(1))
}

fn weekly_insights(
    language: Language,
    impressions: &[MatchImpression],
    now: DateTime<Utc>,
) -> Value {
    let (week_start, week_end) = utc_week(now);
    let people = impressions
        .iter()
        .map(|impression| impression.candidate_id.as_str())
        .collect::<HashSet<_>>()
        .len();
    let mut groups: HashMap<(String, String, String), (String, HashSet<String>)> = HashMap::new();
    for impression in impressions {
        let mut snapshot = impression.snapshot.clone();
        crate::domain::persona::redact_private_preferences(&mut snapshot);
        crate::domain::persona::redact_private_chart(&mut snapshot);
        let Some(shared) = snapshot["shared_attributes"].as_array() else {
            continue;
        };
        for attribute in shared {
            let (Some(kind), Some(name), Some(value)) = (
                attribute["kind"].as_str(),
                attribute["attribute"].as_str(),
                attribute["value"].as_str(),
            ) else {
                continue;
            };
            let key = (
                kind.to_owned(),
                name.to_owned(),
                value.trim().to_lowercase(),
            );
            let entry = groups
                .entry(key)
                .or_insert_with(|| (value.trim().to_owned(), HashSet::new()));
            entry.1.insert(impression.candidate_id.clone());
        }
    }
    let mut ranked = groups
        .into_iter()
        .map(|((kind, attribute, _), (value, candidates))| {
            let count = candidates.len();
            let title = localized_kind(language, &kind);
            let text = match language {
                Language::En => format!(
                    "{} matched {} also share {}.",
                    count,
                    if count == 1 { "person" } else { "people" },
                    value
                ),
                Language::Th => format!("มีคนที่ match กับคุณ {} คนที่มี {} เหมือนกัน", count, value),
            };
            json!({
                "kind": kind,
                "attribute": attribute,
                "value": value,
                "people": count,
                "title": title,
                "text": text,
            })
        })
        .collect::<Vec<_>>();
    ranked.sort_by(|a, b| {
        b["people"]
            .as_u64()
            .unwrap_or(0)
            .cmp(&a["people"].as_u64().unwrap_or(0))
            .then_with(|| {
                a["kind"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["kind"].as_str().unwrap_or(""))
            })
            .then_with(|| {
                a["value"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["value"].as_str().unwrap_or(""))
            })
    });
    let headline = match language {
        Language::En => format!("You matched with {people} people this week!"),
        Language::Th => format!("สัปดาห์นี้คุณ match ไปแล้ว {people} คน!"),
    };
    let summary = match language {
        Language::En => format!(
            "Based on {} match impressions; repeated appearances count once per person.",
            impressions.len()
        ),
        Language::Th => format!(
            "จากการแสดงผลการ match {} ครั้ง โดยนับคนที่ปรากฏซ้ำเพียงคนละครั้ง",
            impressions.len()
        ),
    };
    let (title, empty_text, note) = match language {
        Language::En => (
            "Your weekly match insights",
            "Your weekly shared interests and other overlaps will appear here.",
            "These insights come from your candidate history; sending interest is not required.",
        ),
        Language::Th => (
            "สรุปการ match ประจำสัปดาห์ของคุณ",
            "ความสนใจและสิ่งที่คุณมีร่วมกับคนที่ match ในสัปดาห์นี้จะแสดงที่นี่",
            "ข้อมูลนี้มาจากประวัติรายชื่อที่คุณพบ โดยไม่จำเป็นต้องกดสนใจ",
        ),
    };
    json!({
        "language": language.code(),
        "period": "week",
        "week_start": week_start,
        "week_end": week_end,
        "timezone": "UTC",
        "title": title,
        "headline": headline,
        "summary": summary,
        "empty_text": empty_text,
        "note": note,
        "matched_people": people,
        "impression_count": impressions.len(),
        "interest_required": false,
        "insights": ranked,
    })
}

fn localized_kind(language: Language, kind: &str) -> &'static str {
    match (language, kind) {
        (Language::En, "education") => "Same education",
        (Language::Th, "education") => "การศึกษาเดียวกัน",
        (Language::En, "occupation") => "Same occupation",
        (Language::Th, "occupation") => "อาชีพเดียวกัน",
        (Language::En, "country") => "Same country",
        (Language::Th, "country") => "ประเทศเดียวกัน",
        (Language::En, "mbti") => "Same MBTI",
        (Language::Th, "mbti") => "MBTI เดียวกัน",
        (Language::En, "trait") => "Shared trait",
        (Language::Th, "trait") => "คุณลักษณะร่วมกัน",
        (Language::En, _) => "Shared interest",
        (Language::Th, _) => "ความสนใจร่วมกัน",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn impression(candidate: &str, shared: Value) -> MatchImpression {
        MatchImpression::new(
            "viewer",
            candidate,
            Uuid::new_v4(),
            json!({
                "tier": "primary",
                "privacy_version": 1,
                "match_percent": 90.0,
                "shared_attributes": shared,
            }),
            Utc.with_ymd_and_hms(2026, 11, 6, 12, 0, 0).unwrap(),
        )
    }

    #[test]
    fn supports_only_thai_and_english() {
        assert_eq!(Language::parse(None).unwrap(), Language::En);
        assert_eq!(Language::parse(Some("th")).unwrap(), Language::Th);
        assert_eq!(Language::parse(Some("EN")).unwrap(), Language::En);
        for language in ["ja", "fr", "zh", ""] {
            assert_eq!(
                Language::parse(Some(language)).unwrap_err().0,
                ErrorKind::Invalid
            );
        }
    }

    #[test]
    fn weekly_counts_distinct_people_and_all_impressions() {
        let coffee = json!([{"kind":"interest","attribute":"hobby","value":"Coffee"}]);
        let education = json!([{"kind":"education","attribute":"education","value":"Chulalongkorn University"}]);
        let impressions = vec![
            impression("a", coffee.clone()),
            impression("a", coffee.clone()),
            impression("b", coffee),
            impression("b", education),
        ];
        let result = weekly_insights(
            Language::En,
            &impressions,
            Utc.with_ymd_and_hms(2026, 11, 6, 12, 0, 0).unwrap(),
        );
        assert_eq!(result["matched_people"], 2);
        assert_eq!(result["impression_count"], 4);
        assert_eq!(result["headline"], "You matched with 2 people this week!");
        assert_eq!(result["insights"][0]["value"], "Coffee");
        assert_eq!(result["insights"][0]["people"], 2);
        assert_eq!(result["week_start"], "2026-11-02T00:00:00Z");
        assert_eq!(result["week_end"], "2026-11-09T00:00:00Z");
    }

    #[test]
    fn thai_summary_is_localized() {
        let result = weekly_insights(
            Language::Th,
            &[impression(
                "a",
                json!([{"kind":"interest","attribute":"hobby","value":"Coffee"}]),
            )],
            Utc.with_ymd_and_hms(2026, 11, 6, 12, 0, 0).unwrap(),
        );
        assert_eq!(result["language"], "th");
        assert_eq!(result["headline"], "สัปดาห์นี้คุณ match ไปแล้ว 1 คน!");
        assert_eq!(result["insights"][0]["title"], "ความสนใจร่วมกัน");
    }
}
