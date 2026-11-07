## 2026-11-05T12:15:31Z
You are Subagent 10 (Infra, Seed & E2E Verification) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_10/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

## Strict File Ownership
You exclusively own and may edit ONLY the following files:
- `infra/compose.yaml`
- `scripts/seed.mjs`
- `backend/tests/api_flow.rs`
- `e2e/matching.spec.ts`

Do NOT touch any other files to prevent merge conflicts.

## Tasks & Requirements
1. In `infra/compose.yaml`:
   - Configure Docker Compose services:
     * PostgreSQL with pgvector extension enabled on port 5432.
     * Redis on port 6379 with proper healthcheck.
     * Kafka (using KRaft mode or Zookeeper) with topics creation or auto-create enabled on port 9092.
   - Ensure network and volume settings allow easy local developer startup.

2. In `scripts/seed.mjs`:
   - Update seed data: seed sample users with phone numbers (`+10000000001`, `+10000000002`, etc.) instead of legacy usernames.
   - Seed prompt criteria, tags, exclusions, and test embedding vectors for testing strict prompt matching.

3. In `backend/tests/api_flow.rs`:
   - Update and implement Rust integration tests:
     * Phone + OTP authentication flow: request OTP, verify rate limiting cooldown, verify single-use OTP validation, verify failure on invalid code, verify verify-attempt lockout.
     * Notification & Outbox flow: trigger interest or message, verify notification stored in DB, verify outbox event created and processed, verify notification retrieval and mark-as-read.
     * Strict Prompt Matching: assert that candidates violating explicit criteria/exclusions are excluded, while matching candidates are ranked by similarity.

4. In `e2e/matching.spec.ts`:
   - Update Playwright E2E tests for phone+OTP login screen, prompt criteria input, matching result verification, and notification realtime handling.

5. Verification:
   - Run `cargo test` and `npx tsc --noEmit` and report test results.

## Mandatory Integrity Warning
DO NOT CHEAT. All implementations must be genuine. DO NOT hardcode test results, create dummy/facade implementations, or circumvent the intended task. A teamwork_auditor will independently verify your work. Integrity violations WILL be detected and your work WILL be rejected.

## Verification & Reporting
- Check compilation and tests (`cargo test` from `backend/`, test execution).
- Write your status updates in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_10/progress.md`.
- Write your final handoff report in `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_10/handoff.md`.
- Send a completion message back to the orchestrator using `send_message`.

## 2026-11-05T12:44:54Z
**Context**: Milestone M10 status check
**Content**: All other 9 subagents (Subagents 1 through 9) have successfully completed their milestones (domain, store, adapters, composition, matching, service, HTTP/WS, mobile auth & UI). How is progress on Milestone M10 (`infra/compose.yaml`, `scripts/seed.mjs`, `backend/tests/api_flow.rs`, `e2e/matching.spec.ts`)?
**Action**: Please provide a status update and estimated completion, or let us know if you need any assistance or if there are any blockers.

