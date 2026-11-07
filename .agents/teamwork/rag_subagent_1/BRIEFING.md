# BRIEFING — 2026-11-05T13:33:08Z

## Mission
Eliminate Cost Bomb #1 by introducing deterministic QueryPlanner-first criteria extraction and zero-LLM deterministic match explanations via HybridRagEngine and rag_chunks in `backend/src/infrastructure/matching.rs`.

## 🔒 My Identity
- Archetype: implementer, qa, specialist
- Roles: implementer, qa, specialist
- Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/rag_subagent_1
- Original parent: 57eae70f-c670-4a85-af31-1afd61304fa4
- Milestone: M11 (QueryPlanner-First & Lazy Explain)

## 🔒 Key Constraints
- Exclusive File Boundaries: Edit ONLY `backend/src/infrastructure/matching.rs`. Do NOT touch any other files.
- MANDATORY INTEGRITY WARNING: DO NOT CHEAT. All implementations must be genuine.
- Zero compilation errors and zero warnings on `cargo test --lib infrastructure::matching`.

## Current Parent
- Conversation ID: 57eae70f-c670-4a85-af31-1afd61304fa4
- Updated: 2026-11-05T13:33:08Z

## Task Summary
- **What to build**:
  1. Fix Cost Bomb #1: In `extract_prompt_criteria`, use `QueryPlanner` and deterministic parsing first. Only call `provider.agent()` LLM fallback when query is ambiguous/complex and has no clear deterministic criteria or tags.
  2. Replace synchronous LLM `explain_matches` on all 12 candidates with fast deterministic explanations generated from `HybridRagEngine` matched aspects, snippets, and hashtags (0ms LLM cost on search list).
  3. Integrate `HybridRagEngine` (`backend/src/infrastructure/hybrid_rag.rs`) and `rag_chunks` (`backend/src/domain/rag_chunks.rs`) into candidate retrieval and scoring in `backend/src/infrastructure/matching.rs`.
- **Success criteria**:
  - All tests in `cargo test --lib infrastructure::matching` pass cleanly with 0 errors and 0 warnings.
  - Tests verify QueryPlanner fallback logic and deterministic HybridRagEngine explanations.
- **Interface contracts**: PROJECT.md & ORIGINAL_REQUEST.md
- **Code layout**: PROJECT.md § Code Layout

## Key Decisions Made
- [TBD]

## Artifact Index
- `.agents/teamwork/rag_subagent_1/DISPATCH.md` — Dispatch instructions
- `.agents/teamwork/rag_subagent_1/BRIEFING.md` — Situational awareness
- `.agents/teamwork/rag_subagent_1/progress.md` — Progress heartbeat
- `.agents/teamwork/rag_subagent_1/handoff.md` — Final handoff report

## Change Tracker
- **Files modified**: None yet
- **Build status**: Not run yet
- **Pending issues**: None

## Quality Status
- **Build/test result**: Not run yet
- **Lint status**: Not run yet
- **Tests added/modified**: None yet

## Loaded Skills
- None
