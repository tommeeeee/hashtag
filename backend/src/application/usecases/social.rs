//! Social use cases: interests, conversations, messages, and blocks.

use super::super::ports::Repository;
use super::super::services::{
    support::{blocked, denied, id, invalid, missing, str_to_uuid, user},
    AppResult, Services,
};
use super::notifications::record_notification_and_outbox;
use super::profile::social_profile;
use crate::domain::{
    entities::{Interest, NotificationItem, OutboxEvent},
    error::{AppError, ErrorKind},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct Recipient {
    pub recipient_id: String,
}

pub async fn interest_create(
    service: &Services,
    token: Option<&str>,
    input: Recipient,
) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    if uid == input.recipient_id || blocked(store, &uid, &input.recipient_id).await? {
        return Err(denied());
    }
    if social_profile(service, &uid).await?.is_none()
        || social_profile(service, &input.recipient_id)
            .await?
            .is_none()
    {
        return Err(invalid("Both users must complete profiles"));
    }
    let mut pair = [uid.clone(), input.recipient_id.clone()];
    pair.sort();
    let interest_id = format!("{}:{}", pair[0], pair[1]);
    let interest = json!({
        "id": interest_id,
        "sender_id": uid,
        "recipient_id": input.recipient_id,
        "status": "pending",
        "created_at": Utc::now().to_rfc3339(),
    });

    // 1. Transactionally transition interest with notification
    let notif_val = notification_value(&interest_id, "interest", &uid);
    let created = store
        .transition_with_notification(
            &interest_id,
            &uid,
            &input.recipient_id,
            None,
            interest.clone(),
            &input.recipient_id,
            &uid,
            notif_val,
        )
        .await?;

    if !created {
        let existing = store
            .get("interest", &interest_id)
            .await?
            .ok_or_else(missing)?;
        return Ok(existing);
    }

    // 2. Create NotificationItem for recipient
    let recipient_uuid = str_to_uuid(&input.recipient_id);
    let sender_profile = social_profile(service, &uid).await?;
    let sender_name = sender_profile
        .as_ref()
        .and_then(|p| p["display_name"].as_str())
        .unwrap_or("Someone");
    let notif_item = NotificationItem::new(
        recipient_uuid,
        "New Interest Received",
        format!("{sender_name} expressed interest in connecting with you!"),
    );

    // 3. Record OutboxEvent for interest.created
    let agg_uuid = str_to_uuid(&interest_id);
    let outbox_event = OutboxEvent::new(
        "interest",
        agg_uuid,
        "interest.created",
        json!({
            "interest_id": interest_id,
            "sender_id": uid,
            "recipient_id": input.recipient_id,
            "status": "pending",
            "created_at": Utc::now().to_rfc3339(),
        }),
    );

    // 4. Transactionally commit notification and outbox event
    record_notification_and_outbox(store, &notif_item, &outbox_event).await?;

    // 5. Fanout realtime message if configured
    if let Some(ref rt) = service.realtime {
        let channel = format!("user:{}", input.recipient_id);
        let msg = serde_json::to_string(&json!({
            "type": "notification",
            "event": "interest.created",
            "event_type": "interest.created",
            "kind": "interest",
            "id": notif_item.id,
            "interest_id": interest_id,
            "actor_id": uid,
            "sender_id": uid,
            "recipient_id": input.recipient_id,
            "title": notif_item.title,
            "body": notif_item.body,
            "created_at": notif_item.created_at,
            "notification": notif_item,
            "data": notif_item,
        }))
        .unwrap_or_default();
        let _ = rt.fanout(&channel, &msg).await;
    }

    Ok(interest)
}

fn notification_value(interest: &str, kind: &str, actor: &str) -> Value {
    json!({
        "id": format!("{interest}:{kind}"),
        "kind": kind,
        "actor_id": actor,
        "interest_id": interest,
        "created_at": Utc::now().to_rfc3339(),
    })
}

pub async fn interests(service: &Services, token: Option<&str>) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    let mut output = vec![];
    for mut i in store.participant_records("interest", &uid).await? {
        let a = i["sender_id"].as_str().unwrap_or("");
        let b = i["recipient_id"].as_str().unwrap_or("");
        if (a == uid || b == uid) && !blocked(store, a, b).await? {
            if let Some(profile) = social_profile(service, a).await? {
                i["sender_profile"] = profile;
            }
            output.push(i);
        }
    }
    Ok(json!({"interests":output}))
}

