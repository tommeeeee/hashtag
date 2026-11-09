mod common;
use axum::{http::StatusCode, Router};
use common::{request_json as request, setup_app_and_store};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};
use uuid::Uuid;
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn member(app: &Router, name: &str) -> (String, String) {
    let (status, result) = request(
        app,
        "POST",
        "/v1/auth/register",
        "",
        Some(json!({"email":format!("{name}@example.test"),"password":"Synthetic-chat-test-2026"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    let token = result["token"].as_str().unwrap().to_owned();
    let id = result["user_id"].as_str().unwrap().to_owned();
    let (status, result) = request(app,"PUT","/v1/profile",&token,Some(json!({"display_name":name,"status":"Available","education":"University","birth_date":"1995-06-15","gender":"female","occupation":"Designer","hobbies":["coffee"],"preferences":"Kind","country":"Thailand","birth_chart":"Private chart notes"}))).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    (token, id)
}
async fn frame(socket: &mut Socket, kind: &str) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while let Some(result) = socket.next().await {
            if let Message::Text(text) = result.unwrap() {
                let data: Value = serde_json::from_str(&text).unwrap();
                if data["type"] == kind {
                    return data;
                }
            }
        }
        panic!("Socket closed before {kind}")
    })
    .await
    .expect("Timed out waiting for socket frame")
}
async fn connect(url: &str, token: &str) -> Socket {
    let (mut socket, _) = connect_async(url).await.unwrap();
    socket
        .send(Message::Text(
            json!({"type":"auth","token":token}).to_string().into(),
        ))
        .await
        .unwrap();
    frame(&mut socket, "authenticated").await;
    socket
}
async fn send(socket: &mut Socket, body: Value) {
    socket
        .send(Message::Text(body.to_string().into()))
        .await
        .unwrap();
}

#[tokio::test]
async fn chat_uses_socket_commands_with_durable_ids_authorization_read_receipts_and_recovery() {
    let (app, _store) = setup_app_and_store().await;
    let (a, aid) = member(&app, "SocketA").await;
    let (b, bid) = member(&app, "SocketB").await;
    let (c, _) = member(&app, "SocketOutsider").await;
    let interest = request(
        &app,
        "POST",
        "/v1/interests",
        &a,
        Some(json!({"recipient_id":bid})),
    )
    .await
    .1;
    let iid = interest["id"].as_str().unwrap();
    let accept = request(
        &app,
        "POST",
        &format!("/v1/interests/{iid}/respond"),
        &b,
        Some(json!({"accept":true})),
    )
    .await;
    assert_eq!(accept.0, StatusCode::OK);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(axum::serve(listener, app.clone()).into_future());
    let url = format!("ws://{address}/ws");
    let mut sa = connect(&url, &a).await;
    let mut sb = connect(&url, &b).await;
    let mut outsider = connect(&format!("{url}?user_id={aid}"), &c).await;
    // No second authenticated acknowledgement is sent on first-frame auth.
    sa.send(Message::Text("ping".into())).await.unwrap();
    let next = sa.next().await.unwrap().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(next.to_text().unwrap()).unwrap()["type"],
        "pong"
    );
    let client_id = Uuid::new_v4().to_string();
    let command = json!({"type":"message.send","request_id":client_id,"conversation_id":iid,"body":"hello over WebSocket"});
    send(&mut outsider, command.clone()).await;
    assert_eq!(
        frame(&mut outsider, "command.error").await["code"],
        "forbidden"
    );
    send(&mut sa, command.clone()).await;
    let ack = frame(&mut sa, "message.ack").await;
    assert_eq!(ack["request_id"], client_id);
    assert_eq!(ack["message"]["sender_id"], aid);
    assert_eq!(ack["message"]["client_message_id"], client_id);
    let delivered = frame(&mut sb, "message").await;
    assert_eq!(delivered["message"], ack["message"]);
    assert_eq!(delivered["actor_name"], "SocketA");
    // Spoofing a user_id query parameter never subscribes the outsider to A/B.
    outsider.send(Message::Text("ping".into())).await.unwrap();
    let foreign = outsider.next().await.unwrap().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(foreign.to_text().unwrap()).unwrap()["type"],
        "pong"
    );
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(150), outsider.next())
            .await
            .is_err()
    );
    let original_id = ack["message"]["id"].clone();
    // Retry after reconnect reuses the persisted ID, not another POST or message.
    let mut retry_socket = connect(&url, &a).await;
    send(&mut retry_socket, command.clone()).await;
    assert_eq!(
        frame(&mut retry_socket, "message.ack").await["message"]["id"],
        original_id
    );
    let history = request(
        &app,
        "GET",
        &format!("/v1/conversations/{iid}/messages"),
        &a,
        None,
    )
    .await
    .1;
    assert_eq!(history["messages"].as_array().unwrap().len(), 1);
    let notes = request(&app, "GET", "/v1/notifications", &b, None).await.1;
    assert_eq!(
        notes["notifications"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["kind"] == "message")
            .count(),
        1
    );
    let notification_id = delivered["notification"]["id"].as_str().unwrap();
    assert!(notes["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["id"] == notification_id));
    // Identical text with a new client ID is a distinct intentional message.
    send(&mut sa,json!({"type":"message.send","request_id":Uuid::new_v4(),"conversation_id":iid,"body":"hello over WebSocket"})).await;
    assert_ne!(
        frame(&mut sa, "message.ack").await["message"]["id"],
        original_id
    );
    let mut conflicting = command.clone();
    conflicting["body"] = json!("different content");
    send(&mut sa, conflicting).await;
    assert_eq!(frame(&mut sa, "command.error").await["code"], "conflict");
    send(
        &mut sb,
        json!({"type":"conversation.read","request_id":Uuid::new_v4(),"conversation_id":iid}),
    )
    .await;
    frame(&mut sb, "conversation.read.ack").await;
    let receipt = frame(&mut retry_socket, "conversation").await;
    assert_eq!(receipt["event"], "conversation.read");
    assert_eq!(receipt["reader_id"], bid);
    let inbox = request(&app, "GET", "/v1/conversations", &b, None).await.1;
    assert_eq!(inbox["conversations"][0]["unread_count"], 0);
    // Legacy notification IDs remain owned and read state survives reloading.
    let note_ids: Vec<Value> = notes["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].clone())
        .collect();
    request(
        &app,
        "POST",
        "/v1/notifications/read",
        &c,
        Some(json!({"ids":note_ids})),
    )
    .await;
    let before = request(&app, "GET", "/v1/notifications", &b, None).await.1;
    assert!(before["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["read_at"].is_null()));
    request(
        &app,
        "POST",
        "/v1/notifications/read",
        &b,
        Some(json!({"ids":note_ids})),
    )
    .await;
    let after = request(&app, "GET", "/v1/notifications", &b, None).await.1;
    assert!(after["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| note_ids.contains(&n["id"]))
        .all(|n| n["read_at"].is_string()));
    // A block takes effect immediately on the already-authenticated socket.
    request(&app, "POST", "/v1/blocks", &b, Some(json!({"user_id":aid}))).await;
    send(&mut sa,json!({"type":"message.send","request_id":Uuid::new_v4(),"conversation_id":iid,"body":"must not arrive"})).await;
    assert_eq!(frame(&mut sa, "command.error").await["code"], "forbidden");
    server.abort();
}
use std::future::IntoFuture;
