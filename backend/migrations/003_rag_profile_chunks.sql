-- Migration 003: Parent-Child Multi-Aspect Profile Chunks for High-Recall Hybrid RAG & Pre-filter Indexes
-- Requires pgvector extension.

CREATE EXTENSION IF NOT EXISTS vector;

CREATE TABLE IF NOT EXISTS user_profile_chunks (
    chunk_id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    aspect VARCHAR(50) NOT NULL, -- 'lifestyle_hobbies', 'personality_values', 'ideal_partner_criteria', 'synthesized_persona_tags'
    contextual_text TEXT NOT NULL,
    raw_text TEXT NOT NULL,
    hashtags TEXT[] NOT NULL DEFAULT '{}',
    metadata_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    tsv TSVECTOR GENERATED ALWAYS AS (to_tsvector('simple', contextual_text)) STORED,
    embedding vector(1536),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Fast aspect retrieval per user
CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_user_aspect
    ON user_profile_chunks(user_id, aspect);

-- GIN index for exact and array hashtag queries
CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_hashtags
    ON user_profile_chunks USING GIN(hashtags);

-- GIN index for structured metadata filtering (JSONB path ops)
CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_metadata
    ON user_profile_chunks USING GIN(metadata_json jsonb_path_ops);

-- Full-text search index for BM25 / text search
CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_tsv
    ON user_profile_chunks USING GIN(tsv);

-- HNSW Cosine vector index for high-recall dense vector similarity
CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_embedding
    ON user_profile_chunks USING hnsw (embedding vector_cosine_ops);

-- Expression B-Tree indexes on user_profile_chunks metadata JSON for indexed pre-filtering
CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_location
    ON user_profile_chunks (lower(metadata_json->>'location'));

CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_target_gender
    ON user_profile_chunks ((metadata_json->>'target_gender'));

CREATE INDEX IF NOT EXISTS idx_user_profile_chunks_intent
    ON user_profile_chunks ((metadata_json->>'intent'));

-- ============================================================================
-- Cost Bomb #5 Fix: Expression & Extracted B-Tree Indexes for JSONB Pre-Filtering
-- Eliminates full-table sequential scans when filtering profiles by country,
-- birth_date/birth_year, gender, and intent.
-- ============================================================================

-- B-Tree index on lower(country) in records (JSONB payload)
CREATE INDEX IF NOT EXISTS idx_records_profile_country
    ON records (lower(data::jsonb->>'country'))
    WHERE kind = 'profile';

CREATE INDEX IF NOT EXISTS idx_records_profile_country_raw
    ON records ((data::jsonb->>'country'))
    WHERE kind = 'profile';

-- B-Tree index on normalized gender in records (JSONB payload)
CREATE INDEX IF NOT EXISTS idx_records_profile_gender
    ON records ((
        CASE lower(data::jsonb->>'gender')
            WHEN 'woman' THEN 'female'
            WHEN 'women' THEN 'female'
            WHEN 'ผู้หญิง' THEN 'female'
            WHEN 'man' THEN 'male'
            WHEN 'men' THEN 'male'
            WHEN 'ผู้ชาย' THEN 'male'
            ELSE lower(data::jsonb->>'gender')
        END
    ))
    WHERE kind = 'profile';

CREATE INDEX IF NOT EXISTS idx_records_profile_gender_simple
    ON records (lower(data::jsonb->>'gender'))
    WHERE kind = 'profile';

-- B-Tree index on birth_date text (ISO YYYY-MM-DD preserves chronological ordering)
CREATE INDEX IF NOT EXISTS idx_records_profile_birth_date
    ON records ((data::jsonb->>'birth_date'))
    WHERE kind = 'profile';

-- Extracted birth_year index (first 4 characters of birth_date)
CREATE INDEX IF NOT EXISTS idx_records_profile_birth_year
    ON records ((substring(data::jsonb->>'birth_date' from 1 for 4)))
    WHERE kind = 'profile';

-- B-Tree index on intent in records (JSONB payload)
CREATE INDEX IF NOT EXISTS idx_records_profile_intent
    ON records (lower(data::jsonb->>'intent'))
    WHERE kind = 'profile';

CREATE INDEX IF NOT EXISTS idx_records_profile_intent_raw
    ON records ((data::jsonb->>'intent'))
    WHERE kind = 'profile';

-- Composite index for joint country + gender candidate pre-filtering
CREATE INDEX IF NOT EXISTS idx_records_profile_country_gender
    ON records (lower(data::jsonb->>'country'), lower(data::jsonb->>'gender'))
    WHERE kind = 'profile';

-- Pre-filtered relational columns and indexes on users table
ALTER TABLE users ADD COLUMN IF NOT EXISTS country TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS birth_date DATE;
ALTER TABLE users ADD COLUMN IF NOT EXISTS gender VARCHAR(32);
ALTER TABLE users ADD COLUMN IF NOT EXISTS intent VARCHAR(64);

CREATE INDEX IF NOT EXISTS idx_users_country ON users (lower(country));
CREATE INDEX IF NOT EXISTS idx_users_birth_date ON users (birth_date);
CREATE INDEX IF NOT EXISTS idx_users_gender ON users (lower(gender));
CREATE INDEX IF NOT EXISTS idx_users_intent ON users (lower(intent));
CREATE INDEX IF NOT EXISTS idx_users_country_gender ON users (lower(country), lower(gender));
