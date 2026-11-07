//! WebSocket handler: token auth, reconnect catch-up, and local broadcast fanout.

use super::super::{get_realtime_sender, middleware::authenticate_token, token, AppState};
use crate::domain::entities::NotificationItem;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

#[derive(Deserialize, Default)]
pub struct WsConnectQuery {
    pub token: Option<String>,
    pub access_token: Option<String>,
    pub last_seen: Option<String>,
    pub since: Option<String>,
    pub cursor: Option<String>,
}

pub(crate) async fn ws_handler(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    Query(query): Query<WsConnectQuery>,
    State(service): State<AppState>,
) -> Response {
    let token_candidate = token(&headers)
        .or(query.token.as_deref())
        .or(query.access_token.as_deref());

    let user_id = match token_candidate {
        Some(t) if !t.trim().is_empty() => {
            match authenticate_token(service.repository.as_ref(), Some(t)).await {
                Ok(uid) => uid,
                Err(_) => return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response(),
            }
        }
        _ => {
            // Browser WebSocket cannot set Authorization headers. Authenticate the
            // first frame instead of trusting userId or placing bearer tokens in URLs.
            let last_seen = query.last_seen.or(query.since).or(query.cursor);
            return ws
                .max_message_size(16 * 1024)
                .on_upgrade(move |mut socket| async move {
                    let first =
                        tokio::time::timeout(std::time::Duration::from_secs(5), socket.recv())
                            .await;
                    let credential = match first {
                        Ok(Some(Ok(Message::Text(text)))) => {
                            serde_json::from_str::<serde_json::Value>(&text)
                                .ok()
                                .and_then(|v| v["token"].as_str().map(str::to_owned))
                        }
                        _ => None,
                    };
                    let Some(credential) = credential else {
                        let _ = socket.send(Message::Close(None)).await;
                        return;
                    };
                    let Ok(uid) =
                        authenticate_token(service.repository.as_ref(), Some(&credential)).await
                    else {
                        let _ = socket.send(Message::Close(None)).await;
                        return;
                    };
                    let _ = socket
                        .send(Message::Text(
                            json!({"type":"authenticated"}).to_string().into(),
                        ))
                        .await;
                    handle_websocket_connection(socket, uid, last_seen, service).await;
                });
        }
    };

    let last_seen = query.last_seen.or(query.since).or(query.cursor);

    ws.on_upgrade(move |socket| handle_websocket_connection(socket, user_id, last_seen, service))
}

async fn handle_websocket_connection(
    mut socket: WebSocket,
    user_id: String,
    last_seen: Option<String>,
    service: AppState,
) {
    // 1. Reconnect Catch-up:
    if let Some(ref since) = last_seen {
        if !since.is_empty() {
            let store = service.repository.as_ref();
            let user_uuid = Uuid::parse_str(&user_id).unwrap_or_else(|_| Uuid::new_v4());
            let missed_items =
                if let Ok(notes) = store.list_notifications(user_uuid, Some(since), 50).await {
                    notes
                } else if let Ok(raw_notes) = store.list("notification", Some(&user_id)).await {
                    let mut list = Vec::new();
                    for n in raw_notes {
                        let created_at_str = n["created_at"].as_str().unwrap_or("");
                        let id_str = n["id"].as_str().unwrap_or("");
                        if (created_at_str > since.as_str() || id_str > since.as_str())
                            && n.get("read_at").is_none()
                        {
                            let title = n["title"].as_str().unwrap_or("Notification").to_string();
                            let body = n["body"].as_str().unwrap_or("").to_string();
                            let created_at = chrono::DateTime::parse_from_rfc3339(created_at_str)
                                .map(|dt| dt.with_timezone(&Utc))
                                .unwrap_or_else(|_| Utc::now());
                            let id = Uuid::parse_str(id_str).unwrap_or_else(|_| Uuid::new_v4());
                            list.push(NotificationItem {
                                id,
                                user_id: user_uuid,
                                title,
                                body,
                                read_at: None,
                                created_at,
                            });
                        }
                    }
                    list
                } else {
                    Vec::new()
                };

            if !missed_items.is_empty() {
                let catchup_msg = json!({
                    "type": "catch_up",
                    "notifications": missed_items
                });
                let _ = socket
                    .send(Message::Text(catchup_msg.to_string().into()))
                    .await;
            }
        }
    }

    // 2. Channel and Subscription:
    // Cross-replica messages arrive through the single process-wide Redis subscriber
    // (see RedisAdapter::connect); each socket only listens on the local broadcast.
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    let mut broadcast_rx = get_realtime_sender().subscribe();
    let uid_filter = user_id.clone();
    let tx_broadcast = tx.clone();

    let local_task = tokio::spawn(async move {
        let user_chan = format!("user:{uid_filter}");
        let alt_chan = format!("channel:{uid_filter}");
        while let Ok((target, message)) = broadcast_rx.recv().await {
            if target == uid_filter || target == user_chan || target == alt_chan || target == "*" {
                if tx_broadcast.send(message).is_err() {
                    break;
                }
            }
        }
    });

    // 3. WebSocket message loop:
    loop {
        tokio::select! {
            Some(event_str) = rx.recv() => {
                if socket.send(Message::Text(event_str.into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if text == "ping" || text.contains("\"ping\"") {
                            let _ = socket.send(Message::Text("{\"type\":\"pong\"}".into())).await;
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        let _ = socket.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    local_task.abort();
}
