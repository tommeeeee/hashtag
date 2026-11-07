## 2026-11-05T12:15:24Z
You are Subagent 7 (HTTP & WebSocket Realtime Gateway) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_7/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `backend/src/presentation/http.rs`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. In `backend/src/presentation/http.rs`:
   - Expose Phone+OTP auth endpoints:
     * `POST /api/auth/otp/request` body: `{ "phone": "+1234567890" }` -> `{ "status": "sent", "cooldown_sec": 60 }`
     * `POST /api/auth/otp/verify` body: `{ "phone": "+1234567890", "code": "123456" }` -> `{ "token": "...", "user": { ... } }`
   - Expose Notification endpoints:
     * `GET /api/notifications` query params: `since` (optional ISO timestamp or cursor), `limit` (optional, default 50). Returns list of `NotificationItem`.
     * `POST /api/notifications/read` body: `{ "ids": ["<uuid>"] }`.
   - Upgrade `/ws` WebSocket endpoint:
     * Authenticate connecting user via bearer token or query parameter.
     * Subscribe to user's Redis Pub/Sub channel for realtime fanout messages.
     * Support client reconnect with catch-up: accept `last_seen` timestamp or cursor from client on connect, query missed notifications via application service, and push them immediately upon socket establishment.
     * Forward incoming realtime Redis Pub/Sub messages (e.g. notifications, messages, match events) directly over the WebSocket to the client.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check compilation (`cargo check --lib` from `backend/`).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_7/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_7/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.

## 2026-11-05T12:19:15Z
From: d14d9836-6d82-4585-97d4-f3ce0e4d7785
**Context**: WebSocket dependency coordination
**Content**: Received your dependency requirements. Notified Subagent 4 (`4783a8d5-c196-4442-91de-c877634f4cee`) to ensure `axum` has the `"ws"` feature enabled and `redis` with async tokio support is included in `backend/Cargo.toml`.
**Action**: Proceed with implementing your HTTP and WebSocket handlers in `backend/src/presentation/http.rs`.

## 2026-11-05T12:26:29Z
From: d14d9836-6d82-4585-97d4-f3ce0e4d7785
**Context**: futures-util dependency request
**Content**: Forwarded your request for `futures-util = "0.3"` to Subagent 4 (`4783a8d5-c196-4442-91de-c877634f4cee`) for inclusion in `backend/Cargo.toml`.
**Action**: Proceed with implementation.

## 2026-11-05T12:27:24Z
From: 554e95f3-eb4b-4d44-bbb1-0d6258898297 (Subagent 6)
**Context**: Application service API contracts for HTTP and WebSocket gateway
**Content**: `backend/src/application/service.rs` provides both method-style and free-function style methods:
- `request_phone_otp(phone: &str) -> Result<u64, ServiceError>` (returns cooldown seconds)
- `verify_phone_otp(phone: &str, code: &str) -> Result<(String, User), ServiceError>` (generates session token and finds or creates User)
- `get_user_notifications(user_id: Uuid, since: Option<&str>, limit: Option<usize>) -> Result<Vec<NotificationItem>, ServiceError>` (cursor pagination)
- `mark_notifications_read(user_id: Uuid, ids: &[Uuid]) -> Result<u64, ServiceError>`
- `prompt_match(user_id: &str, prompt: &str, criteria: Option<&PromptCriteria>) -> Result<Vec<MatchResult>, ServiceError>`
All legacy methods (`login`, `register`, `profile_get`, `profile_put`, `matches`, `interest_create`, `interests`, `interest_respond`, `conversations`, `messages`, `message_create`, `notifications`, `block`) remain fully supported.
`ServiceError = DomainError`, which automatically converts to `AppError` and `HttpError`.
**Action**: Wire your HTTP routes (`/api/auth/otp/request`, `/api/auth/otp/verify`, `/api/notifications`, `/api/notifications/read`, `/ws` catch-up) to these methods.
