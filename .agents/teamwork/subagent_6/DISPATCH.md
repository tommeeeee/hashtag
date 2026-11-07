## 2026-11-05T12:15:22Z
You are Subagent 6 (Application Service Orchestrator) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_6/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `backend/src/application/service.rs`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. In `backend/src/application/service.rs`:
   - Orchestrate Phone + OTP authentication flow:
     * `request_phone_otp(phone: &str) -> Result<u64, ServiceError>`
     * `verify_phone_otp(phone: &str, code: &str) -> Result<(String, User), ServiceError>` (generates token, finds or creates user).
   - Orchestrate prompt matching:
     * Call prompt matching engine ensuring hard criteria filtering before vector similarity ranking.
   - Orchestrate transactional domain events & notifications:
     * When user expresses interest: transactionally record interest, create `NotificationItem` for recipient, and record `OutboxEvent` (`interest.created`).
     * When user accepts match: transactionally record match acceptance, create `NotificationItem` for both users, and record `OutboxEvent` (`match.accepted`).
     * When user sends message: transactionally record message, create `NotificationItem` for recipient, and record `OutboxEvent` (`message.sent`).
   - Orchestrate notification queries:
     * `get_user_notifications(user_id, since, limit)` with cursor support.
     * `mark_notifications_read(user_id, ids)`.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check compilation (`cargo check --lib` from `backend/`).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_6/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_6/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.