#[derive(Deserialize)]
pub struct Respond {
    pub accept: bool,
}

pub async fn interest_respond(
    service: &Services,
    token: Option<&str>,
    iid: String,
    input: Respond,
) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    let existing = store.get("interest", &iid).await?.ok_or_else(missing)?;
    let interest: Interest =
        serde_json::from_value(existing.clone()).map_err(|_| invalid("Invalid interest"))?;
    if interest.recipient_id != uid || blocked(store, &uid, &interest.sender_id).await? {
        return Err(denied());
    }
    if interest.status != "pending" {
        return Err(AppError(
            ErrorKind::Conflict,
            "Interest has already been answered".into(),
        ));
    }
    let status_str = if input.accept { "accepted" } else { "rejected" };
    let mut next = existing.clone();
    next["status"] = json!(status_str);

    // 1. Transactionally transition interest
    if !store
        .transition_with_notification(
            &iid,
            &interest.sender_id,
            &uid,
            Some(existing),
            next.clone(),
            &interest.sender_id,
            &uid,
            notification_value(&iid, status_str, &uid),
        )
        .await?
    {
        return Err(AppError(
            ErrorKind::Conflict,
            "Interest was already answered".into(),
        ));
    }

    if input.accept {
        let responder_profile = store.get("profile", &uid).await.ok().flatten();
        let responder_name = responder_profile
            .as_ref()
            .and_then(|p| p["display_name"].as_str())
            .unwrap_or("Your match");

        let sender_profile = store
            .get("profile", &interest.sender_id)
            .await
            .ok()
            .flatten();
        let sender_name = sender_profile
            .as_ref()
            .and_then(|p| p["display_name"].as_str())
            .unwrap_or("Your match");

        // 2. Create NotificationItem for BOTH users
        let sender_uuid = str_to_uuid(&interest.sender_id);
        let notif_sender = NotificationItem::new(
            sender_uuid,
            "Match Accepted!",
            format!("{responder_name} accepted your match! You can now start chatting."),
        );

        let recipient_uuid = str_to_uuid(&uid);
        let notif_recipient = NotificationItem::new(
            recipient_uuid,
            "Match Accepted!",
            format!("You are now matched with {sender_name}! Say hello."),
        );

        // 3. Record OutboxEvent for match.accepted
        let agg_uuid = str_to_uuid(&iid);
        let outbox_event = OutboxEvent::new(
            "match",
            agg_uuid,
            "match.accepted",
            json!({
                "interest_id": iid,
                "user1": interest.sender_id,
                "user2": uid,
                "status": "accepted",
                "accepted_at": Utc::now().to_rfc3339(),
            }),
        );

        // 4. Commit notifications and outbox event
        record_notification_and_outbox(store, &notif_sender, &outbox_event).await?;
        let notif_recipient_val = serde_json::to_value(&notif_recipient).unwrap_or_default();
        let _ = store
            .put(
                "notification_item",
                &notif_recipient.id.to_string(),
                &uid,
                "",
                notif_recipient_val,
            )
            .await;

        // 5. Fanout realtime message if configured
        if let Some(ref rt) = service.realtime {
            let msg1 = serde_json::to_string(&json!({
                "type": "notification",
                "event": "match.accepted",
                "event_type": "match.accepted",
                "kind": "accepted",
                "id": notif_sender.id,
                "interest_id": iid,
                "actor_id": uid,
                "title": notif_sender.title,
                "body": notif_sender.body,
                "created_at": notif_sender.created_at,
                "notification": notif_sender,
                "data": notif_sender,
            }))
            .unwrap_or_default();
            let _ = rt
                .fanout(&format!("user:{}", interest.sender_id), &msg1)
                .await;

            let msg2 = serde_json::to_string(&json!({
                "type": "notification",
                "event": "match.accepted",
                "event_type": "match.accepted",
                "kind": "accepted",
                "id": notif_recipient.id,
                "interest_id": iid,
                "actor_id": interest.sender_id,
                "title": notif_recipient.title,
                "body": notif_recipient.body,
                "created_at": notif_recipient.created_at,
                "notification": notif_recipient,
                "data": notif_recipient,
            }))
            .unwrap_or_default();
            let _ = rt.fanout(&format!("user:{}", uid), &msg2).await;
        }
    }

    Ok(next)
}

