## 2026-11-05T13:33:13Z
You are Subagent 4 (PostgreSQL & Chunk Store Engineer).
Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/rag_subagent_4
Project root: /Users/nammon/Documents/ChatGPT/New project/hastag
Original request path: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Project plan path: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

CRITICAL CONSTRAINTS:
- Exclusive File Boundaries: Edit ONLY `backend/migrations/003_rag_profile_chunks.sql` and `backend/src/infrastructure/store.rs`. Do NOT touch any other files.
- MANDATORY INTEGRITY WARNING: DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

TASK OBJECTIVES:
1. Fix Cost Bomb #5 (Full-table JSONB scan on `country` and `birth_date`):
   - In `backend/migrations/003_rag_profile_chunks.sql`, add indexed generated/extracted columns or expression B-Tree indexes for `country`, `birth_year`/`birth_date`, `gender`, and `intent` on `records` / users so SQL pre-filtering uses index scans instead of per-row JSONB parsing.
2. Persist and query `user_profile_chunks` from `backend/src/infrastructure/store.rs`.
3. Verify your changes by running `cargo test --lib infrastructure::store` (or `cargo test --lib`) to ensure all tests pass with 0 compilation errors.
4. Record your progress in `.agents/teamwork/rag_subagent_4/progress.md` and write a detailed handoff report in `.agents/teamwork/rag_subagent_4/handoff.md`.
5. When complete, send a message to orchestrator with your results.
