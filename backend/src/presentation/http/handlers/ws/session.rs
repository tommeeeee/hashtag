//! Per-user connection lifecycle, bounded outbound queue and frame dispatch.
use super::commands::process_command;
use crate::presentation::http::{
    register_controlled_realtime_client, unregister_realtime_client, AppState,
};
use axum::extract::ws::{Message, WebSocket};
use serde_json::json;
use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

pub(super) async fn handle_websocket_connection(
    mut socket: WebSocket,
    user_id: String,
    credential: String,
    last_seen: Option<String>,
    service: AppState,
    _connection_permit: OwnedSemaphorePermit,
) {
    // Subscribe before acknowledgement/catch-up, so new events cannot fall into a gap.
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(128);
    let (cancel_tx, mut cancel_rx) = tokio::sync::watch::channel(false);
    register_controlled_realtime_client(&user_id, tx.clone(), cancel_tx);
    let _ = socket
        .send(Message::Text(
            json!({"type":"authenticated", "connection_id":Uuid::new_v4()})
                .to_string()
                .into(),
        ))
        .await;

    if let Some(since) = last_seen.filter(|value| !value.is_empty()) {
        match super::catchup::load(&service, &user_id, &since).await {
            Ok(replay) => {
                if !replay.notifications.is_empty() {
                    let catchup = json!({"type":"catch_up", "notifications":replay.notifications});
                    let _ = socket.send(Message::Text(catchup.to_string().into())).await;
                }
                if replay.truncated {
                    let _ = socket
                        .send(Message::Text(
                            json!({"type":"sync.required"}).to_string().into(),
                        ))
                        .await;
                }
            }
            Err(_) => {
                let _ = socket
                    .send(Message::Text(
                        json!({"type":"sync.required"}).to_string().into(),
                    ))
                    .await;
            }
        }
    }

    // 2. Channel and O(1) Sharded Per-User Subscription:
    // Cross-replica messages arrive through the single process-wide Redis subscriber
    // and are routed in O(1) directly to this user's bounded channel (capacity 128)
    // without waking unrelated WebSocket connections.
    // 3. WebSocket message loop. Command work runs in bounded tasks and returns through
    // the outbound queue, so a slow database cannot stall socket delivery or heartbeat.
    let command_slots = Arc::new(Semaphore::new(8));
    let mut send_times = VecDeque::<Instant>::new();
    let mut heartbeat = tokio::time::interval_at(
        tokio::time::Instant::now() + Duration::from_secs(25),
        Duration::from_secs(25),
    );
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut last_activity = Instant::now();
    loop {
        tokio::select! {
            changed = cancel_rx.changed() => {
                if changed.is_err() || *cancel_rx.borrow() {
                    let _ = socket.send(Message::Close(None)).await;
                    break;
                }
            }
            _ = heartbeat.tick() => {
                if last_activity.elapsed() > Duration::from_secs(75) {
                    let _ = socket.send(Message::Close(None)).await;
                    break;
                }
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() { break; }
            }
            outbound = rx.recv() => {
                match outbound {
                    Some(event) => if socket.send(Message::Text(event.into())).await.is_err() { break; },
                    None => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        last_activity = Instant::now();
                        if text == "ping" {
                            let _ = socket.send(Message::Text("{\"type\":\"pong\"}".into())).await;
                            continue;
                        }
                        let command = match serde_json::from_str::<serde_json::Value>(&text) {
                            Ok(command) => command,
                            Err(_) => {
                                let response = json!({"type":"command.error", "code":"invalid", "error":"Invalid JSON command"});
                                if socket.send(Message::Text(response.to_string().into())).await.is_err() { break; }
                                continue;
                            }
                        };
                        if command["type"] == "message.send" {
                            let now = Instant::now();
                            while send_times.front().is_some_and(|at| now.duration_since(*at) >= Duration::from_secs(1)) {
                                send_times.pop_front();
                            }
                            if send_times.len() >= 10 {
                                let response = json!({"type":"command.error", "request_id":command["request_id"], "code":"rate_limited", "error":"Message rate limit exceeded"});
                                if socket.send(Message::Text(response.to_string().into())).await.is_err() { break; }
                                continue;
                            }
                            send_times.push_back(now);
                        }
                        let Ok(permit) = command_slots.clone().try_acquire_owned() else {
                            let response = json!({"type":"command.error", "request_id":command["request_id"], "code":"busy", "error":"Too many commands in flight"});
                            if socket.send(Message::Text(response.to_string().into())).await.is_err() { break; }
                            continue;
                        };
                        let service = service.clone();
                        let credential = credential.clone();
                        let user_id = user_id.clone();
                        let tx = tx.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            let response = if command["type"] == "message.send" {
                                if let Some(limiter) = service.rate_limiter.as_ref() {
                                    match limiter.check(&format!("ws:message:{user_id}"), 60, 300).await {
                                        Ok((false, retry_after)) => json!({"type":"command.error", "request_id":command["request_id"], "code":"rate_limited", "retry_after":retry_after, "error":"Message rate limit exceeded"}),
                                        _ => process_command(&service, &credential, command).await,
                                    }
                                } else {
                                    process_command(&service, &credential, command).await
                                }
                            } else {
                                process_command(&service, &credential, command).await
                            };
                            let _ = tx.send(response.to_string()).await;
                        });
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        last_activity = Instant::now();
                        let _ = socket.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Pong(_))) => {
                        last_activity = Instant::now();
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    drop(rx);
    unregister_realtime_client(&user_id);
}
