//! Structured, owner-scoped notification replay after a connection resumes.
use crate::application::services::support::invalid;
use crate::domain::error::AppError;
use crate::presentation::http::AppState;
use chrono::DateTime;
use serde_json::Value;

pub(super) struct Replay {
    pub notifications: Vec<Value>,
    pub truncated: bool,
}

pub(super) async fn load(
    service: &AppState,
    user_id: &str,
    since: &str,
) -> Result<Replay, AppError> {
    let cursor = DateTime::parse_from_rfc3339(since)
        .map_err(|_| invalid("Invalid replay cursor"))?
        .with_timezone(&chrono::Utc);
    let store = service.repository.as_ref();
    let mut rows = store
        .list_notifications_page(user_id, Some(cursor), 101)
        .await?;
    let truncated = rows.len() > 100;
    rows.truncate(100);

    let actors = rows
        .iter()
        .filter_map(|value| value["actor_id"].as_str())
        .filter(|actor| !actor.is_empty())
        .collect::<std::collections::HashSet<_>>();
    let block_keys = actors
        .iter()
        .flat_map(|actor| [format!("{user_id}:{actor}"), format!("{actor}:{user_id}")])
        .collect::<Vec<_>>();
    let blocks = store.get_many("block", &block_keys).await?;
    rows.retain(|value| {
        let actor = value["actor_id"].as_str().unwrap_or("");
        actor.is_empty()
            || (!blocks.contains_key(&format!("{user_id}:{actor}"))
                && !blocks.contains_key(&format!("{actor}:{user_id}")))
    });
    Ok(Replay {
        notifications: rows,
        truncated,
    })
}
