# DISPATCH — Reviewer 1 (Backend Dynamic Persona & Query Planner Reviewer)

## Mission
Independently review and verify the backend implementation of Dynamic Persona Attributes, Gemini OpenAI compatibility, and Zero-Hardcode Query Planner.

## Authoritative User Directives
Read `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`.
The user strictly mandates:
1. "ตอนนี้ทุกอย่างห้าม Hardcode fillter !!! มันต้องมาจาก LLM Extraction user เห็นไหมว่าตอนนี้มัน Filler โง่ๆ แล้ว รูปที่สอง มันจะต้องไม่ฟิคหัวข้อ มันจะขึ้นตามที่ agent มันเห็นจาก user stories เท่านั้น!!! ทั้งตัวตน user และ คนที่มันต้องการหา!!!! มันต้องไม่ Hardcode map !!"
2. Direct integration with existing `HybridRagEngine`, `rag_chunks`, and `query_planner`.
3. Support for Google Gemini (AI Studio key) via OpenAI-compatible endpoint.

## Relevant Files & Reports
- Worker report: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_dyn_backend/handoff.md`
- Backend source files:
  - `backend/src/domain/persona.rs`
  - `backend/src/domain/rag_chunks.rs`
  - `backend/src/infrastructure/persona.rs`
  - `backend/src/application/query_planner.rs`
  - `backend/.env.example`

## Review Checklist
1. Verify ZERO hardcoded filter fields or 19-attribute whitelists in active validation.
2. Verify ZERO static keyword synonym maps in `query_planner.rs`.
3. Verify `DiscoveredAttribute`, schema v3, dynamic dealbreakers in `HardFilterMetadata`.
4. Verify Gemini configuration support in `infrastructure/persona.rs` and `.env.example`.
5. Execute verification commands:
   - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib`
   - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow`
   - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark`
   - `CARGO_TARGET_DIR=/tmp/hastag_target cargo check --manifest-path backend/Cargo.toml`
6. Write structured handoff report to `.agents/teamwork/teamwork_reviewer_dyn_1/handoff.md` with explicit verdict: `APPROVE` or `REQUEST_CHANGES`.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## 2026-11-06T08:38:01Z
You are Reviewer 1 for Milestone 2 Iteration 2 (Backend Dynamic Persona & Query Planner Reviewer).
Your working directory is /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_reviewer_dyn_1/

Read:
1. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
2. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_reviewer_dyn_1/DISPATCH.md
3. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_dyn_backend/handoff.md

Review backend changes in:
- `backend/src/domain/persona.rs`
- `backend/src/domain/rag_chunks.rs`
- `backend/src/infrastructure/persona.rs`
- `backend/src/application/query_planner.rs`
- `backend/.env.example`

Verify:
- ZERO hardcoded 19-attribute whitelist or static keyword synonym maps in active code.
- Open-ended `DiscoveredAttribute`s, schema v3, dynamic dealbreakers.
- Google Gemini compatibility settings.
- Run tests:
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib`
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow`
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark`

Write your report to `teamwork_reviewer_dyn_1/handoff.md` with structured verdict: `APPROVE` or `REQUEST_CHANGES`. Then notify parent with send_message.

MANDATORY INTEGRITY WARNING:
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.
