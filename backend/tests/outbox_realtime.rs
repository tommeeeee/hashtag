use async_trait::async_trait;
use hastag_api::{
    application::ports::{EventBusPort, OutboxStorePort, RealtimeFanoutPort},
    composition::{poll_unprocessed_outbox_events, process_single_outbox_event},
    domain::{entities::OutboxEvent, error::DomainError},
    store::Store,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use uuid::Uuid;
struct Bus;
#[async_trait]
impl EventBusPort for Bus {
    async fn publish(&self, _: &str, _: &str, _: &[u8]) -> Result<(), DomainError> {
        Ok(())
    }
}
struct Fanout {
    fail: AtomicBool,
    calls: Mutex<Vec<(String, Value)>>,
}
#[async_trait]
impl RealtimeFanoutPort for Fanout {
    async fn fanout(&self, channel: &str, message: &str) -> Result<(), DomainError> {
        if self.fail.swap(false, Ordering::SeqCst) {
            return Err(DomainError::storage("Redis temporarily unavailable"));
        }
        self.calls
            .lock()
            .unwrap()
            .push((channel.into(), serde_json::from_str(message).unwrap()));
        Ok(())
    }
}
#[tokio::test]
async fn redis_failure_keeps_the_outbox_pending_and_retry_targets_only_the_two_participants() {
    let store = Store::connect("sqlite::memory:").await.unwrap();
    let sender = Uuid::new_v4();
    let recipient = Uuid::new_v4();
    let message = Uuid::new_v4();
    let event = OutboxEvent::new(
        "message",
        message,
        "message.sent",
        json!({"message_id":message,"sender_id":sender,"recipient_id":recipient,"conversation_id":"room","body":"hello"}),
    );
    OutboxStorePort::enqueue_outbox_event(&store, &event)
        .await
        .unwrap();
    let fanout = Fanout {
        fail: AtomicBool::new(true),
        calls: Mutex::new(Vec::new()),
    };
    assert!(
        process_single_outbox_event(&store.db, &event, &Bus, &fanout)
            .await
            .is_err()
    );
    assert!(poll_unprocessed_outbox_events(&store.db, 10)
        .await
        .unwrap()
        .iter()
        .any(|pending| pending.id == event.id));
    process_single_outbox_event(&store.db, &event, &Bus, &fanout)
        .await
        .unwrap();
    assert!(!poll_unprocessed_outbox_events(&store.db, 10)
        .await
        .unwrap()
        .iter()
        .any(|pending| pending.id == event.id));
    let calls = fanout.calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    for (channel, envelope) in calls.iter() {
        assert!([format!("user:{sender}"), format!("user:{recipient}")].contains(channel));
        assert_eq!(envelope["event_type"], "message.sent");
        assert_eq!(envelope["payload"]["message_id"], message.to_string());
    }
}
