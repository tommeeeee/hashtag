//! Social use cases: interests, conversations, messages, and blocks.

use super::super::ports::{MessageCursor, Repository};
use super::super::services::{
    support::{blocked, denied, id, invalid, missing, str_to_uuid, user},
    AppResult, Services,
};
use super::notifications::record_notification_and_outbox;
use super::profile::{format_social_profile, social_profile};
use crate::domain::{
    entities::{Interest, NotificationItem, OutboxEvent},
    error::{AppError, ErrorKind},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
pub struct Recipient {
    pub recipient_id: String,
}

#[tracing::instrument(
    skip(service, token, input),
    fields(user_id = tracing::field::Empty, recipient_id = %input.recipient_id)
)]
pub async fn interest_create(
    service: &Services,
    token: Option<&str>,
    input: Recipient,
) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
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

    let sender_profile = social_profile(service, &uid).await?;
    let sender_name = sender_profile
        .as_ref()
        .and_then(|p| p["display_name"].as_str())
        .unwrap_or("Someone");

    // 1. Transactionally transition interest with notification
    let mut notif_val = notification_value(&interest_id, "interest", &uid);
    notif_val["actor_name"] = json!(sender_name);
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
    let mut notif_item = NotificationItem::new(
        recipient_uuid,
        "New Interest Received",
        format!("{sender_name} expressed interest in connecting with you!"),
    );
    notif_item.id = str_to_uuid(&format!("{interest_id}:interest"));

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
    tracing::info!(interest_id = %interest_id, "Interest created");

    // 5. Fanout realtime message if configured
    if let Some(ref rt) = service.realtime {
        let channel = format!("user:{}", input.recipient_id);
        let msg = serde_json::to_string(&json!({
            "type": "notification",
            "event": "interest.created",
            "event_type": "interest.created",
            "kind": "interest",
            "id": format!("{interest_id}:interest"),
            "interest_id": interest_id,
            "actor_name": sender_name,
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

async fn blocked_peers_set(store: &dyn Repository, uid: &str) -> Result<HashSet<String>, AppError> {
    let mut set = HashSet::new();
    for record in store.participant_records("block", uid).await? {
        for key in ["user_id", "blocked_id", "owner", "peer"] {
            if let Some(peer) = record[key].as_str() {
                if peer != uid {
                    set.insert(peer.to_owned());
                }
            }
        }
    }
    Ok(set)
}

async fn batch_social_profiles(
    store: &dyn Repository,
    uids: &[String],
) -> Result<HashMap<String, Value>, AppError> {
    if uids.is_empty() {
        return Ok(HashMap::new());
    }
    let personas = store.get_many("persona", uids).await?;
    let details = store.get_many("profile_details", uids).await?;
    let missing_uids: Vec<String> = uids
        .iter()
        .filter(|id| !personas.contains_key(*id))
        .cloned()
        .collect();
    let profiles = if missing_uids.is_empty() {
        HashMap::new()
    } else {
        store.get_many("profile", &missing_uids).await?
    };
    let mut resolved = HashMap::with_capacity(uids.len());
    for id in uids {
        if let Some(val) =
            format_social_profile(id, personas.get(id), profiles.get(id), details.get(id))?
        {
            resolved.insert(id.clone(), val);
        }
    }
    Ok(resolved)
}

#[tracing::instrument(skip(service, token), fields(user_id = tracing::field::Empty))]
pub async fn interests(service: &Services, token: Option<&str>) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let records = store.participant_records("interest", &uid).await?;
    let blocked_peers = blocked_peers_set(store, &uid).await?;

    let mut eligible = Vec::with_capacity(records.len());
    let mut participant_ids = HashSet::new();
    for i in records {
        let a = i["sender_id"].as_str().unwrap_or("");
        let b = i["recipient_id"].as_str().unwrap_or("");
        let peer = if a == uid { b } else { a };
        if (a == uid || b == uid) && !blocked_peers.contains(peer) {
            participant_ids.insert(a.to_owned());
            participant_ids.insert(b.to_owned());
            eligible.push(i);
        }
    }

    let profiles =
        batch_social_profiles(store, &participant_ids.into_iter().collect::<Vec<_>>()).await?;
    let mut output = Vec::with_capacity(eligible.len());
    for mut i in eligible {
        for (id_key, profile_key) in [
            ("sender_id", "sender_profile"),
            ("recipient_id", "recipient_profile"),
        ] {
            if let Some(profile) = i[id_key].as_str().and_then(|id| profiles.get(id)) {
                i[profile_key] = profile.clone();
            }
        }
        output.push(i);
    }
    Ok(json!({"interests":output}))
}

#[derive(Deserialize)]
pub struct Respond {
    pub accept: bool,
}

#[tracing::instrument(
    skip(service, token, input),
    fields(user_id = tracing::field::Empty, interest_id = %iid, accept = input.accept)
)]
pub async fn interest_respond(
    service: &Services,
    token: Option<&str>,
    iid: String,
    input: Respond,
) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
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
    next["responded_at"] = json!(Utc::now().to_rfc3339());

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
    tracing::info!(status = status_str, "Interest responded");

    if input.accept {
        let responder_profile = social_profile(service, &uid).await?;
        let responder_name = responder_profile
            .as_ref()
            .and_then(|p| p["display_name"].as_str())
            .unwrap_or("Your match");

        let sender_profile = social_profile(service, &interest.sender_id).await?;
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

        // Keep the structured inbox and live notification on the same stable ID.
        let connected_id = format!("{iid}:connected");
        store.put("notification", &connected_id, &uid, &interest.sender_id, json!({
            "id": connected_id, "kind":"accepted", "actor_id":interest.sender_id,
            "actor_name":sender_name, "interest_id":iid, "conversation_id":iid,
            "title":"You’re connected", "body":format!("You and {sender_name} can now chat."),
            "created_at":notif_recipient.created_at.to_rfc3339(),
        })).await?;

        // 5. Fanout realtime message if configured
        if let Some(ref rt) = service.realtime {
            let msg1 = serde_json::to_string(&json!({
                "type": "notification",
                "event": "match.accepted",
                "event_type": "match.accepted",
                "kind": "accepted",
                "id": format!("{iid}:accepted"),
                "interest_id": iid,
                "actor_name": responder_name,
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
                "id": format!("{iid}:connected"),
                "interest_id": iid,
                "actor_name": sender_name,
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

#[tracing::instrument(skip(service, token), fields(user_id = tracing::field::Empty))]
pub async fn conversations(service: &Services, token: Option<&str>) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let raw_interests = store.participant_records("interest", &uid).await?;
    let blocked_peers = blocked_peers_set(store, &uid).await?;

    let mut accepted = Vec::new();
    let mut other_ids = Vec::new();
    let mut seen_others = HashSet::new();
    let mut conv_ids = Vec::new();
    let mut read_keys = Vec::new();

    for value in raw_interests {
        let i: Interest = serde_json::from_value(value).map_err(|_| invalid("Invalid interest"))?;
        if i.status == "accepted" && (i.sender_id == uid || i.recipient_id == uid) {
            let other = if i.sender_id == uid {
                &i.recipient_id
            } else {
                &i.sender_id
            };
            if !blocked_peers.contains(other) {
                if seen_others.insert(other.clone()) {
                    other_ids.push(other.clone());
                }
                conv_ids.push(i.id.clone());
                read_keys.push(read_marker_key(&uid, &i.id));
                read_keys.push(read_marker_key(other, &i.id));
                accepted.push(i);
            }
        }
    }

    let profiles = batch_social_profiles(store, &other_ids).await?;
    let last_messages = store.conversation_last_messages(&conv_ids).await?;
    let read_markers = store.get_many("conversation_read", &read_keys).await?;

    // Own read-marker timestamps feed one bounded unread aggregation instead of loading
    // every message of every conversation into memory.
    let mut read_at_by_conv = HashMap::with_capacity(conv_ids.len());
    for conv in &conv_ids {
        if let Some(read_at) = read_markers
            .get(&read_marker_key(&uid, conv))
            .and_then(|v| v["read_at"].as_str())
        {
            read_at_by_conv.insert(conv.clone(), read_at.to_owned());
        }
    }
    let unread_counts = store
        .conversation_unread_counts(&conv_ids, &uid, &read_at_by_conv)
        .await?;

    let mut output = Vec::with_capacity(accepted.len());
    for i in accepted {
        let other = if i.sender_id == uid {
            &i.recipient_id
        } else {
            &i.sender_id
        };
        let name = profiles
            .get(other)
            .and_then(|p| p["display_name"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "Member".into());

        let last = last_messages.get(&i.id);
        let last_message = last.and_then(|m| m["body"].as_str()).map(str::to_owned);
        let last_message_at = last
            .and_then(|m| m["created_at"].as_str())
            .map(str::to_owned);
        let last_sender_id = last
            .and_then(|m| m["sender_id"].as_str())
            .map(str::to_owned);

        let other_read_at = read_markers
            .get(&read_marker_key(other, &i.id))
            .and_then(|v| v["read_at"].as_str().map(str::to_owned));
        let unread_count = unread_counts.get(&i.id).copied().unwrap_or(0).min(99);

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
    Ok(json!({"conversations":output}))
}

#[tracing::instrument(
    skip(service, token),
    fields(user_id = tracing::field::Empty, conversation_id = %iid)
)]
pub async fn conversation_read(service: &Services, token: Option<&str>, iid: String) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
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
        let _ = rt.fanout(&format!("user:{}", uid), &payload).await;
    }

    Ok(json!({"conversation_id": iid, "read_at": read_at, "status": "ok"}))
}

/// Pagination input for conversation history, decoded from query params by the handler.
pub struct MessagePageRequest {
    pub limit: usize,
    pub before: Option<MessageCursor>,
    pub after: Option<MessageCursor>,
}

#[tracing::instrument(
    skip(service, token, page),
    fields(user_id = tracing::field::Empty, conversation_id = %iid, limit = page.limit)
)]
pub async fn messages(
    service: &Services,
    token: Option<&str>,
    iid: String,
    page: MessagePageRequest,
) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    conversation_access(store, &uid, &iid).await?;
    let limit = page.limit.clamp(1, 100);
    // Forward delta wins when both cursors are present (reconnect catch-up).
    let after = page.after.as_ref();
    let before = if after.is_some() {
        None
    } else {
        page.before.as_ref()
    };
    let forward = after.is_some();
    // Fetch one extra row to detect another page without a second round-trip.
    let mut rows = store
        .list_messages_page(&iid, before, after, limit + 1)
        .await?;
    let has_more = rows.len() > limit;
    if has_more {
        if forward {
            rows.pop();
        } else {
            rows.remove(0);
        }
    }
    let next_before = if !forward && has_more {
        rows.first()
            .and_then(MessageCursor::from_message)
            .map(|c| c.encode())
    } else {
        None
    };
    let next_after = rows
        .last()
        .and_then(MessageCursor::from_message)
        .map(|c| c.encode());
    Ok(json!({
        "messages": rows,
        "next_before": next_before,
        "next_after": next_after,
        "has_more": has_more,
    }))
}

