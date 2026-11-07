## 2026-11-05T12:55:17Z
You are Subagent 10 Replacement (Infra, Seed & E2E Verification) upgrading the `hastag` codebase.

Your working directory for metadata and state is:
/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_10_gen2/

Before starting work, read the following files:
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
- /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/PROJECT.md

Note: All other 9 subagents have already finished their work!
- Subagent 1 defined domain entities and ports.
- Subagent 2 implemented Redis OTP Lua scripts & rate limiting (`adapters.rs`, `auth.rs`).
- Subagent 3 implemented PostgreSQL migrations & store for phone identity, notifications, outbox (`001_records.sql`, `store.rs`).
- Subagent 4 updated `Cargo.toml` and implemented composition Kafka & Redis outbox relay (`composition.rs`).
- Subagent 5 implemented strict prompt matching engine & pgvector migration (`matching.rs`, `002_pgvector.sql`).
- Subagent 6 implemented application service orchestration (`service.rs`).
- Subagent 7 exposed HTTP endpoints for OTP & notifications and upgraded `/ws` with Redis Pub/Sub (`http.rs`).
- Subagent 8 implemented mobile Phone+OTP auth UI and API client (`api.ts`, `App.tsx`, `ProfileScreen.tsx`).
- Subagent 9 implemented mobile prompt criteria UI and WebSocket notification sync (`DiscoverScreen.tsx`, `SocialScreen.tsx`).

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
     * PostgreSQL with pgvector (`pgvector/pgvector:pg16` or similar) on port 5432 with healthcheck.
     * Redis (`redis:7-alpine`) on port 6379 with proper healthcheck (`redis-cli ping`).
     * Kafka (`confluentinc/cp-kafka` in KRaft mode or Apache Kafka KRaft) on port 9092 with healthcheck.
   - Configure networks and volumes properly.

2. In `scripts/seed.mjs`:
   - Update seed data: seed sample users with phone numbers (`+10000000001`, `+10000000002`, etc.) matching the new schema.
   - Seed prompt criteria, tags, exclusions, and test embedding vectors for testing strict prompt matching.

3. In `backend/tests/api_flow.rs`:
   - Update/implement Rust integration tests:
     * Phone + OTP authentication flow: request OTP, verify rate limiting cooldown, verify single-use OTP validation, verify failure on invalid code, verify lockout after 5 attempts.
     * Notification & Outbox flow: trigger interest or message, verify notification stored in DB, verify outbox event created and processed, verify notification retrieval and mark-as-read.
     * Strict Prompt Matching: assert that candidates violating explicit criteria/exclusions are excluded, while matching candidates are ranked by similarity.

4. In `e2e/matching.spec.ts`:
   - Update Playwright E2E tests for phone+OTP login screen, prompt criteria input, matching result verification, and notification realtime handling.

5. Verification:
   - Run `cargo test` and `npx tsc --noEmit` and report test results.

## 2026-11-05T13:07:00Z
**Context**: Verification and handoff check
**Content**: We observed that `infra/compose.yaml`, `scripts/seed.mjs`, `backend/tests/api_flow.rs`, and `e2e/matching.spec.ts` have been updated with Docker Compose (PostgreSQL pgvector, Redis, Kafka KRaft), phone seed data, phone+OTP & strict prompt matching integration tests, and Playwright E2E flows. Are the verification commands (`cargo test`, `npx tsc --noEmit`) running or completed?
**Action**: Please update `progress.md`, write `handoff.md`, and report your verification results.

