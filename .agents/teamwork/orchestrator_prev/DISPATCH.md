## 2026-11-05T12:10:42Z

Launch 10 parallel subagents (using `invoke_subagent` with `TypeName: "self"` and `Model: "inherit"` in a SINGLE turn) to upgrade the `hastag` codebase for production across 3 core requirements: Phone + OTP Authentication only, Notification & Realtime delivery, and Proper Prompt Matching.

Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag
Integrity mode: development

## Requirements

### R1. Phone + OTP Authentication
Replace legacy login with Phone + OTP authentication backed by Redis atomic Lua scripts enforcing TTL, single-use verification, and rate limiting for request/verify attempts. In local development and automated testing, OTP delivery is handled via mock or console logging without connecting to an external SMS provider.

### R2. Proper Notification & Realtime Delivery
Implement notification persistence and delivery using PostgreSQL as source of truth (`notifications` table with read/unread state & cursor sync and transactional `outbox_events`), Kafka for asynchronous domain events (`interest`, `accept`, `message`), and Redis Pub/Sub for cross-replica WebSocket fanout with reconnect catch-up.

### R3. Strict Prompt Matching
Enforce strict user criteria and constraints alongside vector and semantic matching so candidate scoring and matching accurately respect user prompt rules before ranking by embedding similarity.

### R4. Subagent Workstream Architecture & Boundaries
Assign strict file boundaries across 10 subagents to prevent merge conflicts:
- Subagent 1 (Domain & Ports Architect): Update `backend/src/domain/entities.rs`, `backend/src/domain/error.rs`, and `backend/src/application/ports.rs`. Define `PhoneOtpRequest`, `PhoneOtpVerify`, `NotificationItem` (with `read_at`), `OutboxEvent`, `PromptCriteria`, and traits `OtpPort`, `EventBusPort`, `RealtimeFanoutPort`.
- Subagent 2 (Redis OTP & Rate-Limit Engineer): Update `backend/src/application/auth.rs` and `backend/src/infrastructure/adapters.rs`. Implement Redis atomic `EVAL` Lua scripts for OTP generation, single-use verification, attempt counting, cooldown rate-limiting, and Redis Pub/Sub fanout adapter.
- Subagent 3 (PostgreSQL & Outbox Persistence): Update `backend/migrations/001_records.sql` and `backend/src/infrastructure/store.rs`. Add phone-based user identity, `notifications` persistence (unread/read status, pagination since timestamp/ID), and atomic transactional writing to `outbox_events`.
- Subagent 4 (Kafka Outbox Relay & Composition): Update `backend/Cargo.toml` and `backend/src/composition.rs`. Wire Redis, Kafka producer/consumer, and an outbox relay background task that polls unpublished `outbox_events`, publishes to Kafka topics (`interest.created`, `match.accepted`, `message.sent`), marks them processed, and triggers Redis Pub/Sub.
- Subagent 5 (Prompt Matching Engine Specialist): Update `backend/src/infrastructure/matching.rs` and `backend/migrations/002_pgvector.sql`. Fix prompt parsing and candidate scoring so explicit user criteria (tags, intent, exclusions, mutual constraints) act as strict filters before ranking by embedding similarity.
- Subagent 6 (Application Service Orchestrator): Update `backend/src/application/service.rs`. Orchestrate phone+OTP login flow, prompt matching invocation, transactional notification + outbox creation on interest/accept/message, and notification catch-up queries.
- Subagent 7 (HTTP & WebSocket Realtime Gateway): Update `backend/src/presentation/http.rs`. Expose `POST /api/auth/otp/request`, `POST /api/auth/otp/verify`, `GET /api/notifications`, `POST /api/notifications/read`, and upgrade `/ws` to subscribe to Redis Pub/Sub channels and push catch-up notifications upon reconnect.
- Subagent 8 (Mobile Auth & API Client): Update `mobile/src/lib/api.ts`, `mobile/App.tsx`, and `mobile/src/screens/ProfileScreen.tsx`. Replace legacy login with Phone Number + 6-digit OTP verification flow, resend timer, and notification API methods.
- Subagent 9 (Mobile Realtime Notification & Prompt UI): Update `mobile/src/screens/DiscoverScreen.tsx` and `mobile/src/screens/SocialScreen.tsx`. Add WebSocket auto-reconnect with missed-notification sync, unread badges, mark-as-read actions, and clear prompt criteria feedback.
- Subagent 10 (Infra, Seed & E2E Verification): Update `infra/compose.yaml`, `scripts/seed.mjs`, `backend/tests/api_flow.rs`, and `e2e/matching.spec.ts`. Configure Redis & Kafka in Docker Compose and update Rust integration & Playwright E2E tests for Phone+OTP, Kafka/Redis notifications, and strict prompt matching.


