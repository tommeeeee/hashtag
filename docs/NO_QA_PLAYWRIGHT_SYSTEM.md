# AI-Native Testing & Autonomous Playwright Verification System

## Overview

The **hastag# AI-Native Testing System** organizes all tests into 4 clear verification layers with a single unified `playwright.config.ts` and standardized `npm run test:*` entrypoints:

1. **Layer 1: Unit Tests (`npm run test:unit`)**
   - **Backend Rust Unit Tests (`npm run test:unit:backend`)**: `cargo test --lib` across `domain/`, `application/`, `infrastructure/`, and `presentation/`.
   - **Frontend & Edge Worker Unit Tests (`npm run test:unit:js`)**: `node:test` suites in `mobile/src/lib/__tests__/persona.test.mjs` and `infra/media-cdn/worker.test.mjs`.
2. **Layer 2: Backend HTTP & Domain Integration Tests (`npm run test:integration`)**
   - Shared router harness in `backend/tests/common/mod.rs`.
   - HTTP contract flows: `api_v1_social_flow.rs`, `api_v2_persona_flow.rs`, `api_media_flow.rs`.
   - Domain & RAG stress suites: `challenger_dyn_backend_tests.rs`, `challenger_m1_2_stress_tests.rs`, `challenger_m2_2_stress_tests.rs`.
3. **Layer 3: Full-Stack E2E Browser Tests (`npm run test:e2e` / `npm run test:e2e:verify`)**
   - Unified `playwright.config.ts` (`--project=e2e`) running deterministic specs in `e2e/specs/01..07-*.spec.ts`.
   - Page Object Models in `e2e/pages/` aligned with V2.2 `mobile/App.tsx`.
   - Autonomous Expectation Verifier (`scripts/playwright-agent-verifier.mjs`) emitting `e2e/reports/expectation-verification-report.{json,md}`.
4. **Layer 4: Benchmarks, Scale & Real-LLM Suites**
   - `npm run test:benchmark`: Multi-aspect RAG recall benchmark (`backend/tests/rag_recall_benchmark.rs`).
   - `npm run test:e2e:personas`: 1,000-persona seeded pool verification (`e2e/suites/persona-1000.spec.ts`).
   - `npm run test:e2e:real`: Real-provider LLM extraction & embedding E2E (`e2e/suites/real-model.spec.ts`).

---

## Complete E2E Spec Matrix (`e2e/specs/01` – `e2e/specs/07`)

| Spec File | Page Objects Used | Functional Coverage & Key `expect(...)` Verifications |
| :--- | :--- | :--- |
| `e2e/specs/01-auth-session.spec.ts` | `AuthPage` | Phone validation, E.164 formatting, OTP request/verify, demo code extraction, change phone flow, 4-tab segmented bar (`Discover`, `History`, `Connections`, `Profile`), session persistence across reload, logout cleanup |
| `e2e/specs/02-persona-onboarding.spec.ts` | `PersonaProfilePage`, `PersonaDiscoverPage` | Prompt 1 free-form story onboarding, 18+ consent requirement, zero fixed demographic form fields, `/v2/persona/extract` & `/v2/persona/confirm`, dynamic identity & partner preference node review |
| `e2e/specs/03-profile-photos.spec.ts` | `PersonaProfilePage` | Uploading up to 5 profile photos, polling `/v1/profile/photos` until `ready`, reordering photos left/right, deleting a photo and restoring a free slot |
| `e2e/specs/04-discover-matching.spec.ts` | `PersonaDiscoverPage` | Conversational partner search (Prompt 2) refinement, AI probing chips, preserving self identity on search, reciprocal 5-card match deck, score explanation accordion, evidence breakdown, Swap & Undo Swap |
| `e2e/specs/05-match-history.spec.ts` | `AuthPage`, `MatchHistoryPage` | Automatic match impression persistence, weekly insights in English & Thai (`EN` / `ไทย`), shared-attribute analytics, and strict per-user history isolation |
| `e2e/specs/06-social-chat-notifs.spec.ts` | `AuthPage`, `PersonaDiscoverPage`, `SocialPage` | Realtime WebSocket status badge, Notification Drawer (`All`/`Unread`), sending Notice (`Interested in ...`), recipient acceptance, bidirectional chat, and user blocking |
| `e2e/specs/07-responsive-a11y.spec.ts` | `AuthPage` | Zero horizontal overflow (`scrollWidth <= innerWidth`) across Mobile (`390x844`), Tablet (`768x1024`), and Desktop (`1280x800`) on unauthenticated Sign-In and all 4 authenticated tabs; header branding and footer contract |
