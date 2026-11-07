## 2026-11-05T12:15:16Z
You are Subagent 3 (PostgreSQL & Outbox Persistence) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_3/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `backend/migrations/001_records.sql`
- `backend/src/infrastructure/store.rs`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. In `backend/migrations/001_records.sql`:
   - Add phone number support to `users` table: `phone VARCHAR(32) UNIQUE NOT NULL` (adjust existing constraints and defaults so phone is the primary login credential).
   - Create `notifications` table:
     * `id UUID PRIMARY KEY`
     * `user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE`
     * `title TEXT NOT NULL`
     * `body TEXT NOT NULL`
     * `read_at TIMESTAMPTZ`
     * `created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`
     * Index on `(user_id, created_at DESC)` and `(user_id, read_at)`
   - Create `outbox_events` table:
     * `id UUID PRIMARY KEY`
     * `aggregate_type VARCHAR(64) NOT NULL`
     * `aggregate_id UUID NOT NULL`
     * `event_type VARCHAR(64) NOT NULL`
     * `payload JSONB NOT NULL`
     * `created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`
     * `processed_at TIMESTAMPTZ`
     * Index on `(processed_at, created_at)` for outbox polling.

2. In `backend/src/infrastructure/store.rs`:
   - Implement PostgreSQL repository methods:
     * `find_user_by_phone(&self, phone: &str)`
     * `create_user_with_phone(&self, phone: &str, display_name: &str)`
     * `create_notification(&self, item: &NotificationItem)`
     * `get_notifications(&self, user_id: Uuid, since: Option<DateTime<Utc>>, limit: i64) -> Result<Vec<NotificationItem>, StoreError>`
     * `mark_notifications_read(&self, user_id: Uuid, ids: &[Uuid]) -> Result<(), StoreError>`
     * Outbox operations:
       - `insert_outbox_event_tx(&mut self, event: &OutboxEvent)` (or transactional helper)
       - `fetch_unprocessed_outbox_events(&self, limit: i64) -> Result<Vec<OutboxEvent>, StoreError>`
       - `mark_outbox_event_processed(&self, id: Uuid) -> Result<(), StoreError>`

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check compilation (`cargo check --lib` from `backend/`).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_3/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_3/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.
