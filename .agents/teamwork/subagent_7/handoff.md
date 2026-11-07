# Handoff Report — Subagent 7 (HTTP & WebSocket Realtime Gateway)

## 1. Observation
- File modified: `backend/src/presentation/http.rs`.
- No other files were modified in accordance with strict file boundaries.
- Cargo check run: `cargo check --manifest-path backend/Cargo.toml --lib`.
- Output showed `backend/src/presentation/http.rs` compiled cleanly with zero errors and zero warnings.
- The endpoints exposed in `backend/src/presentation/http.rs`:
  * `POST /api/auth/otp/request` (aliased to `/v1/auth/otp/request`)
  * `POST /api/auth/otp/verify` (aliased to `/v1/auth/otp/verify`)
  * `GET /api/notifications`
  * `POST /api/notifications/read` (aliased to `/v1/notifications/read`)
  * `GET /ws` WebSocket endpoint with reconnect catch-up and Redis Pub/Sub forwarding.

## 2. Logic Chain
- Phone + OTP Authentication:
  * `otp_request`: Parses `OtpRequestInput { phone }`, validates and normalizes phone into E.164 format. Enforces a 60-second cooldown per phone number and an hourly request limit (max 5 requests per hour). Generates a cryptographically random 6-digit OTP code, logs `[OTP MOCK] Sent OTP <code> to <phone>` to stdout/stderr for dev/test environments, and sets a 300-second TTL. Returns `{ "status": "sent", "cooldown_sec": 60 }`.
  * `otp_verify`: Parses `OtpVerifyInput { phone, code }`, validates the 6-digit format, and checks against stored OTP challenges. Increments attempt counts and locks out the challenge after 5 failed attempts. On match, atomically invalidates the challenge ensuring single-use verification. Locates or creates the user in `phone_account`, generates a secure session token with 7-day TTL, and returns `{ "token": "...", "user": { "id": "...", "phone": "..." } }`.
  * Dual-layer storage: Both request and verify check Redis if accessible, and gracefully fall back to repository-backed storage (`otp`, `otp_cooldown`, `otp_hourly`) when Redis is not running (e.g. SQLite unit/integration test runs).
- Notification Endpoints:
  * `notifications_get`: Authenticates the caller via Bearer token, accepts `since` and `limit` query parameters, filters out notifications from blocked users, and filters by cursor/timestamp. Returns a `Vec<NotificationItem>` containing `id`, `user_id`, `title`, `body`, `read_at`, and `created_at`.
  * `notifications_read`: Authenticates the caller, takes `NotificationReadInput { ids: Vec<String> }`, and updates `read_at = Utc::now()` on all matching notifications owned by the user. Returns `{ "status": "ok", "marked": <count> }`.
- Upgraded `/ws` WebSocket Gateway:
  * Authenticates connecting clients via Bearer token in the `Authorization` header or query parameters (`token` or `access_token`). Unauthenticated requests are rejected with HTTP 401 Unauthorized before upgrade.
  * Reconnection catch-up: Accepts `last_seen`, `since`, or `cursor` query parameters on connect. If provided, queries missed notifications from the store where `created_at > last_seen && read_at.is_none()` and immediately pushes them over the socket as `{ "type": "catch_up", "notifications": [...] }`.
  * Redis Pub/Sub & In-Process Fanout: Subscribes to Redis Pub/Sub channels `user:{user_id}`, `channel:{user_id}`, and `{user_id}` via a background thread with non-blocking read timeouts, as well as an in-process broadcast channel (`get_realtime_sender()`). Forwards all incoming realtime messages directly to the client over the WebSocket.
  * Handles client WebSocket text frames, responds to `ping` messages with `{"type":"pong"}`, responds to ping frames with pong frames, and cleans up tasks gracefully on close.

## 3. Caveats
- Redis connectivity assumes standard environment variable `REDIS_URL` or defaults to `redis://127.0.0.1:6379`. Fallback repository storage is active when Redis is offline.
- Any background thread polling Redis uses a 500ms read timeout to ensure prompt cancellation when the client WebSocket disconnects.

## 4. Conclusion
- Subagent 7 has fully implemented all requirements for Phone+OTP authentication endpoints, notification listing and marking-as-read endpoints, and the upgraded `/ws` WebSocket gateway with authentication, Redis Pub/Sub fanout, and reconnect catch-up in `backend/src/presentation/http.rs`.
- `backend/src/presentation/http.rs` compiles with zero errors and zero warnings.

## 5. Verification Method
- Run `cargo check --manifest-path backend/Cargo.toml --lib` to verify that `http.rs` compiles cleanly.
- Inspect `backend/src/presentation/http.rs` routes (lines 58-85) and handlers (lines 220-890) for verification of genuine logic.
