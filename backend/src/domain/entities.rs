use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Primary user identity authenticated via phone number.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct User {
    pub id: Uuid,
    pub phone: String,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime<Utc>>,
}

impl User {
    pub fn new(phone: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            phone: phone.into(),
            created_at: Utc::now(),
            updated_at: None,
        }
    }

    pub fn with_id(id: Uuid, phone: impl Into<String>) -> Self {
        Self {
            id,
            phone: phone.into(),
            created_at: Utc::now(),
            updated_at: None,
        }
    }
}

/// OTP request payload with phone and timestamp.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PhoneOtpRequest {
    pub phone: String,
    pub requested_at: DateTime<Utc>,
}

impl PhoneOtpRequest {
    pub fn new(phone: impl Into<String>) -> Self {
        Self {
            phone: phone.into(),
            requested_at: Utc::now(),
        }
    }
}

/// OTP verification payload with phone and 6-digit code.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PhoneOtpVerify {
    pub phone: String,
    pub code: String,
}

impl PhoneOtpVerify {
    pub fn new(phone: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            phone: phone.into(),
            code: code.into(),
        }
    }
}

/// In-app notification item with read tracking.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct NotificationItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub body: String,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl NotificationItem {
    pub fn new(user_id: Uuid, title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            title: title.into(),
            body: body.into(),
            read_at: None,
            created_at: Utc::now(),
        }
    }

    pub fn with_id(
        id: Uuid,
        user_id: Uuid,
        title: impl Into<String>,
        body: impl Into<String>,
    ) -> Self {
        Self {
            id,
            user_id,
            title: title.into(),
            body: body.into(),
            read_at: None,
            created_at: Utc::now(),
        }
    }

    pub fn is_read(&self) -> bool {
        self.read_at.is_some()
    }

    pub fn mark_read(&mut self) {
        if self.read_at.is_none() {
            self.read_at = Some(Utc::now());
        }
    }

    pub fn mark_read_at(&mut self, time: DateTime<Utc>) {
        self.read_at = Some(time);
    }
}

/// Transactional outbox event persisted for reliable Kafka domain event relay.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct OutboxEvent {
    pub id: Uuid,
    pub aggregate_type: String,
    pub aggregate_id: Uuid,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub processed_at: Option<DateTime<Utc>>,
}

impl OutboxEvent {
    pub fn new(
        aggregate_type: impl Into<String>,
        aggregate_id: Uuid,
        event_type: impl Into<String>,
        payload: serde_json::Value,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            aggregate_type: aggregate_type.into(),
            aggregate_id,
            event_type: event_type.into(),
            payload,
            created_at: Utc::now(),
            processed_at: None,
        }
    }

    pub fn with_id(
        id: Uuid,
        aggregate_type: impl Into<String>,
        aggregate_id: Uuid,
        event_type: impl Into<String>,
        payload: serde_json::Value,
    ) -> Self {
        Self {
            id,
            aggregate_type: aggregate_type.into(),
            aggregate_id,
            event_type: event_type.into(),
            payload,
            created_at: Utc::now(),
            processed_at: None,
        }
    }

    pub fn is_processed(&self) -> bool {
        self.processed_at.is_some()
    }

    pub fn mark_processed(&mut self) {
        if self.processed_at.is_none() {
            self.processed_at = Some(Utc::now());
        }
    }

    pub fn mark_processed_at(&mut self, time: DateTime<Utc>) {
        self.processed_at = Some(time);
    }
}

/// User criteria and constraints that act as hard filters before vector similarity ranking.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PromptCriteria {
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub intent: Option<String>,
    #[serde(default)]
    pub exclusions: Vec<String>,
    #[serde(default)]
    pub mutual_constraints: Vec<String>,
}

