# BRIEFING — 2026-11-06T07:58:00Z

## Mission
Investigate and design backend dynamic attribute schema, domain entities, Gemini AI Studio compatibility, and recorded LLM JSON fixtures, eliminating hardcoded filter slots.

## 🔒 My Identity
- Archetype: explorer
- Roles: Backend Dynamic Attribute & Gemini Schema Explorer
- Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_dyn_backend/
- Original parent: 76efe3e1-c312-4c06-8fe0-9630ff31bab6
- Milestone: Dynamic Attribute & Gemini Compatibility Overhaul

## 🔒 Key Constraints
- Read-only investigation — do NOT implement directly in production files; deliver proposals and compilable code snippets in handoff.md and working directory.
- Strictly eliminate hardcoded filter slots and fixed rows (age, country, education, occupation, mbti, etc.) when absent.
- Ensure Google Gemini compatibility (`https://generativelanguage.googleapis.com/v1beta/openai`, `GEMINI_API_KEY`, `gemini-2.5-flash`, `gemini-embedding-001`).
- Address Gemini structured output / JSON schema idiosyncrasies (strict mode, nullable unions).

## Current Parent
- Conversation ID: 76efe3e1-c312-4c06-8fe0-9630ff31bab6
- Updated: 2026-11-06T07:58:00Z

## Investigation State
- **Explored paths**:
  - `backend/src/domain/persona.rs` (SelfProfile, PartnerPreferences, validate_persona, allowed whitelist)
  - `backend/src/domain/rag_chunks.rs` (decompose_user_profile, extract_hard_filter_metadata)
  - `backend/src/infrastructure/persona.rs` (ProviderPersonaAI, JSON schema v2, embedding dimensions)
  - `backend/src/infrastructure/matching.rs` (demo_prompt_criteria, keyword maps)
  - `mobile/src/screens/PersonaScreen.tsx` & `mobile/src/lib/persona.ts` (Facts component with 7 hardcoded rows)
  - `.env.example`, `backend/Cargo.toml`, `fixtures/`
- **Key findings**:
  - Root cause of user frustration: schema v2 forced `display_name`, `age`, `gender`, `country`, `education`, `occupation`, `mbti` into `required`, causing UI `Facts` component to render 7 rigid rows with "ยังไม่ได้ระบุ" placeholders.
  - Domain validation function `allowed()` restricted attributes to 19 fixed tokens.
  - Demo extractor in `matching.rs` used brittle keyword regex splitting.
  - Gemini compatibility requires omitting `strict: true`, avoiding nullable union types, and supporting `GEMINI_API_KEY`, `gemini-2.5-flash`, and `gemini-embedding-001`.
- **Unexplored areas**: None for this investigation scope.

## Key Decisions Made
- Transitioned to the Authoritative Atomic Node Pipeline: `SelfNode` for self-narrative discrete attributes and `PreferenceNode` for partner query probes.
- Designed JSON Schema v3 with zero nullable unions and zero null enums, guaranteeing 100% compatibility across both OpenAI and Google Gemini.
- Formulated `ProviderPersonaAI` in `infrastructure/persona.rs` and `.env.example` to seamlessly detect Google AI Studio endpoints and apply Gemini-appropriate models and schema flags.
- Replaced the keyword demo extractor with recorded LLM JSON fixtures (`fixtures/recorded_personas/mali_thai_creative.json`).

## Artifact Index
- handoff.md — Complete architectural proposal and compilable code snippets
- DISPATCH.md — Dispatched instructions and authoritative pipeline definition
- progress.md — Heartbeat and status
