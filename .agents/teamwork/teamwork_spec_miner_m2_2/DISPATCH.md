## 2026-11-06T04:14:09Z
You are dispatched as teamwork_spec_miner (Role: Offline Demo Extractor Spec Miner) for Milestone 2 (Iteration 1).
Your working directory is: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_m2_2

MANDATORY INSTRUCTIONS:
1. Read the original request file FIRST: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
2. Read the project scope document: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md
3. Read the prior survey specifications:
   - /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_survey_2/handoff.md
   - /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_worker_m1/handoff.md
4. Investigate `backend/src/infrastructure/persona.rs`.
5. Milestone 2 Scope: LLM Extraction Pipeline & Query Planner.
   Analyze and design the deterministic offline/demo fallback extractor (`demo_extract`):
   - Must parse unconstrained Thai and English narratives into the complete 6-layer Persona structure.
   - Extract GUMO triples, psychometrics (NEO/HEXACO), Schwartz values with stance, AIO dimensions, 4D taste vibe vector, ISM criteria, dealmakers, and dealbreakers using deterministic keyword and regex heuristics.
   - Ensure every extracted trait includes a genuine verbatim substring from the source narrative so it passes `validate_persona` with 0 validation errors.
   - Provide concrete, compilable code templates for `demo_extract` and all helper parsers.
6. Write your comprehensive specification report to: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_m2_2/handoff.md
7. When complete, send a message back to your orchestrator. Do NOT modify source code files.
