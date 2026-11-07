CREATE TABLE IF NOT EXISTS match_impressions (
    id TEXT PRIMARY KEY,
    viewer_id TEXT NOT NULL,
    candidate_id TEXT NOT NULL,
    search_id TEXT NOT NULL,
    tier TEXT NOT NULL,
    match_percent DOUBLE PRECISION NOT NULL,
    snapshot TEXT NOT NULL,
    matched_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (viewer_id, search_id, candidate_id)
);
CREATE INDEX IF NOT EXISTS idx_match_impressions_viewer_time
    ON match_impressions (viewer_id, matched_at DESC);
CREATE INDEX IF NOT EXISTS idx_match_impressions_candidate_time
    ON match_impressions (candidate_id, matched_at DESC);
