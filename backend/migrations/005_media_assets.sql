-- Media assets: five profile photos per member, stored through the storage port
-- (Cloudflare R2 / MinIO) and never served from the original key.
CREATE TABLE IF NOT EXISTS media_assets (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    status TEXT NOT NULL,
    storage_key TEXT NOT NULL,
    content_type TEXT NOT NULL,
    format TEXT,
    declared_bytes BIGINT NOT NULL,
    actual_bytes BIGINT,
    width INTEGER,
    height INTEGER,
    position INTEGER NOT NULL,
    variants TEXT NOT NULL DEFAULT '[]',
    error TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    processed_at TIMESTAMPTZ
);
CREATE INDEX IF NOT EXISTS idx_media_assets_profile_position
    ON media_assets (profile_id, status, position);
CREATE INDEX IF NOT EXISTS idx_media_assets_status
    ON media_assets (status, updated_at);

CREATE UNIQUE INDEX IF NOT EXISTS idx_media_active_slot
    ON media_assets (profile_id, position)
    WHERE status IN ('pending', 'processing', 'ready');
