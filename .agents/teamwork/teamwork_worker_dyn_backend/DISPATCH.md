## 2026-11-06T07:57:23Z
You are worker_dyn_backend (Role: Backend Dynamic Attribute & Gemini Worker).
Your working directory is: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_dyn_backend/

MANDATORY INTEGRITY WARNING:
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

MANDATORY FIRST STEP:
Read the verbatim original user request at:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Pay special attention to the user follow-up:
- "ตอนนี้ทุกอย่างห้าม Hardcode fillter !!! มันต้องมาจาก LLM Extraction user เห็นไหมว่าตอนนี้มัน Filler โง่ๆ แล้ว รูปที่สอง มันจะต้องไม่ฟิคหัวข้อ มันจะขึ้นตามที่ agent มันเห็นจาก user stories เท่านั้น!!! ทั้งตัวตน user และ คนที่มันต้องการหา!!!! มันต้องไม่ Hardcode map !!"
- "แก้ไปก่อนเดี๋ยวผมไปใส่ gemini API key จาก google ai stuido เอง !!!"
- Pipeline: Self prompt -> atomic SELF NODES (one node per trait/lifestyle/like/fact with label, category, evidence, open ontology_path, vibe vector, optional research tag) -> stored in RAG. Partner prompt -> atomic PREFERENCE NODES -> used as query in RAG search against other users' self nodes.

Read the architectural proposals at:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_dyn_backend/handoff.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_dyn_query/handoff.md

Exclusive Write Ownership:
- `backend/src/domain/persona.rs`
- `backend/src/domain/rag_chunks.rs`
- `backend/src/infrastructure/persona.rs`
- `backend/src/application/query_planner.rs`
- `backend/.env.example`

Implementation Requirements:
1. `backend/src/domain/persona.rs`:
   - Implement `DiscoveredAttribute` and `AttributeFilterType` (`Flexible`, `SoftPreference`, `Dealmaker`, `Dealbreaker`).
   - Add `discovered_attributes: Vec<DiscoveredAttribute>` to `SelfProfile` and `PartnerPreferences`.
   - Remove the closed 19-attribute whitelist in trait validation (`matches!(attribute, ...)`), allowing open-ended discovery. Keep legacy demographic fields with `#[serde(default)]` for DB compatibility, but remove them from required schema.
2. `backend/src/domain/rag_chunks.rs`:
   - Add `DynamicDealbreaker` to `HardFilterMetadata` to capture any dealbreaker dynamically extracted by the LLM.
3. `backend/src/infrastructure/persona.rs` & `.env.example`:
   - Upgrade JSON Schema to v3: define `discovered_attributes` as an open-ended dynamic array. Omit fixed demographic fields from required schema.
   - Configure Google Gemini OpenAI compatibility: support `AI_BASE_URL=https://generativelanguage.googleapis.com/v1beta/openai`, `GEMINI_API_KEY` alias, default `gemini-2.5-flash` and `gemini-embedding-001`, and `EMBEDDING_DIMENSIONS`. Relax strict mode when base URL contains `googleapis.com`.
   - Update `.env.example` with commented Gemini section and documentation.
   - Create recorded LLM JSON test fixtures for offline test runs, phasing out keyword demo extraction.
4. `backend/src/application/query_planner.rs`:
   - Completely remove `synonym_map` and the 50-word static keyword map.
   - Derive hashtags dynamically from LLM `ontology_path` tokens (e.g. `lifestyle/social/drinking` -> `#drinking`, `#social`) and attribute values (e.g. `#ทาสแมว`).
   - Implement `plan_from_persona` synthesizing all 4 aspect subqueries and reverse reciprocal probe from `discovered_attributes`.
   - Populate dynamic dealbreakers into `HardFilterMetadata`.
5. Run verification tests:
   `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib`
   `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow`
   `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark`
   `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test api_flow`

Deliver your structured handoff report to:
`/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_dyn_backend/handoff.md`
Then notify me via send_message.

## 2026-11-06T07:59:20Z
**Context**: CRITICAL USER FLOW REVISION: PROMPT 1 vs PROMPT 2 SEPARATION
**Content**: Authoritative flow update:
1. **Prompt 1 (Identity Onboarding)**: One-time setup at sign-up. LLM extracts atomic SELF NODES -> embedded -> persisted with user in RAG store. Editable anytime via Profile screen (re-extracts and re-embeds). Prompt 1 is NOT merged into searches — it defines who the user is so OTHER users can search and match with them!
2. **Prompt 2 (Conversational Search)**: Dedicated conversational search screen used unlimited times. User types partner criteria; agent converses, asks probing follow-ups ("ขุดคุ้ย"), refines across turns. Each turn's accumulated PREFERENCE NODES query OTHER users' persisted SELF NODES via RAG search.
3. **Endpoints / Use Cases**:
   - `POST /v2/persona/self` (or onboarding extract): extracts & persists user's self nodes.
   - `POST /v2/search/chat` (conversational search): accepts conversational partner prompt + session history, extracts preference nodes, asks probing follow-ups, and performs RAG search against other users' persisted self nodes.
   - Keep reciprocal harmonic mean calculation (`RECON`) as a mutual compatibility indicator when the candidate has saved preferences.
**Action**: Implement backend endpoints and persistence supporting this separated onboarding + conversational search pipeline.
