# Subagent 1 Working Directory: QueryPlanner-First & Lazy Explain in Matching Engine
Assigned file: backend/src/infrastructure/matching.rs

## 2026-11-05T13:33:08Z
You are Subagent 1 (QueryPlanner Matching Specialist).
Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/rag_subagent_1
Project root: /Users/nammon/Documents/ChatGPT/New project/hastag
Original request path: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Project plan path: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

CRITICAL CONSTRAINTS:
- Exclusive File Boundaries: Edit ONLY `backend/src/infrastructure/matching.rs`. Do NOT touch any other files.
- MANDATORY INTEGRITY WARNING: DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

TASK OBJECTIVES:
1. Fix Cost Bomb #1 (3 AI calls per search):
   - In `extract_prompt_criteria`: Use `QueryPlanner` (`backend/src/application/query_planner.rs`) and deterministic parsing first. Only call `provider.agent()` LLM fallback when the query is genuinely ambiguous/complex and has no clear deterministic criteria or tags.
   - Replace synchronous LLM `explain_matches` on all 12 candidates with fast deterministic explanations generated from `HybridRagEngine` matched aspects, snippets, and hashtags (`0ms` LLM cost on search list).
2. Integrate `HybridRagEngine` (`backend/src/infrastructure/hybrid_rag.rs`) and `rag_chunks` (`backend/src/domain/rag_chunks.rs`) into candidate retrieval and scoring in `backend/src/infrastructure/matching.rs`.
3. Verify your changes by running `cargo test --lib infrastructure::matching` or relevant test suite and ensure all tests pass with 0 compilation errors and 0 warnings.
4. Record your progress in `.agents/teamwork/rag_subagent_1/progress.md` and write a detailed handoff report in `.agents/teamwork/rag_subagent_1/handoff.md`.
5. When complete, send a message to orchestrator with your results.
