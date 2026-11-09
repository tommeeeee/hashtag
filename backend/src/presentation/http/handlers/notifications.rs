//! Notification HTTP handlers with cursor pagination and read receipts.

use super::super::{middleware::authenticate_token, token, ApiResult, AppState, HttpError};
use crate::application::services::support::blocked;
use crate::domain::entities::NotificationItem;
use axum::{
    extract::{Query, State},
    http::HeaderMap,
    Json,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

#[derive(Deserialize, Default)]
pub struct NotificationQuery {
    pub since: Option<String>,
    pub limit: Option<usize>,
}

pub(crate) async fn notifications_get(
    State(service): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<NotificationQuery>,
) -> Result<Json<Vec<NotificationItem>>, HttpError> {
    let store = service.repository.as_ref();
    let uid = authenticate_token(store, token(&headers)).await?;
    let limit = params.limit.unwrap_or(50).clamp(1, 100);
    let user_uuid = Uuid::parse_str(&uid).unwrap_or_else(|_| Uuid::new_v4());

    let mut items = if let Ok(notes) = store
        .list_notifications(user_uuid, params.since.as_deref(), limit)
        .await
    {
        notes
    } else {
        let raw_list = store.list("notification", Some(&uid)).await?;
        let mut list = Vec::new();
        for n in raw_list {
            let actor_id = n["actor_id"].as_str().unwrap_or("");
            if !actor_id.is_empty() && blocked(store, &uid, actor_id).await? {
                continue;
            }

            let created_at_str = n["created_at"].as_str().unwrap_or("");
            let id_str = n["id"].as_str().unwrap_or("");

            if let Some(ref since) = params.since {
                if !since.is_empty()
                    && (created_at_str <= since.as_str() && id_str <= since.as_str())
                {
                    continue;
                }
            }

            let title = n["title"].as_str().map(str::to_owned).unwrap_or_else(|| {
                match n["kind"].as_str().unwrap_or("") {
                    "interest" => "New Interest".into(),
                    "accepted" => "Match Accepted".into(),
                    "rejected" => "Interest Declined".into(),
                    "message" => "New Message".into(),
                    _ => "Notification".into(),
                }
            });

            let body = n["body"].as_str().map(str::to_owned).unwrap_or_else(|| {
                match n["kind"].as_str().unwrap_or("") {
                    "interest" => "Someone expressed interest in your profile!".into(),
                    "accepted" => "Your interest was accepted! You can now chat.".into(),
                    "rejected" => "Your interest was not accepted.".into(),
                    "message" => "You have received a new message.".into(),
                    _ => "You have a new update.".into(),
                }
            });

            let read_at = n
                .get("read_at")
                .and_then(|v| v.as_str())
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            let created_at = chrono::DateTime::parse_from_rfc3339(created_at_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());

            let id = Uuid::parse_str(id_str).unwrap_or_else(|_| Uuid::new_v4());

            list.push(NotificationItem {
                id,
                user_id: user_uuid,
                title,
                body,
                read_at,
                created_at,
            });
        }
        list
    };

    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    if items.len() > limit {
        items.truncate(limit);
    }

    Ok(Json(items))
}

#[derive(Deserialize)]
pub struct NotificationReadInput {
    pub ids: Vec<String>,
}

pub(crate) async fn notifications_read(
    State(service): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<NotificationReadInput>,
) -> ApiResult {
    let store = service.repository.as_ref();
    let uid = authenticate_token(store, token(&headers)).await?;
    let user_uuid = Uuid::parse_str(&uid).unwrap_or_else(|_| Uuid::new_v4());

    // Bound the batch so a single request cannot fan out into thousands of writes.
    let ids: Vec<String> = input.ids.iter().take(200).cloned().collect();
    let uuids: Vec<Uuid> = ids.iter().filter_map(|s| Uuid::parse_str(s).ok()).collect();

    let _ = store.mark_notifications_read(user_uuid, &uuids).await;

    let now_str = Utc::now().to_rfc3339();
    // Ownership lives on the record, not in its JSON body. Select owned records
    // before updating so legacy IDs can be read without trusting client input.
    let owned = store.list("notification", Some(&uid)).await?;
    for mut n in owned {
        let Some(id_str) = n["id"].as_str().map(str::to_owned) else {
            continue;
        };
        if ids.contains(&id_str) {
            n["read_at"] = json!(now_str);
            let peer = n["actor_id"].as_str().unwrap_or("").to_owned();
            store.put("notification", &id_str, &uid, &peer, n).await?;
        }
    }

    Ok(Json(json!({ "status": "ok", "marked": ids.len() })))
}
