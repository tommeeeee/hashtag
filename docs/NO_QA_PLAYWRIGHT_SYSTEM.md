# Autonomous No-QA Playwright Testing & Continuous Verification System

## Overview

The **hastag# Autonomous No-QA Playwright System** eliminates traditional manual QA bottlenecks by pairing every frontend component, accessibility contract, and user journey with a **2-Stage Autonomous Agent Verification Pipeline**:

1. **Stage 1: Agent Test Generator (`scripts/playwright-agent-generator.mjs`)** — statically and semantically scans the React Native Web / Expo source tree (`mobile/App.tsx`, `mobile/src/screens/*.tsx`, `mobile/src/components/*.tsx`) to extract `testID`, `accessibilityLabel`, `accessibilityRole`, and functional user flows into `e2e/manifest/functional-catalog.json`, validating that every interactive control and screen transition is covered by deterministic E2E specifications.
2. **Stage 2: Agent Test Runner & Expectation Verifier (`scripts/playwright-agent-verifier.mjs`)** — executes the Playwright test suite against the live backend (`http://127.0.0.1:8080`) and frontend (`http://127.0.0.1:8081`), verifies that every `expect(...)` assertion passes against real API + WebSocket + SQLite state, and emits structured machine- and human-readable verification reports.

```mermaid
flowchart LR
    subgraph Stage1["Stage 1: Agent Test Generator"]
        A["React Native Web Source\n(App.tsx, Screens, Components)"] --> B["scripts/playwright-agent-generator.mjs"]
        B --> C["e2e/manifest/functional-catalog.json"]
        C --> D["Deterministic E2E Specs\n(e2e/01..07-*.spec.ts)"]
    end

    subgraph Stage2["Stage 2: Agent Test Runner & Verifier"]
        D --> E["scripts/playwright-agent-verifier.mjs"]
        E --> F["Live Full-Stack Execution\n(Frontend :8081 + Backend :8080)"]
        F --> G["Expectation Audit & Gate Report\n(100% Pass Required)"]
    end
```

---

## Architecture of the 2-Stage Autonomous System

### Stage 1: Agent Test Generator (`scripts/playwright-agent-generator.mjs`)

Stage 1 ensures **zero untested UI surface area** whenever developers or coding agents create or modify components:

- **AST & Selector Discovery**: Scans `mobile/App.tsx` and `mobile/src/**/*.{ts,tsx}` for:
  - `testID="..."` attributes (e.g., `phone-input`, `request-otp`, `verify-otp`, `tab-discover`, `tab-connections`, `tab-profile`, `matching-prompt`, `find-matches`, `save-profile`).
  - `accessibilityLabel="..."` and `accessibilityRole="..."` contracts.
  - Screen-level headings, validation alerts (`accessibilityRole="alert"`), and state transitions.
- **Functional Catalog Generation (`e2e/manifest/functional-catalog.json`)**:
  - Maps each screen (`Auth`, `Profile`, `Discover`, `Connections`) to its required inputs, interactive buttons, API endpoints (`/v1/auth/phone/*`, `/v1/profile`, `/v1/matches`, `/v1/interests`, `/v1/conversations`, `/v1/notifications`, `/v1/blocks`), and expected DOM assertions.
- **Spec Coverage Validation**:
  - Audits `e2e/*.spec.ts` to guarantee every cataloged `testID` and user flow has explicit `expect(...)` coverage.

---

### Stage 2: Agent Test Runner & Expectation Verifier (`scripts/playwright-agent-verifier.mjs`)

Stage 2 answers the critical question: **"Did the agent test the generated test, and did every `expect(...)` assertion behave as expected?"**

- **Live Stack Pre-Flight Check**:
  - Verifies backend health (`http://127.0.0.1:8080/health`) and frontend availability (`http://127.0.0.1:8081`) before launching headless Chromium.
- **Collision-Free Test Isolation**:
  - Every spec generates cryptographically/mathematically unique 11-digit E.164 phone numbers (`+1` + 10 digits) or uses isolated fixtures from `fixtures/test-users-1000.json` so parallel agent runs never collide on OTP cooldowns or database state.
- **Assertion-Level Telemetry**:
  - Counts and audits every `expect(...)` assertion across all spec files (`toBeVisible`, `toBeEnabled`, `toBeDisabled`, `toHaveText`, `toHaveValue`, `toBeLessThanOrEqual`, etc.).
  - Fails the No-QA gate immediately if any test flakes, times out, or produces unexpected DOM/API state.

