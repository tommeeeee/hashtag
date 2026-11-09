-- Chat ordering: a physical, indexed created_at so message history can use keyset
-- pagination and inbox summaries can be computed with bounded SQL instead of loading
-- every message. Idempotent for startup; on a large production table build the index
-- CONCURRENTLY as a controlled job before scaling replicas (see docs/OPERATIONS.md).
ALTER TABLE records ADD COLUMN IF NOT EXISTS created_at TIMESTAMPTZ;

CREATE INDEX IF NOT EXISTS records_kind_owner_created_id
    ON records (kind, owner, created_at DESC, id DESC);

-- One-time backfill of pre-existing chat rows from their JSON payload. Guarded by
-- IS NULL so re-running at startup is a no-op once populated; new writes set the
-- column directly. Restricted to chat kinds so unrelated records stay NULL.
UPDATE records
SET created_at = (data::jsonb ->> 'created_at')::timestamptz
WHERE created_at IS NULL
  AND kind IN ('message', 'notification')
  AND data::jsonb ->> 'created_at' IS NOT NULL;