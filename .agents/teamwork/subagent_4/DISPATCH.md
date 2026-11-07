## 2026-11-05T12:15:18Z

You are Subagent 4 (Kafka Outbox Relay & Composition) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_4/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `backend/Cargo.toml`
- `backend/src/composition.rs`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. In `backend/Cargo.toml`:
   - Inspect existing dependencies. Ensure all necessary crates are present (e.g. `rdkafka` or kafka client, `redis`, `tokio`, `serde`, `serde_json`, `uuid`, `chrono`, `sqlx`, etc.) with correct features enabled.
   - Maintain clean compilation without breaking existing backend crates.

2. In `backend/src/composition.rs`:
   - Wire PostgreSQL store pool, Redis client/pool, Kafka producer/consumer, and application services.
   - Implement and spawn the Outbox Relay background worker (`tokio::spawn`):
     * Runs an asynchronous loop polling unpublished `outbox_events` from the store (e.g. every 500ms).
     * For each event:
       - Maps event to appropriate Kafka topic (`interest.created`, `match.accepted`, `message.sent`).
       - Publishes event to Kafka.
       - Upon successful publish, updates `outbox_events.processed_at = NOW()`.
       - Triggers Redis Pub/Sub fanout (`RealtimeFanoutPort`) so active WebSocket connections on any replica receive realtime updates immediately.
     * Handles transient errors gracefully with backoff and retry.
   - Provide clean shutdown or cancellation support.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check compilation (`cargo check --lib` from `backend/`).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_4/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_4/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.