fn read_marker_key(user_id: &str, conversation_id: &str) -> String {
    format!("{user_id}:{conversation_id}")
}

async fn conversation_read_at(
    store: &dyn Repository,
    user_id: &str,
    conversation_id: &str,
) -> Option<String> {
    store
        .get(
            "conversation_read",
            &read_marker_key(user_id, conversation_id),
        )
        .await
        .ok()
        .flatten()
        .and_then(|value| value["read_at"].as_str().map(str::to_owned))
}

async fn conversation_access(
    store: &dyn Repository,
    uid: &str,
    iid: &str,
) -> Result<Interest, AppError> {
    let i: Interest =
        serde_json::from_value(store.get("interest", iid).await?.ok_or_else(missing)?)
            .map_err(|_| invalid("Invalid conversation"))?;
    if i.status != "accepted"
        || (i.sender_id != uid && i.recipient_id != uid)
        || blocked(store, &i.sender_id, &i.recipient_id).await?
    {
        return Err(denied());
    }
    Ok(i)
}

pub async fn conversations(service: &Services, token: Option<&str>) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    let mut output = vec![];
    for value in store.participant_records("interest", &uid).await? {
        let i: Interest = serde_json::from_value(value).map_err(|_| invalid("Invalid interest"))?;
        if i.status == "accepted"
            && (i.sender_id == uid || i.recipient_id == uid)
            && !blocked(store, &i.sender_id, &i.recipient_id).await?
        {
            let other = if i.sender_id == uid {
                &i.recipient_id
            } else {
                &i.sender_id
            };
            let name = social_profile(service, other)
                .await?
                .and_then(|p| p["display_name"].as_str().map(str::to_owned))
                .unwrap_or_else(|| "Member".into());

            let mut messages = store.list("message", Some(&i.id)).await?;
            messages.sort_by(|a, b| {
                a["created_at"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["created_at"].as_str().unwrap_or(""))
                    .then(
                        a["id"]
                            .as_str()
                            .unwrap_or("")
                            .cmp(b["id"].as_str().unwrap_or("")),
                    )
            });
            let last = messages.last();
            let last_message = last.and_then(|m| m["body"].as_str()).map(str::to_owned);
            let last_message_at = last
                .and_then(|m| m["created_at"].as_str())
                .map(str::to_owned);
            let last_sender_id = last
                .and_then(|m| m["sender_id"].as_str())
                .map(str::to_owned);

            let own_read_at = conversation_read_at(store, &uid, &i.id).await;
            let other_read_at = conversation_read_at(store, other, &i.id).await;
            let unread_count = messages
                .iter()
                .filter(|m| m["sender_id"].as_str() != Some(uid.as_str()))
                .filter(|m| match own_read_at.as_deref() {
                    Some(read_at) => m["created_at"].as_str().unwrap_or("") > read_at,
                    None => true,
                })
                .count();

            output.push(json!({
                "id": i.id,
                "other_user_id": other,
                "other_name": name,
                "last_message": last_message,
                "last_message_at": last_message_at,
                "last_sender_id": last_sender_id,
                "unread_count": unread_count,
                "other_last_read_at": other_read_at,
            }));
        }
    }
    Ok(json!({"conversations":output}))
}

pub async fn conversation_read(service: &Services, token: Option<&str>, iid: String) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    let conv = conversation_access(store, &uid, &iid).await?;
    let other = if conv.sender_id == uid {
        &conv.recipient_id
    } else {
        &conv.sender_id
    };
    let read_at = Utc::now().to_rfc3339();
    store
        .put(
            "conversation_read",
            &read_marker_key(&uid, &iid),
            &uid,
            &iid,
            json!({"user_id": uid, "conversation_id": iid, "read_at": read_at}),
        )
        .await?;

    if let Some(ref rt) = service.realtime {
        let payload = serde_json::to_string(&json!({
            "type": "conversation",
            "event": "conversation.read",
            "event_type": "conversation.read",
            "kind": "read",
            "conversation_id": iid,
            "reader_id": uid,
            "read_at": read_at,
        }))
        .unwrap_or_default();
        let _ = rt.fanout(&format!("user:{}", other), &payload).await;
    }

    Ok(json!({"conversation_id": iid, "read_at": read_at, "status": "ok"}))
}

