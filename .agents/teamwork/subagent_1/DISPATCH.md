## 2026-11-05T12:15:13Z
You are Subagent 1 (Domain & Ports Architect) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_1/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `backend/src/domain/entities.rs`
- `backend/src/domain/error.rs`
- `backend/src/application/ports.rs`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. `backend/src/domain/entities.rs`:
   - Update `User` entity to use phone number as primary authentication identity (`phone: String`). Keep other required user fields intact.
   - Define `PhoneOtpRequest` (phone, requested_at) and `PhoneOtpVerify` (phone, code).
   - Define `NotificationItem`: id (Uuid), user_id (Uuid), title (String), body (String), read_at (Option<DateTime<Utc>>), created_at (DateTime<Utc>).
   - Define `OutboxEvent`: id (Uuid), aggregate_type (String), aggregate_id (Uuid), event_type (String), payload (serde_json::Value), created_at (DateTime<Utc>), processed_at (Option<DateTime<Utc>>).
   - Define `PromptCriteria`: tags (Vec<String>), intent (Option<String>), exclusions (Vec<String>), mutual_constraints (Vec<String>).

2. `backend/src/domain/error.rs`:
   - Add/update domain error variants: `OtpExpired`, `OtpInvalid`, `OtpRateLimited`, `UserNotFound`, `NotificationNotFound`, `StorageError(String)`, `MatchingError(String)`.
   - Ensure proper Display and std::error::Error / thiserror implementations.

3. `backend/src/application/ports.rs`:
   - Define `OtpPort` trait with async methods: `request_otp(&self, phone: &str) -> Result<u64, DomainError>` (returns cooldown seconds), `verify_otp(&self, phone: &str, code: &str) -> Result<bool, DomainError>`.
   - Define `EventBusPort` trait for Kafka domain events (`publish(&self, topic: &str, key: &str, payload: &[u8]) -> Result<(), DomainError>`).
   - Define `RealtimeFanoutPort` trait for Redis Pub/Sub (`fanout(&self, channel: &str, message: &str) -> Result<(), DomainError>`).
   - Update or define store / repository port traits for phone user lookup/creation, notification listing & marking read, and outbox transactional writes.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check compilation (`cargo check --lib` or `cargo test --lib` from `backend/`).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_1/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_1/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.
