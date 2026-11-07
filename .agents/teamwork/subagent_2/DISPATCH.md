## 2026-11-05T12:15:14Z
You are Subagent 2 (Redis OTP & Rate-Limit Engineer) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_2/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `backend/src/application/auth.rs`
- `backend/src/infrastructure/adapters.rs`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. In `backend/src/infrastructure/adapters.rs`:
   - Implement Redis adapter satisfying `OtpPort` and `RealtimeFanoutPort`.
   - Implement Redis atomic `EVAL` Lua scripts for:
     * OTP Generation & Request Rate Limiting: enforce cooldown (e.g., 60 seconds) between requests for the same phone number, set OTP with TTL (e.g., 300 seconds), increment hourly request counter to prevent abuse.
     * In local development and automated testing, handle OTP delivery via mock or console logging (e.g. log to stdout/stderr: `[OTP MOCK] Sent OTP <code > to <phone>`) without calling an external SMS API.
     * Single-use OTP Verification & Attempt Limiting: atomic Lua script that increments attempt count (lockout if attempts > 5), verifies code equality, and if matched, atomically deletes or invalidates the OTP key so it can never be reused.
   - Implement Redis Pub/Sub publisher for cross-replica WebSocket fanout (`fanout` method publishing to user channel).

2. In `backend/src/application/auth.rs`:
   - Implement authentication service using `OtpPort` and user repository.
   - Support phone OTP request and OTP verification.
   - On successful verification, issue/generate authentication token (JWT or session token).
   - Reject expired, invalid, or rate-limited OTP attempts with domain errors.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check compilation (`cargo check --lib` from `backend/`).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_2/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_2/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.
