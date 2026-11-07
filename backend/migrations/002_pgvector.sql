-- PostgreSQL production pgvector migration.
-- Requires pgvector extension installed on the database host.
-- Configured for 1536-dimensional embeddings (OpenAI text-embedding-3-small or compatible).

CREATE EXTENSION IF NOT EXISTS vector;

-- Table storing candidate profile embeddings and structured prompt matching criteria
CREATE TABLE IF NOT EXISTS profile_vectors (
    profile_id TEXT PRIMARY KEY,
    embedding vector(1536) NOT NULL,
    model TEXT NOT NULL,
    profile_fingerprint TEXT NOT NULL,
    tags TEXT[] NOT NULL DEFAULT '{}',
    intent TEXT,
    exclusions TEXT[] NOT NULL DEFAULT '{}',
    constraints JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Ensure columns exist if table was previously created with fewer columns
ALTER TABLE profile_vectors ADD COLUMN IF NOT EXISTS tags TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE profile_vectors ADD COLUMN IF NOT EXISTS intent TEXT;
ALTER TABLE profile_vectors ADD COLUMN IF NOT EXISTS exclusions TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE profile_vectors ADD COLUMN IF NOT EXISTS constraints JSONB NOT NULL DEFAULT '{}'::jsonb;
ALTER TABLE profile_vectors ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT now();

-- HNSW vector cosine distance index for fast high-recall approximate nearest neighbor search
CREATE INDEX IF NOT EXISTS profile_vectors_hnsw_cosine
    ON profile_vectors USING hnsw (embedding vector_cosine_ops);

-- B-Tree and GIN indexes for strict hard filter execution preceding vector search
CREATE INDEX IF NOT EXISTS idx_profile_vectors_model
    ON profile_vectors (model);

CREATE INDEX IF NOT EXISTS idx_profile_vectors_tags
    ON profile_vectors USING GIN (tags);

CREATE INDEX IF NOT EXISTS idx_profile_vectors_intent
    ON profile_vectors (intent);

CREATE INDEX IF NOT EXISTS idx_profile_vectors_exclusions
    ON profile_vectors USING GIN (exclusions);

CREATE INDEX IF NOT EXISTS idx_profile_vectors_constraints
    ON profile_vectors USING GIN (constraints jsonb_path_ops);

-- Table storing search prompt embeddings and extracted criteria for auditing and caching
CREATE TABLE IF NOT EXISTS prompt_embeddings (
    id TEXT PRIMARY KEY,
    user_id TEXT,
    prompt TEXT NOT NULL,
    embedding vector(1536) NOT NULL,
    tags TEXT[] NOT NULL DEFAULT '{}',
    intent TEXT,
    exclusions TEXT[] NOT NULL DEFAULT '{}',
    constraints JSONB NOT NULL DEFAULT '{}'::jsonb,
    model TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Indexes for prompt embedding retrieval and criteria caching
CREATE INDEX IF NOT EXISTS prompt_embeddings_hnsw_cosine
    ON prompt_embeddings USING hnsw (embedding vector_cosine_ops);

CREATE INDEX IF NOT EXISTS idx_prompt_embeddings_user_id
    ON prompt_embeddings (user_id);

CREATE INDEX IF NOT EXISTS idx_prompt_embeddings_tags
    ON prompt_embeddings USING GIN (tags);

CREATE INDEX IF NOT EXISTS idx_prompt_embeddings_intent
    ON prompt_embeddings (intent);

CREATE INDEX IF NOT EXISTS idx_prompt_embeddings_exclusions
    ON prompt_embeddings USING GIN (exclusions);

CREATE INDEX IF NOT EXISTS idx_prompt_embeddings_constraints
    ON prompt_embeddings USING GIN (constraints jsonb_path_ops);
