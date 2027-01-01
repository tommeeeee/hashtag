CREATE TABLE IF NOT EXISTS chart_source_documents (
    document_ref TEXT PRIMARY KEY,
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('image', 'document', 'manual', 'import')),
    media_type TEXT,
    input_hash TEXT,
    retention_policy TEXT,
    expires_at TIMESTAMPTZ,
    deleted_at TIMESTAMPTZ,
    metadata JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (document_ref, owner_id)
);

CREATE TABLE IF NOT EXISTS charts (
    chart_id TEXT PRIMARY KEY,
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    system TEXT NOT NULL,
    school TEXT,
    label TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    retired_at TIMESTAMPTZ,
    UNIQUE (chart_id, owner_id)
);

CREATE TABLE IF NOT EXISTS chart_revisions (
    chart_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    owner_id UUID NOT NULL,
    schema_version TEXT NOT NULL,
    source_document_ref TEXT,
    context JSONB NOT NULL DEFAULT '{}',
    review JSONB NOT NULL DEFAULT '{"status":"pending","confirmed_revision":null}',
    consent JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (chart_id, revision),
    UNIQUE (chart_id, revision, owner_id),
    FOREIGN KEY (chart_id, owner_id) REFERENCES charts(chart_id, owner_id) ON DELETE CASCADE,
    FOREIGN KEY (source_document_ref, owner_id)
        REFERENCES chart_source_documents(document_ref, owner_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS chart_facts (
    fact_id TEXT PRIMARY KEY,
    chart_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    owner_id UUID NOT NULL,
    fact_kind TEXT NOT NULL CHECK (fact_kind IN ('observed', 'derived')),
    fact_key TEXT NOT NULL,
    value_type TEXT NOT NULL CHECK (
        value_type IN ('angle', 'instant', 'interval', 'enum', 'quantity', 'text', 'entity_ref', 'ordered_list', 'graph_edge')
    ),
    status TEXT NOT NULL CHECK (
        status IN ('observed', 'computed', 'user_corrected', 'unknown', 'ambiguous', 'conflicting', 'not_applicable')
    ),
    value JSONB,
    namespace TEXT,
    unit TEXT,
    frame TEXT,
    reason TEXT,
    inputs JSONB NOT NULL DEFAULT '[]',
    rule_id TEXT,
    extractor_confidence DOUBLE PRECISION CHECK (extractor_confidence IS NULL OR extractor_confidence BETWEEN 0 AND 1),
    extensions JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (fact_id, owner_id),
    FOREIGN KEY (chart_id, revision, owner_id)
        REFERENCES chart_revisions(chart_id, revision, owner_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS chart_fact_evidence (
    evidence_id TEXT PRIMARY KEY,
    fact_id TEXT NOT NULL,
    owner_id UUID NOT NULL,
    document_ref TEXT,
    page INTEGER CHECK (page IS NULL OR page > 0),
    bbox_norm JSONB,
    raw_redacted TEXT,
    extractor TEXT,
    model TEXT,
    prompt_version TEXT,
    schema_version TEXT,
    input_hash TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (fact_id, owner_id) REFERENCES chart_facts(fact_id, owner_id) ON DELETE CASCADE,
    FOREIGN KEY (document_ref, owner_id)
        REFERENCES chart_source_documents(document_ref, owner_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS chart_fact_corrections (
    correction_id TEXT PRIMARY KEY,
    fact_id TEXT NOT NULL,
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    previous_value JSONB,
    corrected_value JSONB,
    previous_status TEXT NOT NULL CHECK (
        previous_status IN ('observed', 'computed', 'user_corrected', 'unknown', 'ambiguous', 'conflicting', 'not_applicable')
    ),
    corrected_status TEXT NOT NULL CHECK (
        corrected_status IN ('observed', 'computed', 'user_corrected', 'unknown', 'ambiguous', 'conflicting', 'not_applicable')
    ),
    corrected_by TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (fact_id, owner_id) REFERENCES chart_facts(fact_id, owner_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS chart_reviews (
    review_id TEXT PRIMARY KEY,
    chart_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK (status IN ('pending', 'confirmed', 'rejected')),
    reviewed_by TEXT,
    details JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (chart_id, revision, owner_id)
        REFERENCES chart_revisions(chart_id, revision, owner_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS chart_consent_events (
    consent_event_id TEXT PRIMARY KEY,
    chart_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    consent_kind TEXT NOT NULL CHECK (
        consent_kind IN ('allow_image_read', 'allow_external_vision', 'allow_persistence', 'use_for_matching', 'allow_disclosure')
    ),
    granted BOOLEAN NOT NULL,
    consent_version INTEGER NOT NULL CHECK (consent_version > 0),
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (chart_id, revision, owner_id)
        REFERENCES chart_revisions(chart_id, revision, owner_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS chart_pair_evaluations (
    evaluation_id TEXT PRIMARY KEY,
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    chart_a_id TEXT NOT NULL,
    chart_a_revision INTEGER NOT NULL,
    chart_b_id TEXT NOT NULL,
    chart_b_revision INTEGER NOT NULL,
    system TEXT NOT NULL,
    school TEXT,
    rule_version TEXT NOT NULL,
    direction TEXT NOT NULL CHECK (direction IN ('a_to_b', 'b_to_a', 'mutual')),
    evaluation JSONB NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (chart_a_id, chart_a_revision)
        REFERENCES chart_revisions(chart_id, revision) ON DELETE CASCADE,
    FOREIGN KEY (chart_b_id, chart_b_revision)
        REFERENCES chart_revisions(chart_id, revision) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS chart_interpretations (
    interpretation_id TEXT PRIMARY KEY,
    chart_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    system TEXT NOT NULL,
    school TEXT,
    rule_version TEXT NOT NULL,
    interpretation JSONB NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (chart_id, revision)
        REFERENCES chart_revisions(chart_id, revision) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_chart_sources_owner_created
    ON chart_source_documents(owner_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_charts_owner_system
    ON charts(owner_id, system, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_chart_revisions_owner_created
    ON chart_revisions(owner_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_chart_facts_revision_key_status
    ON chart_facts(chart_id, revision, fact_key, status);
CREATE INDEX IF NOT EXISTS idx_chart_fact_evidence_fact
    ON chart_fact_evidence(fact_id, created_at);
CREATE INDEX IF NOT EXISTS idx_chart_consent_owner_scope
    ON chart_consent_events(owner_id, chart_id, consent_kind, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_chart_evaluations_expiry
    ON chart_pair_evaluations(owner_id, expires_at);
CREATE INDEX IF NOT EXISTS idx_chart_interpretations_expiry
    ON chart_interpretations(chart_id, revision, expires_at);
