# DISPATCH — Forensic Auditor (Dynamic Attributes & Hybrid RAG Integrity)

## Mission
Conduct an independent forensic integrity audit of Milestone 2 (Dynamic LLM Extraction Pipeline & Dynamic Query Planner, and Mobile UI).

## Authoritative User Directives
Read `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`.
The user strictly mandates:
1. ZERO hardcoded filters and ZERO static keyword maps. All attributes must be dynamically extracted from user stories.
2. Direct integration with existing `HybridRagEngine`, `rag_chunks.rs`, and `query_planner.rs`.
3. Support for Google Gemini (AI Studio key) via OpenAI-compatible endpoint.
4. No dummy/facade implementations or fake test passes.

## Investigation Scope
- Backend:
  - `backend/src/domain/persona.rs`
  - `backend/src/domain/rag_chunks.rs`
  - `backend/src/infrastructure/persona.rs`
  - `backend/src/application/query_planner.rs`
  - `backend/.env.example`
- Mobile:
  - `mobile/src/lib/persona.ts`
  - `mobile/src/screens/PersonaScreen.tsx`
  - `mobile/src/screens/PersonaMatchesScreen.tsx`
- Worker handoff reports:
  - `.agents/teamwork/teamwork_worker_dyn_frontend/handoff.md`
  - `.agents/teamwork/teamwork_worker_dyn_backend/handoff.md`

## Forensic Integrity Checklist
1. Static Analysis:
   - Check if any static synonym maps, closed token whitelists, or hardcoded regex field extractors remain in active matching or planning paths.
   - Verify that `allowed()` in `domain/persona.rs` is open-ended while properly blocking prohibited sensitive inferences.
   - Verify that `mobile/src/screens/PersonaScreen.tsx` has zero instances of the fixed 7-row demographic table or `"ยังไม่ได้ระบุ"` placeholders.
2. Dynamic RAG Verification:
   - Verify that `HardFilterMetadata` dynamically stores `dynamic_dealbreakers` extracted by the LLM.
   - Verify that `query_planner.rs` constructs queries dynamically from persona attributes and ontology paths without static lookup tables.
3. Provider & Gemini Verification:
   - Verify authentic Gemini configuration support (`googleapis.com`, `GEMINI_API_KEY`, `gemini-2.5-flash`, `gemini-embedding-001`, `dimensions: 1536`).
   - Verify offline mock provider uses genuine recorded LLM JSON fixtures (`fixtures/recorded_personas/`) and unit-normalized embeddings, rather than hardcoded dummy strings.
4. Execution & Build Verification:
   - Run backend test suite:
     `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib`
     `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow`
     `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark`
   - Run frontend typecheck:
     `cd /Users/nammon/Documents/ChatGPT/New\ project/hastag/mobile && npm run typecheck`
5. Report:
   - Write full forensic audit report to `.agents/teamwork/teamwork_auditor_dyn/handoff.md`.
   - Explicitly declare the integrity verdict: `CLEAN` or `INTEGRITY VIOLATION`.
   - Remember: Your audit verdict is a binary veto.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. Integrity violations WILL be detected and work WILL be rejected.

## 2026-11-06T08:38:26Z
You are the Forensic Integrity Auditor for Milestone 2 Iteration 2.
Your working directory is /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_auditor_dyn/

Read:
1. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
2. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_auditor_dyn/DISPATCH.md
3. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_dyn_frontend/handoff.md
4. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_dyn_backend/handoff.md

Conduct a full forensic audit across backend and mobile:
- `backend/src/domain/persona.rs`
- `backend/src/domain/rag_chunks.rs`
- `backend/src/infrastructure/persona.rs`
- `backend/src/application/query_planner.rs`
- `backend/.env.example`
- `mobile/src/lib/persona.ts`
- `mobile/src/screens/PersonaScreen.tsx`
- `mobile/src/screens/PersonaMatchesScreen.tsx`

Verify:
- ZERO hardcoded filters, ZERO closed token whitelists, ZERO static synonym maps.
- Authentic integration with existing HybridRagEngine, rag_chunks, and query_planner.
- Authentic Google Gemini OpenAI-compatible configuration.
- Complete removal of fixed 7-row table and "ยังไม่ได้ระบุ" placeholders in mobile.
- Zero fake test passes or dummy facade implementations.
- Execute test commands:
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib`
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow`
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark`
  `cd /Users/nammon/Documents/ChatGPT/New\ project/hastag/mobile && npm run typecheck`

Write your forensic report to `teamwork_auditor_dyn/handoff.md` with explicit verdict: `CLEAN` or `INTEGRITY VIOLATION`.
Remember: Your verdict is a binary veto. Then notify parent with send_message.

MANDATORY INTEGRITY WARNING:
DO NOT CHEAT. All implementations must be genuine. Integrity violations WILL be detected and work WILL be rejected.
