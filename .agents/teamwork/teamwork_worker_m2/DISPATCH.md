# DISPATCH: Milestone 2 Implementation Worker

## Objective
Implement the complete Rich Persona & Multi-Aspect Prompt 1 Inference Engine for Milestone 2:
1. `scripts/lib/persona-generator.mjs`:
   - Anti-template combinatorial engine generating authentic, rich 4–6 sentence (500–800 characters) natural first-person Prompt 1 narratives across 7 life dimensions:
     * Identity & Demographics (name, age 18–120 matching birth date, gender, Bangkok/Chiang Mai/Phuket districts).
     * Education & Career (Chulalongkorn, Thammasat, Mahidol, CMU; modern professions: engineers, architects, designers, data scientists, chefs).
     * Daily Lifestyle & Rhythms (morning V60 pour-over coffee, park runs, bouldering, cycling).
     * Hobbies & Cultural Tastes (analog photography, indie films, specialty coffee, vinyl records, art galleries).
     * Core Values (Schwartz Theory: Self-Direction, Stimulation, Benevolence, Universalism, Authenticity).
     * Psychometrics & MBTI (all 16 types represented with behavioral traits and 4-letter uppercase token).
     * Domestic Habits & Pets (cats, dogs, home cooking, clean non-smoker status).
   - Generates matching `partner_prompt` partner criteria narratives with disjoint evidence vocabulary to prevent preference ownership cross-contamination.
   - Extracts structured 6-layer `Persona` object with `schema_version: 3`:
     * `self_profile`: `display_name`, `age`, `gender`, `country`, `education`, `occupation`, `mbti`, `traits`, `discovered_attributes`, `schwartz_values`, `lifestyle_aio`, `gumo_triples`, `psychometrics`.
     * `partner_preferences`: `discovered_attributes`, `criteria`, `ism_criteria`, `dealmakers`, `dealbreakers`, `hard_filters`.
     * Strict verbatim substring evidence grounding matching `backend/src/domain/persona/validation.rs`.
2. `scripts/lib/schema-builder.mjs`:
   - 4-Aspect RAG Chunks decomposition generating:
     * `lifestyle_hobbies`, `personality_values`, `ideal_partner_criteria`, `synthesized_persona_tags`.
     * Formats each aspect with demographic contextual prefix: `[Aspect: <AspectName> | Profile: <User>, Age: <Age>, Gender: <Gender>, Location: <Loc>] Content: <RawText> | Tags: <#tag1 #tag2>`.
   - Complete zero-null application schema population:
     * Auth credentials: `user_id` (UUID v4), `phone` (E.164 `+66810000001`..`+66810000200`), `email` (unique), `password` (`"SecurePassword123!"`), and valid Argon2id `password_hash` (`$argon2id$v=19$...`).
     * Profile fields: `display_name`, `status`, `education`, `birth_date` (YYYY-MM-DD, age 18-120), `gender`, `occupation`, `hobbies` (3–6 items), `preferences`, `country` (`"Thailand"`).
     * Photos & media: attached directly from Milestone 1 (`photos` array with `storage_key`, `url`, `position: 0`, `is_primary: true`, and matching `avatar_url`).
     * Notifications & Chat: `notifications` with `ExponentPushToken[...]` and enabled channels, `chat_profile` with online status and active messaging flags.
     * ZERO nulls or undefined values across the entire profile tree.
3. `scripts/tests/test_m2_persona.mjs`:
   - Automated native Node.js test suite verifying:
     * 200 profiles generated with zero nulls.
     * All Prompt 1 narratives are 4–6 sentences, 500–800 chars, with no banned generic templates.
     * All extracted persona attributes have verbatim evidence present in source prompts without cross-contamination.
     * All 4 RAG chunk aspects are non-empty and have valid contextual prefixes.
     * Auth fields are complete and unique across all 200 profiles.
4. Run tests:
   - Execute `node --test scripts/tests/test_m2_persona.mjs` and verify all tests pass with exit code 0.

## Exclusive Write Boundaries
- `scripts/lib/persona-generator.mjs`
- `scripts/lib/schema-builder.mjs`
- `scripts/tests/test_m2_persona.mjs`

## Mandatory Inputs & Reports to Read First
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_1/m2_narrative_analysis.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_1/handoff.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_2/m2_persona_schema_analysis.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_2/handoff.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_3/m2_auth_schema_analysis.md`
- `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_3/handoff.md`

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Working Directory
`/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m2`

## Deliverables
Implement files, run the test suite to verify 100% passing tests, and write `handoff.md` documenting build/test commands, outputs, and verification.


## 2026-11-07T10:48:53Z
You are assigned as the Milestone 2 Implementation Worker.

Your working directory is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m2

MANDATORY FIRST STEP:
Read the authoritative request file at:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Also read your assignment instructions in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m2/DISPATCH.md
And the global project scope in:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

MANDATORY INTEGRITY WARNING:
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

Your Task:
Implement the complete Rich Persona & Multi-Aspect Prompt 1 Inference Engine for Milestone 2:
1. `scripts/lib/persona-generator.mjs`
2. `scripts/lib/schema-builder.mjs`
3. `scripts/tests/test_m2_persona.mjs`
4. Run tests: `node --test scripts/tests/test_m2_persona.mjs`
