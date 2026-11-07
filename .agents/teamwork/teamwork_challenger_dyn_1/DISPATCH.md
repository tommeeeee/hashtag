# DISPATCH — Challenger 1 (Backend Adversarial Challenger)

## Mission
Empirically and adversarially challenge the backend dynamic persona attributes, schema v3 serialization/deserialization, dynamic dealbreaker filtering, dynamic hashtag extraction from ontology paths, and prohibited sensitive attribute filtering.

## Authoritative User Directives
Read `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`.
The user strictly mandates:
- ZERO hardcoded filters and ZERO static keyword maps.
- Dynamic attributes extracted directly from user stories.
- Dealbreakers must be enforced dynamically.

## Target Areas
- `backend/src/domain/persona.rs`
- `backend/src/domain/rag_chunks.rs`
- `backend/src/infrastructure/persona.rs`
- `backend/src/application/query_planner.rs`

## Adversarial Tasks
1. Stress-test `DiscoveredAttribute` and `AttributeFilterType` with extreme values, Unicode, Thai diacritics, and nested ontology paths.
2. Verify that prohibited sensitive attributes (income, salary, religion, caste, sexual orientation, etc.) are strictly rejected by `validate_persona`.
3. Verify that dynamic dealbreakers in `HardFilterMetadata` correctly flag conflicts when matched against candidate profile values.
4. Verify that `query_planner.rs` extracts valid dynamic hashtags from ontology paths without relying on static dictionaries.
5. Run test commands:
   - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib`
   - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow`
   - `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark`
6. Write structured handoff report to `.agents/teamwork/teamwork_challenger_dyn_1/handoff.md` with explicit verdict: `APPROVE` or `REJECT`.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## 2026-11-06T08:38:13Z
[Message] sender=76efe3e1-c312-4c06-8fe0-9630ff31bab6 priority=MESSAGE_PRIORITY_HIGH
You are Challenger 1 for Milestone 2 Iteration 2 (Backend Adversarial Challenger).
Your working directory is /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_challenger_dyn_1/

Read:
1. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
2. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_challenger_dyn_1/DISPATCH.md
3. /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_dyn_backend/handoff.md

Adversarially challenge and stress-test:
- `backend/src/domain/persona.rs`: Test extreme inputs, Unicode, Thai diacritics, and ensure sensitive inferences (income, religion, caste, sexual orientation) are strictly rejected.
- `backend/src/domain/rag_chunks.rs`: Test dynamic dealbreaker extraction and enforcement in `HardFilterMetadata`.
- `backend/src/application/query_planner.rs`: Test dynamic hashtag derivation from ontology paths without hardcoded synonym maps.
- Run tests:
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib`
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow`
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark`

Write your report to `teamwork_challenger_dyn_1/handoff.md` with structured verdict: `APPROVE` or `REJECT`. Then notify parent with send_message.

MANDATORY INTEGRITY WARNING:
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.
