# Handoff Report — Subagent 5 (Prompt Matching Engine Specialist)

## 1. Observation
- Target files modified under exclusive ownership:
  * `backend/migrations/002_pgvector.sql`
  * `backend/src/infrastructure/matching.rs`
- Pre-upgrade state:
  * `002_pgvector.sql` only defined `profile_vectors` with `profile_id`, `embedding vector(1536)`, `model`, and `profile_fingerprint`. It lacked columns and indexes for prompt criteria (`tags`, `intent`, `exclusions`, `constraints`) and lacked schema for prompt embeddings.
  * `matching.rs` only extracted rudimentary demographic filters (`country`, `gender`) and directly ranked candidates by cosine similarity without enforcing explicit prompt criteria (tags, exclusions, intent, mutual constraints) as hard gates.
- Post-upgrade verification results:
  * `cargo check --lib --manifest-path backend/Cargo.toml` exited with code `0`.
  * `cargo test --lib infrastructure::matching --manifest-path backend/Cargo.toml` executed 13 tests with result:
    ```text
    test infrastructure::matching::tests::invalid_birthdays_are_excluded ... ok
    test infrastructure::matching::tests::hard_filter_excludes_candidate_with_excluded_tag ... ok
    test infrastructure::matching::tests::hard_filter_mutual_constraints_enforced ... ok
    test infrastructure::matching::tests::candidate_age_preference_mutual_constraint_failure ... ok
    test infrastructure::matching::tests::gender_parser_has_word_boundaries ... ok
    test infrastructure::matching::tests::hard_filter_excludes_candidate_lacking_mandatory_tags ... ok
    test infrastructure::matching::tests::conflicting_intent_hard_rejection ... ok
    test infrastructure::matching::tests::hyphenated_and_prefixed_exclusions ... ok
    test infrastructure::matching::tests::parse_prompt_criteria_extracts_all_fields ... ok
    test infrastructure::matching::tests::thai_language_criteria_extraction ... ok
    test infrastructure::matching::tests::scoring_breakdown_and_vector_ranking_100_percent_gate ... ok
    test infrastructure::matching::tests::vectors_reject_invalid_provider_data ... ok
    test infrastructure::matching::tests::semantic_demo_is_deterministic_and_ranked ... ok

    test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; finished in 0.00s
    ```

## 2. Logic Chain
1. **Schema Upgrade (`002_pgvector.sql`)**:
   - `profile_vectors` was expanded to store structured criteria: `tags TEXT[]`, `intent TEXT`, `exclusions TEXT[]`, `constraints JSONB`.
   - Backward compatibility was preserved using `ALTER TABLE profile_vectors ADD COLUMN IF NOT EXISTS ...`.
   - A dedicated `prompt_embeddings` table was added for search prompt embeddings and audit logs.
   - Appropriate indexes were created: HNSW vector cosine indexes for vector search, GIN indexes on `tags`, `exclusions`, and `constraints (jsonb_path_ops)`, and B-Tree indexes on `model` and `intent` to optimize hybrid search.
2. **Criteria Parsing (`matching.rs`)**:
   - `PromptCriteria` struct defines explicit fields: `country`, `gender`, `min_age`, `max_age`, `tags`, `intent`, `exclusions`, `mutual_constraints`.
   - Conversions `From<domain::entities::PromptCriteria>` and `From<PromptCriteria> for domain::entities::PromptCriteria` were implemented for cross-boundary interop.
   - `demo_prompt_criteria` extracts criteria deterministically, including hashtags (`#hiking`), hobby vocabulary (English and Thai), negation/exclusion prefixes ("no smoking", "-smoking", "without ...", "ไม่สูบบุหรี่"), relationship intent ("serious relationship", "dating", "friendship"), and age ranges.
   - `extract_prompt_criteria` provides LLM-agent extraction in production with safe deterministic fallback.
3. **Strict Hard Filtering (100% Satisfaction Gate)**:
   - `evaluate_candidate_hard_filters` evaluates each candidate profile:
     * Exclusions: Candidate is strictly excluded if any of their hobbies or attributes match user exclusions.
     * Mandatory Tags: Candidate is strictly excluded if they lack any tag explicitly requested by the user.
     * Intent: Candidate is strictly excluded if they express conflicting relationship intent.
     * Mutual Constraints: Candidate must satisfy searching user constraints, AND searching user must satisfy candidate preferences (target gender, location, age constraints, exclusions).
4. **Vector Similarity Ranking**:
   - Only candidates passing 100% of hard filters are evaluated for vector cosine similarity (`score_candidate`).
   - Non-compliant candidates are pruned prior to scoring.
   - Surviving candidates are ranked descending by cosine similarity score (`score`).
5. **Candidate Scoring Breakdown**:
   - `MatchScoreBreakdown` and `CandidateEvaluation` record vector similarity, matched tags, matched intent, hard filter status, and mutual constraint verification.
   - `MatchResult.reason` formats this structured breakdown cleanly alongside shared interests.

## 3. Caveats
- Production pgvector execution assumes PostgreSQL has the `vector` extension installed (`CREATE EXTENSION IF NOT EXISTS vector`).
- SQLite in-memory demo mode uses cached embedding vectors and deterministic embedding generation (`demo_embedding`).
- No files outside `backend/src/infrastructure/matching.rs` and `backend/migrations/002_pgvector.sql` were modified, respecting strict file ownership boundaries.

## 4. Conclusion
- The prompt matching engine now strictly enforces explicit user criteria (tags, intent, exclusions, mutual constraints) as hard filters before vector similarity ranking.
- pgvector schema and indexing support hybrid relational filtering and HNSW cosine distance retrieval.
- All 13 unit tests pass, compilation is clean, and full candidate scoring breakdown is provided.

## 5. Verification Method
- Compile check:
  ```bash
  cargo check --lib --manifest-path backend/Cargo.toml
  ```
- Run unit tests:
  ```bash
  cargo test --lib infrastructure::matching --manifest-path backend/Cargo.toml
  ```
- Invalidation conditions:
  * Any candidate possessing an excluded tag appears in match results.
  * Any candidate lacking mandatory tags appears in match results.
  * Any candidate failing mutual constraints appears in match results.
  * Candidates failing hard constraints are assigned vector similarity ranking.