impl PromptCriteria {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
            && self.intent.is_none()
            && self.exclusions.is_empty()
            && self.mutual_constraints.is_empty()
    }

    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        self.tags = tags;
        self
    }

    pub fn with_intent(mut self, intent: impl Into<String>) -> Self {
        self.intent = Some(intent.into());
        self
    }

    pub fn with_exclusions(mut self, exclusions: Vec<String>) -> Self {
        self.exclusions = exclusions;
        self
    }

    pub fn with_mutual_constraints(mut self, constraints: Vec<String>) -> Self {
        self.mutual_constraints = constraints;
        self
    }

    pub fn matches_tag(&self, tag: &str) -> bool {
        let normalized = tag.trim().to_lowercase();
        self.tags
            .iter()
            .any(|t| t.trim().to_lowercase() == normalized)
    }

    pub fn is_excluded(&self, item: &str) -> bool {
        let normalized = item.trim().to_lowercase();
        self.exclusions
            .iter()
            .any(|e| e.trim().to_lowercase() == normalized)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub id: String,
    pub display_name: String,
    pub status: String,
    pub education: String,
    pub birth_date: String,
    pub gender: String,
    pub occupation: String,
    pub hobbies: Vec<String>,
    pub preferences: String,
    pub country: String,
    pub birth_chart: Option<String>,
    /// Matching on astrology is allowed only after an affirmative user opt-in.
    #[serde(default)]
    pub astrology_consent: bool,
    #[serde(default)]
    pub visual_archetypes: Vec<String>,
    #[serde(default)]
    pub visual_summary: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate {
    pub id: String,
    pub display_name: String,
    pub education: String,
    pub gender: String,
    pub occupation: String,
    pub hobbies: Vec<String>,
    pub country: String,
    #[serde(default)]
    pub visual_archetypes: Vec<String>,
    #[serde(default)]
    pub visual_summary: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Interest {
    pub id: String,
    pub sender_id: String,
    pub recipient_id: String,
    pub status: String,
}

impl From<&Profile> for Candidate {
    fn from(p: &Profile) -> Self {
        Self {
            id: p.id.clone(),
            display_name: p.display_name.clone(),
            education: p.education.clone(),
            gender: p.gender.clone(),
            occupation: p.occupation.clone(),
            hobbies: p.hobbies.clone(),
            country: p.country.clone(),
            visual_archetypes: p.visual_archetypes.clone(),
            visual_summary: p.visual_summary.clone(),
        }
    }
}

impl Profile {
    pub fn mutually_consented_to_astrology(&self, other: &Self) -> bool {
        self.astrology_consent && other.astrology_consent
    }

    /// Text shared by profile embedding, retrieval and fingerprint generation.
    pub fn searchable_content(&self) -> String {
        format!(
            "{} {} {} {} {} {}",
            self.education.trim(),
            self.gender.trim(),
            self.occupation.trim(),
            self.hobbies.join(" "),
            self.preferences.trim(),
            self.country.trim()
        )
    }

    /// Validate consent age and required data without a transport or database.
    pub fn validate(&self, today: chrono::NaiveDate) -> Result<(), crate::domain::error::AppError> {
        use crate::domain::error::{AppError, ErrorKind};
        use chrono::{Datelike, NaiveDate};
        let p = self;
        let invalid = |message: &str| AppError(ErrorKind::Invalid, message.to_owned());
        for s in [
            &p.display_name,
            &p.status,
            &p.education,
            &p.gender,
            &p.occupation,
            &p.preferences,
            &p.country,
        ] {
            if s.trim().is_empty() || s.len() > 1000 {
                return Err(invalid(
                    "All profile fields are required and must be at most 1000 bytes",
                ));
            }
        }
        if p.hobbies.is_empty()
            || p.hobbies.len() > 30
            || p.hobbies
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 100)
        {
            return Err(invalid("Provide 1–30 hobbies, each at most 100 bytes"));
        }
        if p.birth_chart.as_ref().is_some_and(|s| s.len() > 8000) {
            return Err(invalid("Birth chart is too long"));
        }
        let birthday = NaiveDate::parse_from_str(&p.birth_date, "%Y-%m-%d")
            .map_err(|_| invalid("Birth date must be YYYY-MM-DD"))?;

        let age = today.year()
            - birthday.year()
            - i32::from((today.month(), today.day()) < (birthday.month(), birthday.day()));
        if !(18..=120).contains(&age) {
            return Err(invalid("Members must be between 18 and 120 years old"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Profile {
        Profile {
            id: "private".into(),
            display_name: "A".into(),
            status: "private income".into(),
            education: "University".into(),
            birth_date: "2008-11-05".into(),
            gender: "woman".into(),
            occupation: "Engineer".into(),
            hobbies: vec!["Reading".into()],
            preferences: "Kind".into(),
            country: "Thailand".into(),
            birth_chart: Some("private chart".into()),
            astrology_consent: false,
            visual_archetypes: vec![],
            visual_summary: None,
        }
    }

    #[test]
    fn adulthood_uses_exact_birthday() {
        let mut p = profile();
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 5).unwrap();
        assert!(p.validate(today).is_ok());
        p.birth_date = "2008-11-06".into();
        assert!(p.validate(today).is_err());
    }

    #[test]
    fn candidate_projection_excludes_private_fields() {
        let value = serde_json::to_value(Candidate::from(&profile())).unwrap();
        for key in ["status", "birth_date", "birth_chart", "preferences"] {
            assert!(value.get(key).is_none());
        }
    }

    #[test]
    fn test_user_entity_lifecycle() {
        let user = User::new("+66812345678");
        assert_eq!(user.phone, "+66812345678");
        assert!(user.updated_at.is_none());

        let json = serde_json::to_value(&user).unwrap();
        assert_eq!(json["phone"], "+66812345678");
        let parsed: User = serde_json::from_value(json).unwrap();
        assert_eq!(parsed.id, user.id);
        assert_eq!(parsed.phone, user.phone);
    }

    #[test]
    fn test_phone_otp_entities() {
        let req = PhoneOtpRequest::new("+12025550123");
        assert_eq!(req.phone, "+12025550123");

        let verify = PhoneOtpVerify::new("+12025550123", "123456");
        assert_eq!(verify.phone, "+12025550123");
        assert_eq!(verify.code, "123456");

        let json = serde_json::to_value(&verify).unwrap();
        let parsed: PhoneOtpVerify = serde_json::from_value(json).unwrap();
        assert_eq!(parsed, verify);
    }

    #[test]
    fn test_notification_item_read_state() {
        let user_id = Uuid::new_v4();
        let mut item = NotificationItem::new(user_id, "New Interest", "Someone liked your profile");
        assert_eq!(item.user_id, user_id);
        assert_eq!(item.title, "New Interest");
        assert!(!item.is_read());
        assert!(item.read_at.is_none());

        item.mark_read();
        assert!(item.is_read());
        assert!(item.read_at.is_some());

        let json = serde_json::to_value(&item).unwrap();
        let parsed: NotificationItem = serde_json::from_value(json).unwrap();
        assert!(parsed.is_read());
    }

    #[test]
    fn test_outbox_event_lifecycle() {
        let agg_id = Uuid::new_v4();
        let mut event = OutboxEvent::new(
            "interest",
            agg_id,
            "interest.created",
            serde_json::json!({"sender": "u1", "recipient": "u2"}),
        );
        assert_eq!(event.aggregate_type, "interest");
        assert_eq!(event.aggregate_id, agg_id);
        assert_eq!(event.event_type, "interest.created");
        assert!(!event.is_processed());

        event.mark_processed();
        assert!(event.is_processed());
        assert!(event.processed_at.is_some());

        let json = serde_json::to_value(&event).unwrap();
        let parsed: OutboxEvent = serde_json::from_value(json).unwrap();
        assert_eq!(parsed.id, event.id);
        assert_eq!(parsed.event_type, "interest.created");
    }

    #[test]
    fn test_prompt_criteria_evaluation() {
        let criteria = PromptCriteria::new()
            .with_tags(vec!["Coffee".into(), "Hiking".into()])
            .with_intent("dating")
            .with_exclusions(vec!["Smoking".into()])
            .with_mutual_constraints(vec!["Age 25-35".into()]);

        assert!(!criteria.is_empty());
        assert!(criteria.matches_tag("coffee"));
        assert!(criteria.matches_tag("HIKING"));
        assert!(!criteria.matches_tag("reading"));
        assert!(criteria.is_excluded("smoking"));
        assert!(!criteria.is_excluded("cooking"));

        let empty = PromptCriteria::new();
        assert!(empty.is_empty());

        let json = serde_json::to_value(&criteria).unwrap();
        let parsed: PromptCriteria = serde_json::from_value(json).unwrap();
        assert_eq!(parsed, criteria);
    }
}