## 2026-11-05T13:29:39Z

Launch 5 parallel subagents to wire the Multi-Aspect Hybrid RAG modules (`rag_chunks`, `query_planner`, `hybrid_rag`, `MatchAspectCard`) into the main production routes AND eliminate all 5 AI/DB Cost Bombs for million-user scale.

Assign strict non-overlapping file boundaries across the 5 subagents:

- Subagent 1 (Deterministic QueryPlanner-First & Lazy Explain in Matching Engine):
  Edit ONLY `backend/src/infrastructure/matching.rs`.
  1. Fix Cost Bomb #1 (3 AI calls per search):
     - Use `QueryPlanner` (`backend/src/application/query_planner.rs`) and deterministic parsing first in `extract_prompt_criteria`. Only call `provider.agent()` LLM fallback when the query is genuinely ambiguous/complex and has no clear deterministic criteria.
     - Replace synchronous LLM `explain_matches` on all 12 candidates with fast deterministic explanations generated from `HybridRagEngine` matched aspects, snippets, and hashtags (`0ms` LLM cost on search list).
  2. Integrate `HybridRagEngine` (`backend/src/infrastructure/hybrid_rag.rs`) and `rag_chunks` (`backend/src/domain/rag_chunks.rs`) into candidate retrieval and scoring.

- Subagent 2 (Profile Fingerprint Guard & Query/Search Redis Cache):
  Edit ONLY `backend/src/application/service.rs` and `backend/src/infrastructure/adapters.rs`.
  1. Fix Cost Bomb #3 (Unconditional re-embedding on `PUT /v1/profile`):
     - In `profile_put` / profile indexing, compare the new `profile_source` / chunk fingerprint against the existing stored fingerprint before calling `embed_profile`. Skip embedding API calls when searchable profile content has not changed.
  2. Add Redis caching for normalized query embeddings and search results (TTL 10–30 minutes) so popular prompts do not trigger duplicate embedding/LLM API calls.

- Subagent 3 (Per-User Search/Profile Rate Limiting in HTTP Gateway):
  Edit ONLY `backend/src/presentation/http.rs`.
  1. Fix Cost Bomb #2 (Missing per-user rate limit on `/v1/matches` and `PUT /v1/profile`):
     - Enforce Redis atomic per-user rate limits on `POST /v1/matches` (e.g., burst cooldown + daily quota check) and `PUT /v1/profile` embedding updates, returning HTTP 429 with `retry_after_seconds` on abuse.

- Subagent 4 (PostgreSQL Indexed Filter Columns & Multi-Aspect Chunk Storage):
  Edit ONLY `backend/migrations/003_rag_profile_chunks.sql` and `backend/src/infrastructure/store.rs`.
  1. Fix Cost Bomb #5 (Full-table JSONB scan on `country` and `birth_date`):
     - Add indexed generated/extracted columns or expression B-Tree indexes for `country`, `birth_year`/`birth_date`, `gender`, and `intent` so SQL pre-filtering uses index scans instead of per-row JSONB parsing.
  2. Persist and query `user_profile_chunks` from `store.rs`.

- Subagent 5 (Mobile UI Integration for `MatchAspectCard` & `ragPromptBuilder`):
  Edit ONLY `mobile/src/screens/DiscoverScreen.tsx`.
  1. Wire `ragPromptBuilder.ts` quick-select aspect chips and real-time filter/aspect preview into `DiscoverScreen.tsx`.
  2. Render `MatchAspectCard.tsx` on candidate match results so users see the 4-aspect breakdown, two-way compatibility score, and matched snippets immediately.

Spawn all 5 subagents in parallel, wait for completion, and verify with `cargo test` and `npx tsc --noEmit`.
