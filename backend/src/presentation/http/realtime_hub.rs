//! Exact per-user routing. Generic topics and wildcard broadcasts never reach private sockets.
use std::sync::OnceLock;

const HUB_SHARDS: usize = 64;
struct Client {
    tx: tokio::sync::mpsc::Sender<String>,
    cancel: Option<tokio::sync::watch::Sender<bool>>,
}
type HubShard = std::sync::RwLock<std::collections::HashMap<String, Vec<Client>>>;

static REALTIME_HUB: OnceLock<Vec<HubShard>> = OnceLock::new();

fn get_hub() -> &'static [HubShard] {
    REALTIME_HUB.get_or_init(|| {
        (0..HUB_SHARDS)
            .map(|_| std::sync::RwLock::new(std::collections::HashMap::new()))
            .collect()
    })
}

fn shard_index(user_id: &str) -> usize {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    user_id.hash(&mut hasher);
    (hasher.finish() as usize) % HUB_SHARDS
}

/// Registers a user's WebSocket outbound channel in the O(1) sharded realtime hub.
pub fn register_realtime_client(user_id: &str, tx: tokio::sync::mpsc::Sender<String>) {
    register(user_id, tx, None);
}

/// Registers a socket with an eviction signal used by the per-user connection cap.
pub(crate) fn register_controlled_realtime_client(
    user_id: &str,
    tx: tokio::sync::mpsc::Sender<String>,
    cancel: tokio::sync::watch::Sender<bool>,
) {
    register(user_id, tx, Some(cancel));
}

fn register(
    user_id: &str,
    tx: tokio::sync::mpsc::Sender<String>,
    cancel: Option<tokio::sync::watch::Sender<bool>>,
) {
    let shard = &get_hub()[shard_index(user_id)];
    if let Ok(mut guard) = shard.write() {
        let senders = guard.entry(user_id.to_owned()).or_default();
        senders.retain(|client| !client.tx.is_closed());
        let max_sockets = std::env::var("WS_MAX_SOCKETS_PER_USER")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(5)
            .max(1);
        while senders.len() >= max_sockets {
            // Dropping the hub's oldest sender closes that session's receiver; the session
            // exits and the client reconnects instead of consuming unbounded per-user slots.
            let evicted = senders.remove(0);
            if let Some(cancel) = evicted.cancel {
                let _ = cancel.send(true);
            }
        }
        senders.push(Client { tx, cancel });
    }
}

/// Cleans up closed WebSocket outbound channels for a user when a socket disconnects.
pub fn unregister_realtime_client(user_id: &str) {
    let shard = &get_hub()[shard_index(user_id)];
    if let Ok(mut guard) = shard.write() {
        if let Some(senders) = guard.get_mut(user_id) {
            senders.retain(|client| !client.tx.is_closed());
            if senders.is_empty() {
                guard.remove(user_id);
            }
        }
    }
}

/// Dispatches a realtime event in O(1) to the target user's sockets without waking unrelated sockets.
pub fn dispatch_realtime_event(target: &str, message: &str) {
    // Private socket traffic has one exact authenticated user destination.
    // Wildcards, generic event topics and arbitrary client-selected channels cannot fan out.
    let Some(uid) = target.strip_prefix("user:") else {
        return;
    };
    if uuid::Uuid::parse_str(uid).is_err() {
        return;
    }
    let shard = &get_hub()[shard_index(uid)];
    let mut evicted = Vec::new();
    if let Ok(guard) = shard.read() {
        if let Some(senders) = guard.get(uid) {
            for client in senders {
                match client.tx.try_send(message.to_owned()) {
                    Ok(()) => {}
                    Err(tokio::sync::mpsc::error::TrySendError::Full(_)) => {
                        tracing::warn!(user_id = %uid, "WebSocket queue full; reconnect required for catch-up");
                        evicted.push(client.tx.clone());
                    }
                    Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => {
                        evicted.push(client.tx.clone());
                    }
                }
            }
        }
    }
    if !evicted.is_empty() {
        if let Ok(mut guard) = shard.write() {
            if let Some(senders) = guard.get_mut(uid) {
                senders.retain(|client| {
                    !client.tx.is_closed()
                        && !evicted.iter().any(|old| old.same_channel(&client.tx))
                });
                if senders.is_empty() {
                    guard.remove(uid);
                }
            }
        }
    }
}
