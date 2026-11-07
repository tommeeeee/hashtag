# BRIEFING — 2026-11-05T12:17:00Z

## Mission
Upgrade infrastructure configuration (Docker Compose for Postgres+pgvector, Redis, Kafka), update seed script with phone-based fixtures and prompt criteria, implement Rust integration tests in backend/tests/api_flow.rs covering Phone+OTP, Notification/Outbox, and Strict Prompt Matching, and update Playwright E2E tests in e2e/matching.spec.ts.

## 🔒 My Identity
- Archetype: subagent_10
- Roles: implementer, qa, specialist
- Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/subagent_10
- Original parent: d14d9836-6d82-4585-97d4-f3ce0e4d7785
- Milestone: M10 (Infra, Seed & E2E Verification)

## 🔒 Key Constraints
- Exclusively own and edit ONLY:
  - infra/compose.yaml
  - scripts/seed.mjs
  - backend/tests/api_flow.rs
  - e2e/matching.spec.ts
- DO NOT touch any other files to prevent merge conflicts.
- DO NOT CHEAT: all implementations must be genuine, maintaining real state and verification.

## Current Parent
- Conversation ID: d14d9836-6d82-4585-97d4-f3ce0e4d7785
- Updated: 2026-11-05T12:17:00Z

## Task Summary
- **What to build**:
  1. `infra/compose.yaml`: PostgreSQL with pgvector (5432), Redis with healthcheck (6379), Kafka with KRaft (9092), network & volumes for local dev.
  2. `scripts/seed.mjs`: Phone-based users (`+10000000001`...), prompt criteria (tags, exclusions, intent), vectors for strict prompt matching tests.
  3. `backend/tests/api_flow.rs`: Integration tests for Phone+OTP (request, cooldown rate limit, single-use, invalid code failure, verify lockout), Notification & Outbox flow (interest/message trigger, notification DB persistence, outbox event created/processed, notification get & mark-as-read), and Strict Prompt Matching (criteria/exclusion violation exclusion, similarity ranking).
  4. `e2e/matching.spec.ts`: E2E tests for phone+OTP login, prompt criteria input, matching result verification, and notification realtime handling.
- **Success criteria**:
  - `cargo test` passes cleanly.
  - `npx tsc --noEmit` passes cleanly.
  - Genuine test logic and docker compose / seed configurations.

## Key Decisions Made
- [TBD]

## Artifact Index
- infra/compose.yaml
- scripts/seed.mjs
- backend/tests/api_flow.rs
- e2e/matching.spec.ts

## Change Tracker
- **Files modified**: None yet.
- **Build status**: Not run yet.
- **Pending issues**: Waiting on / coordinating with schema and API changes.

## Quality Status
- **Build/test result**: Not evaluated yet.
- **Lint status**: Not evaluated yet.
- **Tests added/modified**: TBD.

## Loaded Skills
- None loaded.
