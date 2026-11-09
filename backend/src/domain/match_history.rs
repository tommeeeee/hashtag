use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

pub const MATCH_IMPRESSIONS_TOPIC: &str = "match.impressions.observed";
pub const MATCH_IMPRESSIONS_DLQ_TOPIC: &str = "match.impressions.observed.dlq";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchImpressionsObserved {
    pub event_id: Uuid,
    pub schema_version: u16,
    pub viewer_id: String,
    pub search_id: Uuid,
    pub matched_at: DateTime<Utc>,
    pub impressions: Vec<MatchImpression>,
}

impl MatchImpressionsObserved {
    pub fn new(
        viewer_id: String,
        search_id: Uuid,
        matched_at: DateTime<Utc>,
        impressions: Vec<MatchImpression>,
    ) -> Self {
        Self {
            event_id: Uuid::new_v4(),
            schema_version: 1,
            viewer_id,
            search_id,
            matched_at,
            impressions,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 || self.viewer_id.is_empty() || self.impressions.is_empty() {
            return Err("invalid match-impressions envelope".into());
        }
        if self.impressions.iter().any(|item| {
            item.viewer_id != self.viewer_id
                || item.search_id != self.search_id
                || item.matched_at != self.matched_at
        }) {
            return Err("impression fields do not match their envelope".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchImpression {
    pub id: Uuid,
    pub viewer_id: String,
    pub candidate_id: String,
    pub search_id: Uuid,
    pub tier: String,
    pub match_percent: f64,
    pub snapshot: Value,
    pub matched_at: DateTime<Utc>,
}

impl MatchImpression {
    pub fn new(
        viewer_id: &str,
        candidate_id: &str,
        search_id: Uuid,
        snapshot: Value,
        matched_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            viewer_id: viewer_id.to_owned(),
            candidate_id: candidate_id.to_owned(),
            search_id,
            tier: snapshot["tier"].as_str().unwrap_or("unknown").to_owned(),
            match_percent: snapshot["match_percent"].as_f64().unwrap_or(0.0),
            snapshot,
            matched_at,
        }
    }
}
