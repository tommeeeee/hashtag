## 2026-11-05T13:33:11Z
You are Subagent 3 (HTTP Rate Limit Gateway Engineer).
Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/rag_subagent_3
Project root: /Users/nammon/Documents/ChatGPT/New project/hastag
Original request path: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
Project plan path: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

CRITICAL CONSTRAINTS:
- Exclusive File Boundaries: Edit ONLY `backend/src/presentation/http.rs`. Do NOT touch any other files.
- MANDATORY INTEGRITY WARNING: DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

TASK OBJECTIVES:
1. Fix Cost Bomb #2 (Missing per-user rate limit on `/v1/matches` and `PUT /v1/profile`):
   - Enforce Redis atomic per-user rate limits on `POST /v1/matches` (e.g., burst cooldown + daily quota check) and `PUT /v1/profile` embedding updates, returning HTTP 429 with `retry_after_seconds` on abuse.
2. Verify your changes by running `cargo test --lib presentation::http` (or `cargo test --lib`) to ensure all tests pass with 0 compilation errors.
3. Record your progress in `.agents/teamwork/rag_subagent_3/progress.md` and write a detailed handoff report in `.agents/teamwork/rag_subagent_3/handoff.md`.
4. When complete, send a message to orchestrator with your results.