#[derive(Deserialize)]
pub struct MessageBody {
    pub body: String,
    #[serde(default)]
    pub client_message_id: Option<String>,
}

#[tracing::instrument(
    skip(service, token, input),
    fields(
        user_id = tracing::field::Empty,
        conversation_id = %iid,
        body_bytes = input.body.len(),
        message_id = tracing::field::Empty,
    )
)]
pub async fn message_create(
    service: &Services,
    token: Option<&str>,
    iid: String,
    input: MessageBody,
) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
    let conv = conversation_access(store, &uid, &iid).await?;
    let body = input.body.trim();
    if body.is_empty() || body.len() > 4000 {
        return Err(invalid("Message must contain 1–4000 bytes"));
    }
    let mid = if let Some(ref client_id) = input.client_message_id {
        let client_id =
            uuid::Uuid::parse_str(client_id).map_err(|_| invalid("Invalid client message ID"))?;
        uuid::Uuid::new_v5(
            &uuid::Uuid::NAMESPACE_OID,
            format!("{uid}:{iid}:{client_id}").as_bytes(),
        )
        .to_string()
    } else {
        id()
    };
    tracing::Span::current().record("message_id", tracing::field::display(&mid));
    let msg = json!({
        "id": mid,
        "conversation_id": iid,
        "sender_id": uid,
        "body": body,
        "client_message_id": input.client_message_id,
        "created_at": Utc::now().to_rfc3339()
    });
    if !store
        .create("message", &mid, &iid, &uid, msg.clone())
        .await?
    {
        let existing = store.get("message", &mid).await?.ok_or_else(missing)?;
        if existing["body"] != msg["body"] {
            return Err(AppError(
                ErrorKind::Conflict,
                "Message ID already used for different content".into(),
            ));
        }
        return Ok(existing);
    }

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

    // 2. Commit the outbox before attempting live delivery. A crash at any later point leaves
    // a replayable event instead of a message visible on sockets without durable recovery.
    let msg_uuid = str_to_uuid(&mid);
    let outbox_event = OutboxEvent::new(
        "message",
        msg_uuid,
        "message.sent",
        json!({
            "message_id": mid,
            "client_message_id": msg["client_message_id"],
            "notification_id": notif_item.id,
            "actor_name": sender_name,
            "conversation_id": iid,
            "sender_id": uid,
            "recipient_id": recipient_id,
            "body": body,
            "created_at": msg["created_at"],
            "realtime_delivered": false,
        }),
    );
    record_notification_and_outbox(store, &notif_item, &outbox_event).await?;
    let _ = store
        .put(
            "notification",
            &notif_item.id.to_string(),
            recipient_id,
            &uid,
            record_notif.clone(),
        )
        .await;

    // 3. Direct Redis is the low-latency path. Only when both destinations succeed do we mark
    // the outbox so its relay publishes Kafka but skips duplicate Redis fanout. Marker failure
    // intentionally degrades to at-least-once delivery, which clients deduplicate by message ID.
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
            "notification": record_notif,
            "actor_name": sender_name,
            "data": msg,
        }))
        .unwrap_or_default();
        let recipient_sent = rt
            .fanout(&format!("user:{}", recipient_id), &payload)
            .await
            .is_ok();
        let sender_sent = rt.fanout(&format!("user:{}", uid), &payload).await.is_ok();
        if recipient_sent && sender_sent {
            let _ = store.mark_outbox_realtime_delivered(outbox_event.id).await;
        }
    }

    Ok(msg)
}

#[derive(Deserialize)]
pub struct Block {
    pub user_id: String,
}

#[tracing::instrument(
    skip(service, token, input),
    fields(user_id = tracing::field::Empty, blocked_id = %input.user_id)
)]
pub async fn block(service: &Services, token: Option<&str>, input: Block) -> AppResult {
    let store = service.repository.as_ref();
    let uid = user(store, token).await?;
    tracing::Span::current().record("user_id", tracing::field::display(&uid));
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
