# DISPATCH — Worker (Milestone 2 Iteration 3: Dynamic Hardening & Model Alignment Worker)

## Mission
Implement the complete fix blueprint designed by the 3 Explorers to resolve Challenger 1's adversarial findings and configure the active Gemini model.

## Authoritative User Directives & Inputs
Read:
1. `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`
2. Explorer 1 Blueprint: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_it3_1/handoff.md`
3. Explorer 2 Blueprint: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_it3_2/handoff.md`
4. Explorer 3 Blueprint: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_it3_3/handoff.md`
5. Challenger 1 Report: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_challenger_dyn_1/handoff.md`

## Files Owned Exclusively
- `backend/src/domain/persona.rs`
- `backend/src/infrastructure/hybrid_rag.rs`
- `backend/src/infrastructure/persona.rs`
- `backend/.env.example`
- `backend/tests/challenger_dyn_backend_tests.rs`

## Implementation Tasks
1. **Sensitive Attribute Rejection in `domain/persona.rs`**:
   - In `validate_persona`, iterate through `discovered_attributes` for both `SelfProfile` and `PartnerPreferences`.
   - Call `allowed(&attr.label)` and `allowed(&attr.dimension)`. Reject with `"Prohibited sensitive or inferred attribute"` if either returns false.
2. **Dynamic Dealbreaker Enforcement in `infrastructure/hybrid_rag.rs`**:
   - In `matches_hard_filters`, check `filter.dynamic_dealbreakers` against candidate metadata, habits, tags, traits, and ontology paths.
   - Reject candidate (`return false`) if a forbidden value or conflicting dealbreaker matches.
3. **Schema v3 Reciprocal Scoring in `domain/persona.rs`**:
   - In `score_pair` / `direction`, ensure personas with pure `discovered_attributes` evaluate mutual compatibility (via semantic / ontology path alignment) rather than returning 0.0.
4. **Google Gemini Model Update**:
   - Update `AGENT_MODEL` default from `gemini-2.5-flash` to `gemini-3.5-flash-lite` in `backend/src/infrastructure/persona.rs` and `backend/.env.example`.
5. **Empirical Verification**:
   - Execute:
     - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib`
     - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow`
     - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark`
     - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests`
     - `CARGO_TARGET_DIR=/tmp/hastag_target cargo check --manifest-path backend/Cargo.toml`
   - All tests must pass cleanly.

## Deliverables
- Write structured report to `.agents/teamwork/teamwork_worker_m2_it3/handoff.md`.
- Send completion message to parent.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.


## 2026-11-06T09:02:10Z
[Message from Parent 76efe3e1-c312-4c06-8fe0-9630ff31bab6]
You are the Worker for Milestone 2 Iteration 3 (Dynamic Hardening & Model Alignment Worker).
Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m2_it3/
Implement all required fixes in:
- `backend/src/domain/persona.rs` (sensitive attribute validation on discovered_attributes, reciprocal scoring in score_pair for schema v3)
- `backend/src/infrastructure/hybrid_rag.rs` (enforce dynamic dealbreakers in matches_hard_filters)
- `backend/src/infrastructure/persona.rs` and `backend/.env.example` (default AGENT_MODEL to gemini-3.5-flash-lite)
- `backend/tests/challenger_dyn_backend_tests.rs` (ensure all tests pass)
