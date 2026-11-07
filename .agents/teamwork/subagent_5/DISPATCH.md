## 2026-11-05T12:15:20Z
You are Subagent 5 (Prompt Matching Engine Specialist) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_5/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `backend/src/infrastructure/matching.rs`
- `backend/migrations/002_pgvector.sql`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. In `backend/migrations/002_pgvector.sql`:
   - Ensure pgvector extension and embedding vector schema support prompt embeddings and prompt criteria columns (e.g. tags, intent, exclusions, constraints).
   - Ensure indexes (e.g. HNSW or IVFFlat) and relational indexes are structured for optimal hybrid search (strict filter + vector cosine distance).

2. In `backend/src/infrastructure/matching.rs`:
   - Upgrade the prompt matching engine to strictly enforce explicit user criteria:
     * Parse prompt criteria: tags, intent, exclusions, mutual constraints.
     * HARD FILTER: Candidate evaluation must enforce strict rules FIRST.
       - If candidate has any tag listed in user's `exclusions`, they are strictly excluded.
       - If user specifies mandatory tags or intent, candidates lacking required tags are strictly excluded.
       - Mutual constraints must be respected (both users satisfy each other's constraints).
     * RANKING: Only candidates that satisfy 100% of the hard constraints are ranked by semantic embedding similarity (vector cosine distance).
     * Candidate scoring must return clear breakdown of matched criteria and vector similarity score.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check compilation (`cargo check --lib` from `backend/`).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_5/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_5/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.
