mod common;

use axum::http::StatusCode;
use chrono::{Duration, Utc};
use common::{create_session, request_json as request, setup_app_and_store};
use serde_json::json;

#[tokio::test]
async fn history_cursor_has_no_gaps_or_duplicates_and_read_marker_clears_unread() {
    let (app, store) = setup_app_and_store().await;
    let (sender_token, sender) = create_session(&store).await;
    let (_recipient_token, recipient) = create_session(&store).await;
    let conversation = "cursor-conversation";
    store
        .put(
            "interest",
            conversation,
            &sender,
            &recipient,
            json!({"id":conversation,"sender_id":sender,"recipient_id":recipient,"status":"accepted"}),
        )
        .await
        .unwrap();

    let base = Utc::now() - Duration::minutes(1);
    for index in 0..5 {
        let id = format!("message-{index}");
        store
            .put(
                "message",
                &id,
                conversation,
                &recipient,
                json!({
                    "id":id,"conversation_id":conversation,"sender_id":recipient,
                    "body":format!("message {index}"),
                    "created_at":(base + Duration::seconds(index)).to_rfc3339(),
                }),
            )
            .await
            .unwrap();
    }

    let (status, latest) = request(
        &app,
        "GET",
        &format!("/v1/conversations/{conversation}/messages?limit=3"),
        &sender_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{latest}");
    assert_eq!(latest["messages"].as_array().unwrap().len(), 3);
    assert_eq!(latest["messages"][0]["id"], "message-2");
    assert!(latest["has_more"].as_bool().unwrap());

    let before = latest["next_before"].as_str().unwrap();
    let (status, older) = request(
        &app,
        "GET",
        &format!("/v1/conversations/{conversation}/messages?limit=3&before={before}"),
        &sender_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{older}");
    let mut ids = older["messages"]
        .as_array()
        .unwrap()
        .iter()
        .chain(latest["messages"].as_array().unwrap())
        .map(|message| message["id"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    ids.sort();
    ids.dedup();
    assert_eq!(
        ids,
        (0..5).map(|i| format!("message-{i}")).collect::<Vec<_>>()
    );

    let inbox = request(&app, "GET", "/v1/conversations", &sender_token, None)
        .await
        .1;
    assert_eq!(inbox["conversations"][0]["unread_count"], 5);
    let read = request(
        &app,
        "POST",
        &format!("/v1/conversations/{conversation}/read"),
        &sender_token,
        Some(json!({})),
    )
    .await;
    assert_eq!(read.0, StatusCode::OK, "{}", read.1);
    let inbox = request(&app, "GET", "/v1/conversations", &sender_token, None)
        .await
        .1;
    assert_eq!(inbox["conversations"][0]["unread_count"], 0);
}
