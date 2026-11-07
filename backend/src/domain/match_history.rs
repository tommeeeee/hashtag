use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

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
