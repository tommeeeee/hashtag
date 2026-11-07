## 2026-11-06T03:12:09Z
You are dispatched as teamwork_spec_miner (Role: Domain Type Specs & Compatibility Miner) for Milestone 1 (Iteration 1).
Your working directory is: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_m1_3

MANDATORY INSTRUCTIONS:
1. Read the original request file FIRST: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
2. Read the project scope document: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md
3. Read the prior survey specification: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_survey_2/handoff.md
4. Investigate `backend/src/domain/persona.rs` and `backend/src/domain/rag_chunks.rs`.
5. Milestone 1 Scope: 6-Layer Taxonomy & Persona RAG Domain Entities.
   File boundaries: `backend/src/domain/persona.rs`, `backend/src/domain/rag_chunks.rs`.
   Provide exact, compilable Rust type definitions, structs, enums, serde tags, and validation rules:
   - Ensure all existing fields on `Persona`, `SelfProfile`, `PartnerPreferences`, `EvidenceTrait`, `Criterion`, and `ProfileChunk` remain intact or have backward-compatible defaults (`#[serde(default)]`).
   - Define exact data structures for GUMO triples, Durability enum, NEO-PI-R 30 facets, HEXACO, Schwartz 19 values with stance, AIO 21 dimensions, 4D taste vibe vector, ISM criteria, dealmakers, and dealbreakers.
   - Define conversion methods: `Persona::to_user_profile_input() -> UserProfileInput` and `Persona::to_profile_chunks() -> Vec<ProfileChunk>`.
6. Write your comprehensive specification report to: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_m1_3/handoff.md
7. When complete, send a message back to your orchestrator. Do NOT modify source code files.