pub async fn messages(service: &Services, token: Option<&str>, iid: String) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    conversation_access(store, &uid, &iid).await?;
    let mut messages = store.list("message", Some(&iid)).await?;
    messages.sort_by(|a, b| a["created_at"].as_str().cmp(&b["created_at"].as_str()));
    Ok(json!({"messages":messages}))
}

#[derive(Deserialize)]
pub struct MessageBody {
    pub body: String,
}

pub async fn message_create(
    service: &Services,
    token: Option<&str>,
    iid: String,
    input: MessageBody,
) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    let conv = conversation_access(store, &uid, &iid).await?;
    let body = input.body.trim();
    if body.is_empty() || body.len() > 4000 {
        return Err(invalid("Message must contain 1–4000 bytes"));
    }
    let mid = id();
    let msg = json!({
        "id": mid,
        "conversation_id": iid,
        "sender_id": uid,
        "body": body,
        "created_at": Utc::now().to_rfc3339()
    });
    store.put("message", &mid, &iid, &uid, msg.clone()).await?;

    let recipient_id = if conv.sender_id == uid {
        &conv.recipient_id
    } else {
        &conv.sender_id
    };

    let sender_profile = social_profile(service, &uid).await?;
    let sender_name = sender_profile
        .as_ref()
        .and_then(|p| p["display_name"].as_str())
        .unwrap_or("Someone");

    // 1. Create NotificationItem for recipient
    let recipient_uuid = str_to_uuid(recipient_id);
    let preview = if body.chars().count() > 60 {
        let truncated: String = body.chars().take(60).collect();
        format!("{truncated}...")
    } else {
        body.to_string()
    };
    let notif_item = NotificationItem::new(
        recipient_uuid,
        format!("New message from {sender_name}"),
        preview,
    );

    // 2. Record OutboxEvent for message.sent
    let msg_uuid = str_to_uuid(&mid);
    let outbox_event = OutboxEvent::new(
        "message",
        msg_uuid,
        "message.sent",
        json!({
            "message_id": mid,
            "conversation_id": iid,
            "sender_id": uid,
            "recipient_id": recipient_id,
            "body": body,
            "created_at": Utc::now().to_rfc3339(),
        }),
    );

    // 3. Commit notification and outbox event + legacy notification record for /v1/notifications
    record_notification_and_outbox(store, &notif_item, &outbox_event).await?;
    let record_notif = json!({
        "id": notif_item.id.to_string(),
        "kind": "message",
        "actor_id": uid,
        "interest_id": iid,
        "conversation_id": iid,
        "message_id": mid,
        "title": notif_item.title,
        "body": notif_item.body,
        "created_at": notif_item.created_at.to_rfc3339(),
    });
    let _ = store
        .put(
            "notification",
            &notif_item.id.to_string(),
            recipient_id,
            &uid,
            record_notif,
        )
        .await;

    // 4. Fanout realtime message to both participants so every open session stays in sync.
    if let Some(ref rt) = service.realtime {
        let payload = serde_json::to_string(&json!({
            "type": "message",
            "event": "message.sent",
            "event_type": "message.sent",
            "kind": "message",
            "id": mid,
            "conversation_id": iid,
            "sender_id": uid,
            "recipient_id": recipient_id,
            "body": body,
            "created_at": msg["created_at"],
            "message": msg,
            "notification": notif_item,
            "data": msg,
        }))
        .unwrap_or_default();
        let _ = rt.fanout(&format!("user:{}", recipient_id), &payload).await;
        let _ = rt.fanout(&format!("user:{}", uid), &payload).await;
    }

    Ok(msg)
}

#[derive(Deserialize)]
pub struct Block {
    pub user_id: String,
}

pub async fn block(service: &Services, token: Option<&str>, input: Block) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    if uid == input.user_id {
        return Err(invalid("Cannot block yourself"));
    }
    store
        .put(
            "block",
            &format!("{}:{}", uid, input.user_id),
            &uid,
            &input.user_id,
            json!({"user_id":uid,"blocked_id":input.user_id}),
        )
        .await?;
    Ok(json!({"blocked":true}))
}
