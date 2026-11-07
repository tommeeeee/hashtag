# Handoff Report — Subagent 3 (PostgreSQL & Outbox Persistence)

## 1. Observation
- Verified initial database schema in `backend/migrations/001_records.sql` (lines 1-11) which only contained the key-value `records` table.
- Inspected domain entities in `backend/src/domain/entities.rs` (lines 1-182) defining `User { id: Uuid, phone: String, created_at: DateTime<Utc>, updated_at: Option<DateTime<Utc>> }`, `NotificationItem { id: Uuid, user_id: Uuid, title: String, body: String, read_at: Option<DateTime<Utc>>, created_at: DateTime<Utc> }`, and `OutboxEvent { id: Uuid, aggregate_type: String, aggregate_id: Uuid, event_type: String, payload: serde_json::Value, created_at: DateTime<Utc>, processed_at: Option<DateTime<Utc>> }`.
- Inspected application port contracts in `backend/src/application/ports.rs` (lines 41-87) defining `UserStorePort`, `NotificationStorePort`, and `OutboxStorePort`.
- Updated `backend/migrations/001_records.sql` with tables and indexes:
  * `users`: `id UUID PRIMARY KEY`, `phone VARCHAR(32) UNIQUE NOT NULL`, `display_name TEXT NOT NULL DEFAULT ''`, `email VARCHAR(255)`, `created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`, `updated_at TIMESTAMPTZ`, and index `idx_users_phone`.
  * `notifications`: `id UUID PRIMARY KEY`, `user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE`, `title TEXT NOT NULL`, `body TEXT NOT NULL`, `read_at TIMESTAMPTZ`, `created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`, and indexes `idx_notifications_user_created_at ON notifications (user_id, created_at DESC)` and `idx_notifications_user_read_at ON notifications (user_id, read_at)`.
  * `outbox_events`: `id UUID PRIMARY KEY`, `aggregate_type VARCHAR(64) NOT NULL`, `aggregate_id UUID NOT NULL`, `event_type VARCHAR(64) NOT NULL`, `payload JSONB NOT NULL`, `created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`, `processed_at TIMESTAMPTZ`, and index `idx_outbox_events_polling ON outbox_events (processed_at, created_at)`.
- Updated `backend/src/infrastructure/store.rs`:
  * Defined SeaORM models for `users` (`user::Model`), `notifications` (`notification::Model`), and `outbox_events` (`outbox_event::Model`).
  * In `Store::migrate`, provided dynamic replacement of `DEFAULT NOW()` to `DEFAULT CURRENT_TIMESTAMP` for SQLite memory backend so migrations remain portable across local tests and PostgreSQL production.
  * Implemented all requested repository methods:
    - `find_user_by_id(&self, id: Uuid) -> Result<Option<User>, StoreError>`
    - `find_user_by_phone(&self, phone: &str) -> Result<Option<User>, StoreError>`
    - `create_user_with_phone(&self, phone: &str, display_name: &str) -> Result<User, StoreError>`
    - `create_user(&self, user: &User) -> Result<User, StoreError>`
    - `create_notification(&self, item: &NotificationItem) -> Result<(), StoreError>`
    - `get_notifications(&self, user_id: Uuid, since: Option<DateTime<Utc>>, limit: i64) -> Result<Vec<NotificationItem>, StoreError>`
    - `mark_notifications_read(&self, user_id: Uuid, ids: &[Uuid]) -> Result<(), StoreError>`
    - `mark_notifications_read_count(&self, user_id: Uuid, ids: &[Uuid]) -> Result<u64, StoreError>`
    - `insert_outbox_event(&self, event: &OutboxEvent) -> Result<(), StoreError>`
    - `insert_outbox_event_tx<C: ConnectionTrait>(&self, db: &C, event: &OutboxEvent) -> Result<(), StoreError>`
    - `insert_outbox_event_mut(&mut self, event: &OutboxEvent) -> Result<(), StoreError>`
    - `fetch_unprocessed_outbox_events(&self, limit: i64) -> Result<Vec<OutboxEvent>, StoreError>`
    - `mark_outbox_event_processed(&self, id: Uuid) -> Result<(), StoreError>`
    - `save_notification_with_outbox(&self, notification: &NotificationItem, outbox: &OutboxEvent) -> Result<(), StoreError>`
  * Implemented `UserStorePort`, `NotificationStorePort`, and `OutboxStorePort` for `Store`.
  * Defined `StoreError` with conversions to `AppError` and `DomainError`.
  * Added 4 comprehensive unit tests in `backend/src/infrastructure/store.rs`.
- Ran unit test command `cd backend && cargo test --lib infrastructure::store` with output:
  ```
  running 5 tests
  test infrastructure::store::tests::test_outbox_events_lifecycle ... ok
  test infrastructure::store::tests::test_user_persistence_by_phone ... ok
  test infrastructure::store::tests::test_save_notification_with_outbox_transactional ... ok
  test infrastructure::store::tests::uniqueness_and_compare_swap_are_database_atomic ... ok
  test infrastructure::store::tests::test_notification_persistence_and_read_tracking ... ok

  test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 39 filtered out; finished in 0.02s
  ```

## 2. Logic Chain
1. Dispatch requirement specified phone as the primary login credential on `users` table (`phone VARCHAR(32) UNIQUE NOT NULL`), relational `notifications` table with cascade delete and indexing on `(user_id, created_at DESC)` and `(user_id, read_at)`, and `outbox_events` table with index on `(processed_at, created_at)` for outbox polling.
2. `001_records.sql` was modified with strict adherence to these schema requirements, while maintaining SQLite compatibility in `Store::migrate` by mapping `DEFAULT NOW()` to `DEFAULT CURRENT_TIMESTAMP` when running against SQLite databases.
3. Domain entities (`User`, `NotificationItem`, `OutboxEvent`) and application ports (`UserStorePort`, `NotificationStorePort`, `OutboxStorePort`) defined in M1 were incorporated into SeaORM models and repository query implementations.
4. Transactional atomicity was ensured for operations requiring combined writes, notably `save_notification_with_outbox` which writes to both `notifications` and `outbox_events` within a single database transaction (`tx = self.db.begin().await?`).
5. Outbox polling queries order by `created_at ASC` where `processed_at IS NULL` to ensure FIFO event processing by Kafka relay workers.
6. Execution of unit tests verifies that user lookup/creation by phone, notification creation and read tracking, outbox event persistence/marking processed, and transactional notification+outbox commits function correctly against real database connections.

## 3. Caveats
- Production deployments require a PostgreSQL instance (or PostgreSQL in Docker Compose as specified in `infra/compose.yaml`); in SQLite environments (e.g. unit tests and local in-memory instances), SeaORM executes compatible SQL queries.
- Did not touch any files outside exclusive boundaries (`backend/migrations/001_records.sql` and `backend/src/infrastructure/store.rs`).

## 4. Conclusion
The PostgreSQL persistence schema and SeaORM repository store for phone identity, notification delivery with cursor/read tracking, and outbox event publishing are fully implemented, verified, and ready for integration by Subagent 4 (Kafka Outbox Relay) and Subagent 6 (Service Orchestration).

## 5. Verification Method
- Run unit tests for the store module:
  ```bash
  cd backend && cargo test --lib infrastructure::store
  ```
- Inspect schema definitions:
  ```bash
  cat backend/migrations/001_records.sql
  ```
- Inspect store methods and trait implementations:
  ```bash
  cat backend/src/infrastructure/store.rs
  ```
