# Private realtime chat

The application currently runs HTTP and WebSocket in one deployment, with isolated transport modules. A second API instance uses the same PostgreSQL/Redis and can own either participant's socket. A future dedicated gateway can reuse these adapters without moving chat authorization or persistence into the connection layer.

- `backend/src/presentation/http/handlers/ws/mod.rs`: upgrade and first-frame token authentication.
- `ws/session.rs`: connection lifecycle, heartbeat, bounded per-session queue and recovery.
- `ws/commands.rs`: typed commands delegated to application use cases.
- `ws/catchup.rs`: owner-scoped structured notification replay.
- `backend/src/presentation/http/realtime_hub.rs`: exact `user:<UUID>` routing to that user's sessions.
- `mobile/src/lib/realtime.tsx`: one shared connection and inbox state for the bell, Chat, Connections and History.

## Traffic and authorization

HTTP loads the initial inbox and a conversation's saved history; reconnect performs one recovery snapshot. Interest acceptance, blocking and marking notifications read remain ordinary HTTP actions. Chat sends and read receipts use only `message.send` and `conversation.read` WebSocket commands. There is no chat POST fallback or interval-based inbox/messages polling in the UI. Legacy HTTP message endpoints remain compatible for existing integrations.

A browser authenticates with the first `{ "type": "auth", "token": "<session-token>" }` frame. The frontend never places the token in a WebSocket URL. User IDs passed as query parameters, sender fields or subscribe requests do not select a user's private stream. Commands revalidate the session, accepted conversation membership and both directions of blocking through the shared application use cases.

Redis publishes private message events to `user:<sender-id>` and `user:<recipient-id>`. Each backend has a process-wide `user:*` Redis subscriber, then routes each event to the exact destination user's bounded socket queues. That internal pattern subscription does not subscribe browsers to other users. Wildcard/generic channels are rejected by the private socket hub. With four or fewer replicas this one wildcard subscription per replica is intentionally cheaper than churning 10,000 exact Redis subscriptions. Revisit exact-channel subscription only when measured Redis fanout amplification dominates CPU.

## Delivery

Each command has a UUID `request_id`; a sent message persists it as `client_message_id`. Its canonical server ID is derived from the authenticated sender, conversation and client ID. PostgreSQL's compound record key arbitrates concurrent retries: the same command ID returns the existing message; reusing it for different text conflicts. Identical text sent with a new ID remains a separate message.

The sender gets `message.ack` after the application write. Failures get `command.error`; interrupted/unconfirmed sends remain visible with Retry, which keeps the same client ID. The UI replaces optimistic messages by ID, deduplicates live/outbox repeats, retains newer drafts, and marks a conversation read only while its thread is visible and the app is active.

The outbox retains pending events when Redis publishing fails. When both direct private publishes succeed, `realtime_delivered` lets the relay publish Kafka but skip duplicate Redis fanout; otherwise the relay retries every intended destination before marking the event processed. Delivery is at least once; clients deduplicate by the stable message ID. A slow socket whose bounded queue fills is closed for reconnect/catch-up instead of silently dropping frames while appearing connected. Servers ping every 25 seconds and close idle sessions after 75 seconds; command work is capped at eight in-flight tasks per socket so database latency cannot stall heartbeats.

## Verification

- `backend/tests/websocket_chat.rs`: real local WS server, two participants, third-party denial, spoofed URL user ID, durable retry, distinct repeated text, read receipts, notification ownership and blocking on existing sockets.
- `backend/tests/realtime_isolation.rs`: exact user routing, wildcard rejection, multiple sessions and slow-session eviction.
- `backend/tests/outbox_realtime.rs`: failed Redis publish remains pending; retry targets only the two participants with typed replay envelopes.
- `mobile/src/lib/__tests__/realtime.test.mjs`: no HTTP polling/send fallback, duplicate frames, timeout/retry, draft retention, reconnect recovery, notification actor identity and native command IDs.

The integration tests bind a loopback port and need permission to do so in a restricted sandbox. The local synthetic-user cross-replica check writes its result to ignored `.tmp/websocket-redis-report.json` and does not store session tokens in that report.