---

## Complete E2E Spec Matrix (`e2e/01` – `e2e/07`)

| Spec File | Domain Owner | Functional Coverage & Key `expect(...)` Verifications |
| :--- | :--- | :--- |
| `e2e/01-auth-otp-session.spec.ts` | Agent 3 (Auth & Session) | Phone validation, E.164 formatting, OTP request/verify, demo code auto-fill, cooldown timer, change phone flow, session persistence across reload, logout cleanup |
| `e2e/02-profile-natal-chart.spec.ts` | Agent 4 (Profile & Natal AI) | Required field validation, adult `YYYY-MM-DD` birth date check, AI Natal Chart sample/upload translation (`natal-chart-reading-card`), profile save & reload persistence |
| `e2e/03-discover-rag-query-planner.spec.ts` | Agent 5 (Discover & RAG Planner) | Prompt input, quick-idea chips, collapsible criteria panel, multi-aspect RAG facet chips, live query planner preview, mandatory tags, strict exclusions, mutual constraints |
| `e2e/04-matching-aspect-cards.spec.ts` | Agent 6 (Candidate Cards) | `/v1/matches` execution, 2-way compatibility scores, 4-aspect breakdown cards, expressing interest (`Interested in ...`), button state transition to `Interest sent` |
| `e2e/05-bilateral-connect-chat.spec.ts` | Agent 7 (Bilateral Connect & Chat) | Two-user Alice & Bob flow: Alice sends interest, Bob accepts in `Connections`, private conversation opens, bidirectional message exchange |
| `e2e/06-notifications-ws-block-safety.spec.ts` | Agent 8 (Notifications, WS & Safety) | Realtime WebSocket badge status, Notification Drawer open/filter (`All`/`Unread`), mark-as-read, user blocking (`Block user`), immediate conversation removal |
| `e2e/07-responsive-a11y-noqa.spec.ts` | Agent 10 (Responsive, A11y & Gatekeeper) | Zero horizontal overflow (`scrollWidth <= innerWidth`) across Mobile (`390x844`), Tablet (`768x1024`), and Desktop (`1280x800`) on unauthenticated + all 3 authenticated tabs; A11y roles/labels, header branding, and footer contract |

---

## 10-Agent No-QA Development & Continuous Feature Validation Workflow

When a developer or autonomous agent adds or modifies a feature in `hastag#`, no manual QA team is required. Instead, the **No-QA Gatekeeper Workflow** enforces end-to-end quality automatically:

### Step 1: Instrument Semantic Accessibility & Test Contracts
Every new React Native Web input, button, or card in `mobile/src/` must include:
- `accessibilityRole` (`"button"`, `"alert"`, etc.)
- `accessibilityLabel` (human-readable screen-reader label)
- `testID` (stable kebab-case identifier)

### Step 2: Run Stage 1 — Catalog & Spec Sync
Run the generator to update the functional catalog and verify selector parity:
```bash
node scripts/playwright-agent-generator.mjs
```

### Step 3: Add or Update Domain Spec Assertions
Add deterministic Playwright tests and explicit `expect(...)` assertions to the relevant domain spec (`e2e/01-*.spec.ts` through `e2e/07-*.spec.ts`), including:
- Happy-path state transitions
- Validation/error alerts
- Multi-viewport layout checks (`390x844`, `768x1024`, `1280x800`)

### Step 4: Run Stage 2 — Live Full-Stack Expectation Verification
Execute the targeted spec (or full suite) against the live backend and frontend:
```bash
API_PORT=8080 FRONTEND_PORT=8081 npx playwright test e2e/07-responsive-a11y-noqa.spec.ts --reporter=list
```
Or run the automated verifier across the entire suite:
```bash
node scripts/playwright-agent-verifier.mjs
```

### Step 5: Gatekeeper Sign-Off Criteria
A feature change is ready to merge **only** when:
1. All Playwright specs pass with `0` failures and `0` retries needed.
2. Zero horizontal overflow (`document.documentElement.scrollWidth <= window.innerWidth`) holds across Mobile, Tablet, and Desktop viewports.
3. All accessibility roles, labels, header branding (`hastag#`), and footer contracts remain intact on every screen.
