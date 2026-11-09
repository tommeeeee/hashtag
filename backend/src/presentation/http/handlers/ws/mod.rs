//! WebSocket handler: token auth, reconnect catch-up, and local broadcast fanout.

mod catchup;
mod commands;
mod session;

use crate::presentation::http::{middleware::authenticate_token, token, AppState};
use axum::{
    extract::{
        ws::{Message, WebSocketUpgrade},
        Query, State,
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use session::handle_websocket_connection;
use std::sync::{Arc, OnceLock};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

static WS_CONNECTIONS: OnceLock<Arc<Semaphore>> = OnceLock::new();

fn connection_permit() -> Option<OwnedSemaphorePermit> {
    let maximum = std::env::var("WS_MAX_CONNECTIONS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(12_000)
        .max(1);
    WS_CONNECTIONS
        .get_or_init(|| Arc::new(Semaphore::new(maximum)))
        .clone()
        .try_acquire_owned()
        .ok()
}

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
            let Some(permit) = connection_permit() else {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "WebSocket capacity reached",
                )
                    .into_response();
            };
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
                                .filter(|v| v["type"] == "auth")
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
                    handle_websocket_connection(
                        socket, uid, credential, last_seen, service, permit,
                    )
                    .await;
                });
        }
    };

    let last_seen = query.last_seen.or(query.since).or(query.cursor);

    let credential = token_candidate.unwrap_or_default().to_owned();
    let Some(permit) = connection_permit() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "WebSocket capacity reached",
        )
            .into_response();
    };
    ws.max_message_size(16 * 1024).on_upgrade(move |socket| {
        handle_websocket_connection(socket, user_id, credential, last_seen, service, permit)
    })
}
