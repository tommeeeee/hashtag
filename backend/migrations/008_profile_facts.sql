-- Typed, owner-scoped facts; data is retained only through retention_until.
CREATE TABLE IF NOT EXISTS profile_facts (
    id VARCHAR(36) PRIMARY KEY,
    owner_id VARCHAR(128) NOT NULL,
    fact_key VARCHAR(64) NOT NULL,
    data TEXT NOT NULL,
    visibility VARCHAR(16) NOT NULL DEFAULT 'private',
    matching_consent BOOLEAN NOT NULL DEFAULT FALSE,
    disclosure_consent BOOLEAN NOT NULL DEFAULT FALSE,
    created_at BIGINT NOT NULL,
    expires_at BIGINT NOT NULL,
    retention_until BIGINT NOT NULL,
    revoked_at BIGINT
);
CREATE INDEX IF NOT EXISTS profile_facts_owner_created
    ON profile_facts (owner_id, created_at DESC, id);
CREATE INDEX IF NOT EXISTS profile_facts_retention
    ON profile_facts (retention_until);
