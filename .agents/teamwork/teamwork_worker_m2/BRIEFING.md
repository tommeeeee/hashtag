# BRIEFING — 2026-11-06T04:25:00Z

## Mission
Implement Milestone 2: Upgrade LLM Extraction Pipeline (`infrastructure/persona.rs`) with 6-layer Structured Outputs schema, voice-separated system prompt, robust deterministic fallback parser (`demo_extract`), and build `QueryPlanner::plan_from_persona` (`application/query_planner.rs`) with 4 aspect sub-queries and 35+ bilingual taxonomy clusters.

## 🔒 My Identity
- Archetype: teamwork_worker
- Roles: implementer, qa, specialist
- Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m2
- Original parent: 76efe3e1-c312-4c06-8fe0-9630ff31bab6
- Milestone: Milestone 2 (LLM Extraction Pipeline & Query Planner)

## 🔒 Key Constraints
- Genuine implementation only; zero hardcoded fake outputs or cheats.
- Strict ownership: `backend/src/infrastructure/persona.rs`, `backend/src/application/query_planner.rs`, and helper in `backend/src/domain/persona.rs`.
- Verbatim evidence substring extraction without preference ownership cross-contamination.
- Zero validation errors when running `validate_persona` on extracted personas.
- Pass `cargo test --manifest-path backend/Cargo.toml --lib` and integration tests (`two_prompt_flow`, `rag_recall_benchmark`, `api_flow`).

## Current Parent
- Conversation ID: 76efe3e1-c312-4c06-8fe0-9630ff31bab6
- Updated: 2026-11-06T04:25:00Z

## Task Summary
- **What to build**:
  1. `infrastructure/persona.rs`: OpenAI Structured Outputs JSON schema (schema_version: 2), master system prompt, full deterministic 6-layer `demo_extract` with genuine verbatim quotes and 0 validation errors.
  2. `application/query_planner.rs`: `plan_from_persona` returning 4 AspectSubQueries with forward/reverse reciprocal balancing, 35+ bilingual taxonomy clusters, HardFilterMetadata integration.
  3. Optional: Clean up FIND-M1-01 in `backend/src/domain/persona.rs`.
- **Success criteria**: All tests pass cleanly (`cargo test --manifest-path backend/Cargo.toml --lib`, `two_prompt_flow`, `rag_recall_benchmark`, `api_flow`).
- **Interface contracts**: `backend/src/domain/persona.rs`, `backend/src/domain/rag_chunks.rs`, `backend/src/application/query_planner.rs`.

## Change Tracker
- **Files modified**:
  - `backend/src/infrastructure/persona.rs`: Structured Outputs schema v2, master prompt, complete 6-layer `demo_extract` with verbatim evidence substrings and unit tests.
  - `backend/src/application/query_planner.rs`: `plan_from_persona` returning 4 AspectSubQueries with forward/reverse reciprocal balancing, 45+ bilingual synonym clusters, and unit tests.
  - `backend/src/domain/persona.rs`: Cleaned up FIND-M1-01 to delegate to `extract_hard_filter_metadata(self)`.
- **Build status**: PASS (lib: 98/98, two_prompt_flow: 4/4, rag_recall_benchmark: 1/1, api_flow: 7/7)
- **Pending issues**: None

## Quality Status
- **Build/test result**: All 110 tests passed with 0 errors
- **Lint status**: Clean on all modified files
- **Tests added/modified**:
  - `backend/src/infrastructure/persona.rs`: `test_demo_extract_thai_complete_6layer_persona`, `test_demo_extract_english_complete_6layer_persona`
  - `backend/src/application/query_planner.rs`: `test_plan_from_persona_6layer`

## Loaded Skills
- None specified

## Key Decisions Made
- Reverse perspective query invariant: candidate Chunk 3 (`IdealPartnerCriteria`) contains candidate preferences, so seeker queries Chunk 3 with seeker's own self profile summary ($B \to A$).
- Verbatim evidence substring grounding: traits in `self_profile` strictly use substrings from `self_prompt`, traits in `partner_preferences` strictly use substrings from `partner_prompt`.
- Target compilation directory: Use local `/tmp/hastag_target` to avoid macOS iCloud Drive (`bird`) sync contention on `~/Documents`.

## Artifact Index
- `.agents/teamwork/teamwork_worker_m2/DISPATCH.md` — Dispatch message
- `.agents/teamwork/teamwork_worker_m2/BRIEFING.md` — Situational awareness
- `.agents/teamwork/teamwork_worker_m2/progress.md` — Liveness & progress tracking
