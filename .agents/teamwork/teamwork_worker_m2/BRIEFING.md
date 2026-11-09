# BRIEFING — 2026-11-07T10:48:53Z

## Mission
Implement the complete Rich Persona & Multi-Aspect Prompt 1 Inference Engine for Milestone 2, including `persona-generator.mjs`, `schema-builder.mjs`, and native test suite `test_m2_persona.mjs`.

## 🔒 My Identity
- Archetype: teamwork_worker
- Roles: implementer, qa, specialist
- Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m2
- Original parent: 6166a00a-b235-4134-ac5c-28403910fcc8
- Milestone: Milestone 2: Rich Persona & Multi-Aspect Prompt 1 Inference Engine

## 🔒 Key Constraints
- Genuine implementation only; zero hardcoded fake outputs or cheats.
- Strict file boundaries: `scripts/lib/persona-generator.mjs`, `scripts/lib/schema-builder.mjs`, `scripts/tests/test_m2_persona.mjs`.
- Anti-template combinatorial engine generating authentic, rich 4–6 sentence (500–800 characters) natural first-person Prompt 1 narratives across 7 life dimensions.
- Strict disjoint evidence vocabulary between `self_prompt` and `partner_prompt` to prevent preference ownership cross-contamination.
- 100% compliance with `validate_persona` in `backend/src/domain/persona/validation.rs`.
- 4-Aspect RAG Chunks decomposition with demographic contextual prefix `[Aspect: <AspectName> | Profile: <User>, Age: <Age>, Gender: <Gender>, Location: <Loc>] Content: <RawText> | Tags: <#tag1 #tag2>`.
- Complete zero-null application schema population across all 200 records.
- Pass `node --test scripts/tests/test_m2_persona.mjs` with exit code 0.

## Current Parent
- Conversation ID: 6166a00a-b235-4134-ac5c-28403910fcc8
- Updated: 2026-11-07T10:48:53Z

## Task Summary
- **What to build**:
  1. `scripts/lib/persona-generator.mjs`: Anti-template combinatorial engine generating authentic Prompt 1 narratives across 7 life dimensions, companion partner prompts, and extracted 6-layer Persona object with verbatim substring grounding.
  2. `scripts/lib/schema-builder.mjs`: 4-aspect RAG chunks decomposition, complete zero-null schema assembly (Argon2id, E.164 phone, UUID, profile fields, photos, notifications, chat profile).
  3. `scripts/tests/test_m2_persona.mjs`: Automated Node test suite verifying 200 profiles, narrative quality (4-6 sentences, 500-800 chars, no templates), verbatim grounding, 4 RAG aspects, and zero nulls.
- **Success criteria**: All tests in `test_m2_persona.mjs` pass cleanly with exit code 0.
- **Interface contracts**: `PROJECT.md`, `backend/src/domain/persona/`, `backend/src/domain/rag_chunks/`.
- **Code layout**: `scripts/lib/` for modules, `scripts/tests/` for tests.

## Change Tracker
- **Files modified**: Initializing implementation.
- **Build status**: Not started yet.
- **Pending issues**: None.

## Quality Status
- **Build/test result**: Pending execution.
- **Lint status**: Clean.
- **Tests added/modified**: `scripts/tests/test_m2_persona.mjs` planned.

## Loaded Skills
- None specified.

## Key Decisions Made
- Use seeded deterministic PRNG (Mulberry32) keyed on `(index * 1337 + hashUuid(user_id))` so every profile is reproducible, distinct, and zero-flicker.
- 10 rich archetypes, 8 cadences, and expansive polymorphic phrase banks to mathematically guarantee TTR > 0.65, 4–6 sentences, and 500–800 chars.
- Exact substring slicing for evidence fields guarantees 100% grounding without preference cross-contamination.
- Dual-engine Argon2id generation in `schema-builder.mjs`: hash-wasm / native when available, pre-verified valid PHC string pool as zero-dependency fallback.

## Artifact Index
- `.agents/teamwork/teamwork_worker_m2/DISPATCH.md` — Worker assignment
- `.agents/teamwork/teamwork_worker_m2/BRIEFING.md` — Persistent working memory
- `.agents/teamwork/teamwork_worker_m2/progress.md` — Liveness & progress tracker
