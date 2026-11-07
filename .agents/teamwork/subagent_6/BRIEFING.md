# BRIEFING — 2026-11-05T12:39:00Z

## Mission
Orchestrate phone+OTP login, prompt matching with strict criteria, transactional domain events (interest, accept, message) with notifications and outbox events, and notification sync queries in `backend/src/application/service.rs`.

## 🔒 My Identity
- Archetype: Application Service Orchestrator
- Roles: implementer, qa, specialist
- Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_6/
- Original parent: d14d9836-6d82-4585-97d4-f3ce0e4d7785
- Milestone: M6 (Application Service Orchestration)

## 🔒 Key Constraints
- Strict file ownership: You exclusively own and may edit ONLY `backend/src/application/service.rs`.
- Do NOT touch any other files to prevent merge conflicts.
- Genuine implementations only: no dummy/facade implementations or hardcoded values.

## Current Parent
- Conversation ID: d14d9836-6d82-4585-97d4-f3ce0e4d7785
- Updated: 2026-11-05T12:39:00Z

## Task Summary
- **What to build**:
  - `request_phone_otp(phone: &str) -> Result<u64, ServiceError>`
  - `verify_phone_otp(phone: &str, code: &str) -> Result<(String, User), ServiceError>` (generates token, finds or creates user).
  - Orchestrate prompt matching ensuring hard criteria filtering before vector similarity ranking.
  - Transactional domain events & notifications:
    - User expresses interest: transactionally record interest, create `NotificationItem` for recipient, and record `OutboxEvent` (`interest.created`).
    - User accepts match: transactionally record match acceptance, create `NotificationItem` for both users, and record `OutboxEvent` (`match.accepted`).
    - User sends message: transactionally record message, create `NotificationItem` for recipient, and record `OutboxEvent` (`message.sent`).
  - Orchestrate notification queries:
    - `get_user_notifications(user_id, since, limit)` with cursor support.
    - `mark_notifications_read(user_id, ids)`.
- **Success criteria**: Clean compilation with `cargo check --manifest-path backend/Cargo.toml --lib`, adherence to interface contracts and strict file boundaries.
- **Interface contracts**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md`
- **Code layout**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md` § Code Layout

## Key Decisions Made
- Supported both method-based (`services.request_phone_otp(...)`) and free-function (`service::request_phone_otp(&services, ...)`) styles for maximum ergonomics across callers (Subagent 7, Subagent 4, integration tests).
- Supported optional `OtpPort`, `EventBusPort`, and `RealtimeFanoutPort` injection with `Services::new` and builder methods (`with_otp`, `with_event_bus`, `with_realtime`).
- Designed resilient persistence in `record_notification_and_outbox` that works both with PostgreSQL transactional tables (`save_notification_with_outbox`) and SQLite in-memory store.
- Restored clean separation between cursor-based `/api/notifications` queries (`get_user_notifications`) and transition-based `/v1/notifications` queries.

## Artifact Index
- `.agents/teamwork/subagent_6/DISPATCH.md` — Dispatch instructions
- `.agents/teamwork/subagent_6/BRIEFING.md` — Situational awareness
- `.agents/teamwork/subagent_6/progress.md` — Progress heartbeat
- `.agents/teamwork/subagent_6/handoff.md` — Final handoff report

## Change Tracker
- **Files modified**: `backend/src/application/service.rs`
- **Build status**: passed (`cargo check --lib` and `cargo test`: 61 passed, 0 failed)
- **Pending issues**: none

## Quality Status
- **Build/test result**: cargo test 61 passed, 0 failed
- **Lint status**: clean, no warnings or errors
- **Tests added/modified**: 5 unit tests covering normalization, OTP flow, criteria extraction, prompt matching, and notification/outbox orchestration

## Loaded Skills
- None
