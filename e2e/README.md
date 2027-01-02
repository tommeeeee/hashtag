# AI-Automation & Browser Verification Suite (`e2e/`)

## Unified Directory Layout

```text
e2e/
├── fixtures/
│   └── test-helpers.ts              # Shared API seeding, OTP login, session injection & layout helpers
├── manifest/
│   └── functional-catalog.json      # V2.2 screen & spec manifest
├── pages/                           # Page Object Models aligned with mobile/App.tsx (V2.2)
│   ├── AuthPage.ts                  # Phone OTP sign-in & 4-tab navigation
│   ├── PersonaProfilePage.ts        # Prompt 1 free-form story onboarding & node review
│   ├── PersonaDiscoverPage.ts       # Prompt 2 conversational partner search & 5-Card Deck
│   ├── MatchHistoryPage.ts          # Weekly match insights & EN/TH language toggle
│   └── SocialPage.ts                # Interests, Realtime WebSocket chat, Notification Drawer & Block
├── specs/                           # Core Deterministic Full-Stack E2E Specs (--project=e2e)
│   ├── 01-auth-session.spec.ts
│   ├── 02-persona-onboarding.spec.ts
│   ├── 03-profile-photos.spec.ts
│   ├── 04-discover-matching.spec.ts
│   ├── 05-match-history.spec.ts
│   ├── 06-social-chat-notifs.spec.ts
│   └── 07-responsive-a11y.spec.ts
└── suites/                          # Scale & Real-Provider Suites
    ├── persona-1000.spec.ts         # (--project=persona-1000)
    └── real-model.spec.ts           # (--project=real-model)
```

Workstream F's synthetic integration/E2E contract, known coverage gaps, and serialized run order are documented in [`docs/WORKSTREAM_F_VALIDATION.md`](../docs/WORKSTREAM_F_VALIDATION.md). Its fixture integrity check is `node --test scripts/tests/workstream-f-fixtures.test.mjs`; it does not substitute for running the integrated backend and browser flows.

## Quick Commands (Run from Project Root)

```sh
# 1. Fast Unit Tests (Rust lib + Mobile persona logic + Edge Worker)
npm run test:unit

# 2. Backend HTTP & Domain Integration Tests
npm run test:integration

# 3. Full-Stack Playwright E2E Suite (Specs 01-07)
npm run test:e2e

# 4. Autonomous Agent Verifier (emits JSON + Markdown report to e2e/reports/)
npm run test:e2e:verify
```
