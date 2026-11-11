# Comprehensive Technical Debt Audit Report: hastag Full-Stack Platform

**Target System:** `hastag` Full-Stack Matchmaking & Social Platform  
**Subsystems Audited:**
- `backend/` (Rust Axum 0.8, SeaORM 1.1, PostgreSQL 16 + pgvector, Redis, Apache Kafka)
- `mobile/` (React Native 0.88.1, Expo SDK 58, TypeScript, WebSocket Client)
- `worker/` (Python ML Visual Profiler, YOLOv8 FairFace, Gemini 1.5 Flash VLM)
- `infra/` (Docker Compose, Scaled Compose, Nginx, Railway Deployments, Cloudflare Worker CDN)
- Root Tooling & Scripts (`scripts/`, `package.json`, root configs, Playwright test harness)

**Audit Date:** November 10, 2026  
**Auditor:** Teamwork Technical Debt Audit Squad (Explorers Gen 3 & Synthesis Worker)  
**Audit Mode:** Read-Only Forensic Architecture & Code Quality Inspection  
**Integrity Guarantee:** Zero modifications to existing project source code, dependencies, or configuration manifests.

---

## Table of Contents

1. [Executive Summary & Overall Health Assessment](#1-executive-summary--overall-health-assessment)
   - [System Health Scorecard & Radar Assessment](#system-health-scorecard--radar-assessment)
   - [Aggregate Findings Breakdown](#aggregate-findings-breakdown)
   - [Top 10 Urgent Systemic Roadblocks](#top-10-urgent-systemic-roadblocks)
2. [Subsystem Architecture & Technology Overview](#2-subsystem-architecture--technology-overview)
   - [Backend Architecture (`backend/`)](#backend-architecture-backend)
   - [Mobile Architecture (`mobile/`)](#mobile-architecture-mobile)
   - [Worker Architecture (`worker/`)](#worker-architecture-worker)
   - [Infrastructure & Deployment Architecture (`infra/`)](#infrastructure--deployment-architecture-infra)
   - [Operational Scripting & Root Tooling (`scripts/`)](#operational-scripting--root-tooling-scripts)
3. [Comprehensive Technical Debt Catalog](#3-comprehensive-technical-debt-catalog)
   - [Dimension 1: Architecture & Design](#dimension-1-architecture--design)
   - [Dimension 2: Code Quality & Maintainability](#dimension-2-code-quality--maintainability)
   - [Dimension 3: Dependencies & Security / Vulnerabilities](#dimension-3-dependencies--security--vulnerabilities)
   - [Dimension 4: Test Coverage & Quality](#dimension-4-test-coverage--quality)
   - [Dimension 5: Infrastructure & Configuration](#dimension-5-infrastructure--configuration)
4. [Master Issue Reference Matrix](#4-master-issue-reference-matrix)
5. [Phased Remediation Roadmap](#5-phased-remediation-roadmap)
   - [Phase 0: Immediate Critical Fixes & Security Triage (Week 1)](#phase-0-immediate-critical-fixes--security-triage-week-1)
   - [Phase 1: Core Architectural Stability & CI/CD Foundations (Weeks 2–3)](#phase-1-core-architectural-stability--cicd-foundations-weeks-23)
   - [Phase 2: Code Quality, Refactoring & Test Hardening (Weeks 3–4)](#phase-2-code-quality-refactoring--test-hardening-weeks-34)
   - [Phase 3: Infrastructure, Scalability & Performance Polish (Weeks 5–6)](#phase-3-infrastructure-scalability--performance-polish-weeks-56)
   - [Roadmap Dependency Flow](#roadmap-dependency-flow)
6. [Verification & Audit Integrity Confirmation](#6-verification--audit-integrity-confirmation)

---

## 1. Executive Summary & Overall Health Assessment

This report provides an authoritative, exhaustive technical debt audit of the `hastag` full-stack application. Over the course of the investigation, every source code file, database migration script, container manifest, configuration file, test suite, and operational automation script across the repository was inspected in read-only mode.

The `hastag` platform is an ambitious dating and matchmaking application featuring AI-driven persona matching, hybrid lexical/vector search over Thai and English interests, astrological birth-chart interpretation, real-time WebSocket chat, and visual photo archetype classification. 

Despite impressive domain modeling in several backend modules, **the overall codebase is in a fragile, high-risk operational state (Health Rating: 3.7 / 10 — Grade: D+)**. The system suffers from critical live secret leaks, unauthenticated public administrative endpoints, native mobile session loss, failing continuous integration builds, orphaned background workers, and pervasive discrepancies between local development and production environments.

### System Health Scorecard & Radar Assessment

```
                     Architecture & Design
                           [4.5 / 10]
                               /\
                              /  \
                             /    \
  Infra & Config            /      \            Code Quality
    [4.5 / 10]             /        \            [4.0 / 10]
           \              /          \              /
            \            /     /\     \            /
             \          /     /  \     \          /
              \--------+-----+----+-----+--------/
               \        \   /      \   /        /
                \        \ /        \ /        /
                 \        X          X        /
                  \      / \        / \      /
                   \----+---+------+---+----+
                       /                \
                      /                  \
             Dependencies & Security   Test Coverage & Quality
                   [3.5 / 10]                [2.0 / 10]
```

| Evaluation Dimension | Health Score | Grade | Status Summary |
| :--- | :---: | :---: | :--- |
| **Architecture & Design** | 4.5 / 10 | **C-** | Clean Architecture backend ports marred by monolithic traits, dual data models (`records` vs `users`), orphaned Python worker, and ad-hoc mobile page-state navigation. |
| **Code Quality & Maintainability** | 4.0 / 10 | **D+** | Broken TypeScript build in mobile, monolithic 1,500-line React Native screens, unpruned PostgreSQL session bloat, and broken core CLI seed scripts. |
| **Dependencies & Security** | 3.5 / 10 | **D** | Hardcoded production Gemini API key in source control, unauthenticated public batch persona endpoint, plaintext tokens in mobile storage, and missing SMS OTP gateway. |
| **Test Coverage & Quality** | 2.0 / 10 | **F** | Zero automated CI/CD pipelines, broken backend test compilation, 0% mobile component/screen test coverage, and 5 dormant security test suites in `scripts/tests/`. |
| **Infrastructure & Configuration** | 4.5 / 10 | **C-** | Commercial Nginx Plus directives breaking OSS Docker scaled compose, redundant `vector-db` container, fragile out-of-order migrations, and un-cached Docker builds. |
| **Overall Platform Health** | **3.7 / 10** | **D+** | **High Technical Risk** — Requires immediate Phase 0/1 stabilization before public launch. |

---

### Aggregate Findings Breakdown

The forensic audit cataloged **66 discrete technical debt items** distributed across all 5 evaluation dimensions and all repository subsystems:

#### Summary by Priority Level
- **Critical (10 issues / 15.2%)**: Active credential leaks, broken authentication paths, data loss on native devices, and fatal build/script compilation failures.
- **High (29 issues / 43.9%)**: Major architectural disconnects, broken test suites, container scaling failures, race conditions, and lack of CI/CD.
- **Medium (23 issues / 34.8%)**: Code smells, god interfaces, table bloat, dependency deprecations, and missing telemetry/monitoring.
- **Low (4 issues / 6.1%)**: Dead code stubs, redundant containers, route aliasing, and SDK version updates.

#### Summary by Subsystem and Priority

| Subsystem | Critical | High | Medium | Low | Total Issues |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Backend API (`backend/`)** | 2 | 6 | 6 | 2 | **16** |
| **Worker Subsystem (`worker/` & backend relay)** | 0 | 2 | 1 | 1 | **4** |
| **Mobile Application (`mobile/`)** | 4 | 11 | 6 | 1 | **22** |
| **Infrastructure & Deployment (`infra/`)** | 0 | 4 | 5 | 0 | **9** |
| **Root Tooling & Operational Scripts (`scripts/`)** | 4 | 6 | 5 | 0 | **15** |
| **Total** | **10** | **29** | **23** | **4** | **66** |

#### Summary by Evaluation Dimension

| Evaluation Dimension | Critical | High | Medium | Low | Total Issues |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Architecture & Design** | 1 | 7 | 5 | 0 | **13** |
| **Code Quality & Maintainability** | 3 | 4 | 6 | 2 | **15** |
| **Dependencies & Security / Vulnerabilities** | 4 | 4 | 5 | 1 | **14** |
| **Test Coverage & Quality** | 2 | 6 | 2 | 0 | **10** |
| **Infrastructure & Configuration** | 0 | 8 | 5 | 1 | **14** |
| **Total** | **10** | **29** | **23** | **4** | **66** |

---

### Top 10 Urgent Systemic Roadblocks

The following 10 issues pose immediate threats to system security, user retention, build stability, and operational viability. They must be mitigated immediately in Phase 0:

1. **[OPS-SEC-01] Hardcoded Google Gemini Production API Key**: Active plaintext credential committed in `scripts/publish-all-personas.mjs:13`.
2. **[BE-SEC-01] Unauthenticated Public `/v2/persona/batch-publish` Endpoint**: 16MB public administrative endpoint allows anonymous users to overwrite any persona or drain AI billing quotas.
3. **[MOB-ARC-01] Native Mobile Session Non-Persistence**: Missing native storage package forces native iOS/Android apps to use in-memory storage; users are logged out every time the app closes.
4. **[MOB-CQ-01] Broken TypeScript Build Gate**: `npm run typecheck` (`tsc --noEmit`) fails with 9 compiler errors in `PersonaMatchCard.tsx`.
5. **[BE-SEC-02] Missing Production SMS Gateway**: Redis OTP flow generates codes but has no SMS provider (Twilio/ThaiBulkSMS), rendering production registration inoperable.
6. **[OPS-CQ-01 & OPS-CQ-02] Broken Core Database Seeding and Verification CLI**: `npm run seed`, `npm run seed:1000`, and `npm run verify:personas` crash immediately on missing fixture files (`fixtures/users.json`).
7. **[OPS-TST-01] Complete Absence of Automated CI/CD Pipelines**: No `.github/workflows/` exist; code with compilation errors and security leaks can be committed directly to main branches.
8. **[BE-TST-01] Backend Integration Test Compilation Failure**: Missing struct fields in `challenger_dyn_backend_tests.rs` break `cargo test`.
9. **[MOB-SEC-01] Plaintext Auth Token Storage**: JWT authentication tokens are stored in unencrypted `window.localStorage` on web and unencrypted memory on native.
10. **[OPS-INF-01] Incompatible Commercial Nginx Plus Directives**: `infra/nginx.scale.conf` uses `server ... resolve;` syntax, causing open-source Nginx in `compose.scale.yaml` to fail on boot.

---

## 2. Subsystem Architecture & Technology Overview

```
+----------------------------------------------------------------------------------------------------+
|                                      HASTAG APPLICATION TOPOLOGY                                   |
+----------------------------------------------------------------------------------------------------+
|                                                                                                    |
|   +--------------------------+          +-------------------------+                                |
|   |   Mobile App (Expo 58)   |          |  Web Client (Expo Web)  |                                |
|   |  iOS / Android Native    |          |  Nginx Alpine Container |                                |
|   +------------+-------------+          +------------+------------+                                |
|                |                                     |                                             |
|                +------------------+------------------+                                             |
|                                   | HTTP / WebSocket                                               |
|                                   v                                                                |
|                       +-----------------------+                                                    |
|                       |  Nginx Reverse Proxy  | (Scale Topology)                                   |
|                       +-----------+-----------+                                                    |
|                                   | Load Balanced HTTP / WS                                        |
|                                   v                                                                |
|          +-------------------------------------------------+                                       |
|          |         Backend API Services (Rust / Axum)      |                                       |
|          | - Domain Layer (Personas, Matching, Media)      |                                       |
|          | - Application Layer (Ports & Usecases)          |                                       |
|          | - Infrastructure Layer (SeaORM, S3 SigV4, Redis)|                                       |
|          +--------+------------------+-----------------+---+                                       |
|                   |                  |                 |                                           |
|       +-----------+                  |                 +-----------+                               |
|       |                              |                             |                               |
|       v                              v                             v                               |
|  +---------+                  +-------------+               +--------------+                       |
|  |  Redis  |                  | PostgreSQL  |               | Apache Kafka |                       |
|  | - OTP   |                  | - Records   |               | - Photo Jobs |                       |
|  | - Rate  |                  | - Users     |               | - Outbox     |                       |
|  | - WS    |                  | - pgvector  |               +-------+------+                       |
|  +---------+                  +-------------+                       |                              |
|                                                                     v                              |
|                                                          +--------------------+                    |
|                                                          | Python ML Worker   | (ORPHANED)         |
|                                                          | - FairFace YOLOv8  |                    |
|                                                          | - Gemini 1.5 VLM   |                    |
|                                                          +--------------------+                    |
+----------------------------------------------------------------------------------------------------+
```

### Backend Architecture (`backend/`)
- **Core Framework**: Rust 1.80+ using **Axum 0.8** for asynchronous HTTP routing and WebSocket connection pooling.
- **Data Access & Persistence**: **SeaORM 1.1** interfacing with **PostgreSQL 16** equipped with the `pgvector` extension.
- **Architectural Pattern**: Strict adherence to Hexagonal / Clean Architecture boundaries (`src/domain/`, `src/application/`, `src/infrastructure/`, `src/presentation/`, `src/composition/`).
- **Retrieval Engine**: Multi-aspect hybrid candidate retrieval combining:
  1. Lexical BM25 search over Thai bi-gram/shingle hashed tokens.
  2. Reciprocal Rank Fusion (RRF) rank aggregation.
  3. pgvector HNSW cosine similarity across 768-dimensional persona embeddings.
- **Realtime Layer**: Redis Pub/Sub backing multi-node WebSocket dispatch for instant messaging, read receipts, and interest notifications.
- **Media Pipeline**: SigV4 presigned PUT/GET generation targeting AWS S3 or Cloudflare R2 with SHA-256 binary validation and in-process ONNX image classification via `tract-onnx`.

### Mobile Architecture (`mobile/`)
- **Framework**: **React Native 0.88.1** powered by **Expo SDK 58.0.23** and TypeScript.
- **Target Platforms**: iOS, Android, and React Native Web.
- **UI Architecture**: High-fidelity editorial design system featuring editorial typography, dual-color cards, astrological chart visualizations, and gesture-driven card decks.
- **State & Realtime**: Custom event-driven reactive store (`realtime.tsx`) synchronizing messages and notifications via a persistent WebSocket connection with keyset pagination.

### Worker Architecture (`worker/`)
- **Technology Stack**: Python 3.10+ utilizing **PyTorch**, **Ultralytics YOLOv8**, **HuggingFace Hub**, and **Google Gemini 1.5 Flash**.
- **Role**: Visual personality profiling — classifies facial symmetry, age, gender, and racial characteristics using a custom FairFace YOLOv8 model (`Race-CLS-FairFace_yolov8m.pt`), enriched by Gemini VLM multi-modal aesthetic inference.
- **Integration Status**: **Orphaned**. The service is not containerized, not present in Compose files, and bypassed in production by backend heuristics.

### Infrastructure & Deployment Architecture (`infra/`)
- **Local Development**: `infra/compose.yaml` orchestrating PostgreSQL, Redis, Kafka, and the Rust backend.
- **Scaled Production Simulation**: `infra/compose.scale.yaml` deploying dual backend API replicas, a Rust outbox worker, Redis, Kafka, and an Nginx reverse proxy.
- **Cloud Hosting Descriptors**: Root `railway.json` and `railway.toml` manifests targeting Railway PaaS.
- **Media CDN**: Cloudflare Worker script (`infra/media-cdn/worker.mjs`) handling image transformations and caching.

### Operational Scripting & Root Tooling (`scripts/`)
- **Automation Arsenal**: 43 Node.js (`.mjs`/`.js`) and Python scripts managing database seeding, Cloudflare R2 synchronization, Playwright E2E testing, visual archetype generation, and batch publishing.
- **Package Scripts**: Root `package.json` aggregating tasks across backend compilation, mobile exports, and end-to-end integration runs.

---

## 3. Comprehensive Technical Debt Catalog

```
================================================================================
DIMENSION 1: ARCHITECTURE & DESIGN
================================================================================
```

### [BE-ARC-01] Disconnected / Orphaned `worker/` Subsystem & Fragile Subprocess Invocation
- **Subsystem**: `worker` / `backend`
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `worker/visual_profiler.py` (lines 1–233)
  - `backend/src/domain/visual_profile.rs` (lines 414–475, `run_visual_profiler_model`)
  - `backend/src/application/usecases/media/mod.rs` (lines 343–394, `refresh_profile_visual_summary`)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: A core subsystem is completely disconnected from the production pipeline, causing silent degradation to pseudo-random fallback hashes.
- **Concrete Impact**:
  1. In `media/mod.rs`, `refresh_profile_visual_summary` calls `analyze_photo_with_onnx_or_fallback(&asset.id, idx, ..., None, gender_hint)` passing `None` as image bytes, completely skipping ML inference and falling back to a deterministic pseudo-random hash modulo (`infer_photo_visual_traits`).
  2. The function `run_visual_profiler_model` in `domain/visual_profile.rs` attempts to spawn `worker/venv/bin/python3` via `tokio::process::Command`. In containerized environments (`infra/Dockerfile`), Python is not installed and `worker/` is not copied, causing immediate silent failure.
  3. No message broker, queue (Redis/Kafka), or RPC channel exists between `backend` and `worker`.
- **Actionable Remediation**:
  1. Author an Architectural Decision Record (ADR) choosing one of two clear paths:
     - **Option A (Consolidate in Rust)**: Standardize entirely on the in-process `tract-onnx` classifier already present in `backend/src/domain/visual_profile.rs`, stream raw image bytes directly from S3/R2 during photo upload processing, and retire `worker/`.
     - **Option B (Independent Microservice)**: Containerize `worker/` as an independent service consuming jobs from a Kafka topic (`media.photo_uploaded`) or Redis stream, publishing results back to the database.
  2. Remove dead host subprocess spawning (`tokio::process::Command::new("worker/venv/bin/python3")`) from domain code.

---

### [BE-ARC-02] God-Interface & Segregation Violation in `Repository` Port
- **Subsystem**: `backend`
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `backend/src/application/ports.rs` (lines 353–590, trait `Repository`)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Medium
  - *Rationale*: Violates the Interface Segregation Principle (ISP); creates maintenance friction and runtime error traps.
- **Concrete Impact**:
  `Repository` in `ports.rs` contains 23 methods spanning generic key-value storage, chat messages, unread counts, notifications, users, and outbox persistence. Lines 509–589 define dummy default implementations returning `Err(AppError(ErrorKind::Internal, "Unimplemented".into()))`. This is an anti-pattern because callers cannot rely on compiler guarantees to verify whether an adapter implements a method or will crash at runtime. Furthermore, separate traits (`UserStorePort`, `NotificationStorePort`, `OutboxStorePort`) already exist, creating redundant and competing abstractions.
- **Actionable Remediation**:
  1. Break `Repository` into domain-aligned traits: `KeyValueStorePort`, `ChatRepositoryPort`, `SocialStatePort`.
  2. Remove default `Err("Unimplemented")` stubs to enforce compile-time verification.
  3. Refactor usecases in `auth.rs`, `social.rs`, and `notifications.rs` to consume their dedicated ports.

---

### [BE-ARC-03] Duplicate & Divergent Identity Data Models (`records` vs `users`)
- **Subsystem**: `backend`
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `backend/migrations/001_records.sql` (lines 1–20)
  - `backend/migrations/003_rag_profile_chunks.sql` (lines 109–118)
  - `backend/src/infrastructure/store/records.rs` (lines 40–120, 277–395)
  - `backend/src/application/usecases/auth.rs` (lines 131–186)
- **Priority**: **High**
  - *Risk*: High | *Effort*: High
  - *Rationale*: Dual source of truth, schema fragmentation, complex dual-write synchronization.
- **Concrete Impact**:
  User identity and profile data are stored simultaneously in two competing schemas:
  1. Relational `users` table with typed columns (`id UUID`, `phone`, `display_name`, `country`, `birth_date`, `gender`, `intent`).
  2. Untyped `records` table where `kind = 'profile'`, `kind = 'user'`, and `kind = 'phone_account'` store serialized JSON strings in `data TEXT`.
  In `auth.rs`, lookups check `get_user_by_phone`, `get("phone_account", ...)`, and `get("user", ...)`. Inconsistencies frequently occur where `users` table holds one state while `records` holds another, or foreign key constraints fail on `users(id)`.
- **Actionable Remediation**:
  1. Establish `users` and `profiles` as canonical relational entities in PostgreSQL.
  2. Phase out generic `kind = 'user'` and `kind = 'phone_account'` rows in `records`.
  3. Migrate user authentication and profile lookup usecases to query `UserStorePort` exclusively.

---

### [BE-ARC-04] Non-Transactional Row Locking in Outbox Relay Worker
- **Subsystem**: `backend` (Worker subsystem)
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `backend/src/composition/outbox.rs` (lines 94–121, `poll_unprocessed_outbox_events`; lines 237–363, `run_outbox_relay_loop`)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Race conditions leading to duplicate Kafka publishing and duplicate real-time WebSocket notifications.
- **Concrete Impact**:
  In `outbox.rs`, `poll_unprocessed_outbox_events` issues:
  `SELECT ... FROM outbox_events WHERE processed_at IS NULL ORDER BY created_at ASC LIMIT $1 FOR UPDATE SKIP LOCKED`
  This query is executed via `db.query_all(stmt)` outside of a database transaction. In PostgreSQL, `FOR UPDATE` locks only persist for the duration of the transaction. Because `db.query_all` runs in autocommit mode, the row lock is released immediately upon query completion. When multiple worker replicas run `run_outbox_relay_loop` concurrently (such as in `compose.scale.yaml`), both replicas poll the exact same batch of events simultaneously. Both replicas will publish duplicate messages to Kafka topics and duplicate Redis WebSocket events before `mark_outbox_event_processed` is executed.
- **Actionable Remediation**:
  1. Wrap outbox polling, publishing, and status marking inside a dedicated database transaction block:
     ```rust
     let tx = db.begin().await?;
     let events = poll_in_tx(&tx, limit).await?;
     // publish to Kafka / Redis
     mark_processed_in_tx(&tx, event.id).await?;
     tx.commit().await?;
     ```
  2. Alternatively, perform an atomic status transition at claim time using an update lock:
     ```sql
     UPDATE outbox_events SET processed_at = NOW() 
     WHERE id IN (
       SELECT id FROM outbox_events WHERE processed_at IS NULL 
       ORDER BY created_at ASC LIMIT $1 FOR UPDATE SKIP LOCKED
     ) RETURNING *;
     ```

---

### [MOB-ARC-01] Native Session Non-Persistence: Missing Native Storage Driver
- **Subsystem**: `mobile`
- **Category**: Architecture & Design / Dependencies & Security
- **File Paths & Code References**:
  - `mobile/src/platform/storage/storage.native.ts` (lines 10–44)
  - `mobile/package.json` (lines 14–22)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Low
  - *Rationale*: Core user session state is purged on every native app backgrounding/restart.
- **Concrete Impact**:
  `storage.native.ts` attempts to dynamically require `@react-native-async-storage/async-storage` at runtime (lines 33–40). Because it is neither declared in `package.json` nor installed in `node_modules`, the code silently catches the resolution error and assigns `persistenceProvider = inMemoryProvider` (lines 11–24, 42). On iOS and Android, authentication tokens (`hastag_token`), user sessions (`hastag_user`), and onboarding flags are stored strictly in volatile RAM. Whenever the user closes the app or the OS reclaims memory, all authentication state is destroyed, requiring SMS OTP login on every single launch.
- **Actionable Remediation**:
  1. Install `expo-secure-store` (recommended for tokens) and `@react-native-async-storage/async-storage`:
     `npx expo install expo-secure-store @react-native-async-storage/async-storage`
  2. Implement `storage.native.ts` using `expo-secure-store` for sensitive authentication keys (`AUTH_TOKEN`, `CURRENT_USER`) and AsyncStorage for general cache.
  3. Ensure async storage hydration completes during the native splash screen before rendering main UI.

---

### [MOB-ARC-02] Ad-hoc Page-State Routing Instead of Standard Mobile Navigation
- **Subsystem**: `mobile`
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `mobile/App.tsx` (lines 46, 79, 439–465, 519–621)
  - `mobile/src/screens/ChatScreen.tsx` (lines 188–190, 267–275)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: Lack of standard navigation framework causes immediate app termination on Android Back button and prevents deep linking.
- **Concrete Impact**:
  Routing is implemented via a monolithic React state variable `const [page, setPage] = useState<PageKey>('Discover')` inside `App.tsx`:
  1. **Android Back Button Fatal Exit**: Pressing the Android hardware back button immediately terminates the application instead of navigating back from a chat thread or profile card to the previous view.
  2. **No Deep Linking / URL Sync**: Screens cannot be deep-linked (`hastag://chat/:id`) or shared via browser URLs on React Native Web.
  3. **No Screen Transition Animations**: Native gestures (like iOS swipe-to-back) and transitions are absent; screens mount/unmount abruptly.
  4. **State Annihilation on Tab Change**: Switching tabs unmounts non-active screens, discarding scroll offsets and form drafts.
- **Actionable Remediation**:
  1. Adopt Expo Router (`expo-router`) or React Navigation 7 (`@react-navigation/native-stack` + `@react-navigation/bottom-tabs`).
  2. Define a typed navigation hierarchy and link route params to deep links.
  3. Bind native Android `BackHandler` events to navigation stack pop actions.

---

### [MOB-ARC-03] Metro Platform-Splitting Violation in Storage Module
- **Subsystem**: `mobile`
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `mobile/src/platform/storage/index.ts` (lines 5–15)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Defeats Metro bundler tree-shaking and platform file resolution conventions.
- **Concrete Impact**:
  `index.ts` statically imports both platform adapters simultaneously:
  ```typescript
  import * as webStorage from './storage.web';
  import * as nativeStorage from './storage.native';
  const activeModule = Platform.OS === 'web' ? webStorage : nativeStorage;
  ```
  This defeats Metro's platform-specific resolution (`.web.ts` vs `.native.ts`). Web-specific DOM code (`window.localStorage`) and native fallback stubs are bundled into all targets, inflating bundle size and risking runtime crashes on platforms with strict globals.
- **Actionable Remediation**:
  Remove static cross-imports in `index.ts`. Export storage functions directly using Metro's native platform file resolution (`storage.ts` delegating automatically to `storage.web.ts` and `storage.native.ts`).

---

### [MOB-ARC-04] Monolithic Mutable Singleton Realtime Store
- **Subsystem**: `mobile`
- **Category**: Architecture & Design / Code Quality
- **File Paths & Code References**:
  - `mobile/src/lib/realtime.tsx` (lines 8–46, 249–274, 355–367, 396–402)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: Mutable global module state causes cross-screen error flashing, message race conditions, and test harness pollution.
- **Concrete Impact**:
  `realtime.tsx` manages all application realtime data (conversations, messages, notifications, interests, websocket connection status, drafts, message cursors) using 25+ global mutable module variables (`let ws`, `let snapshot`, `let session`, `let refreshing`, `let commandSequence`, `let reading`, etc.).
  1. A single top-level `error: string` field causes cross-subsystem error leakage: a background notification error overwrites active chat errors.
  2. Keyset pagination cursors (`chatBefore`, `chatAfter`) are global variables rather than per-conversation state, corrupting message history when switching between chat threads quickly.
  3. Testing requires complex regex transpilations and dynamic session hacking.
- **Actionable Remediation**:
  Refactor `realtime.tsx` into a structured, reactive state manager (such as Zustand or TanStack Query) with distinct query keys for conversations, messages per conversation, notifications, and connection status.

---

### [MOB-ARC-05] Fragile API Origin Fallback & Simulator Production Leak
- **Subsystem**: `mobile`
- **Category**: Architecture & Design / Security
- **File Paths & Code References**:
  - `mobile/src/lib/api.ts` (lines 93–114)
- **Priority**: **Medium**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Local development environments silently connect to live production Railway databases.
- **Concrete Impact**:
  `resolveApiBase()` checks `localStorage`, then `EXPO_PUBLIC_API_URL` (filtering out `http://localhost:8080`), then Android `10.0.2.2:8080`, and finally falls back to `https://hastag-api-production.up.railway.app`.
  If a developer sets `EXPO_PUBLIC_API_URL=http://localhost:8080` on an iOS simulator or web browser, the condition `env !== 'http://localhost:8080'` explicitly rejects it, silently connecting to the **live production Railway database**.
- **Actionable Remediation**:
  Honor `EXPO_PUBLIC_API_URL` unconditionally when provided. Support `.env.development`, `.env.test`, and `.env.production` files. Fail fast with an informative error if an endpoint cannot be resolved.

---

### [OPS-ARC-01] Complete Exclusion of Standalone Python Worker from Containerization
- **Subsystem**: `infra` & `root scripts/tooling`
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `infra/compose.yaml` (lines 1–182)
  - `infra/compose.scale.yaml` (lines 79–111)
  - `worker/visual_profiler.py` (lines 1–320)
  - `worker/requirements.txt`
  - `railway.toml`, `railway.json`
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: Disconnect between codebase services and orchestration manifests leaves background ML workers un-deployable.
- **Concrete Impact**:
  A dedicated Python service (`worker/visual_profiler.py`) exists in the repository with its own Python dependencies (`torch`, `ultralytics`, `huggingface_hub`) for visual profiling over Kafka. However, neither `infra/compose.yaml`, `infra/compose.scale.yaml`, nor Railway configurations orchestrate it. In `infra/compose.scale.yaml`, the service named `worker` builds `infra/Dockerfile` (the Rust Axum backend binary) with `APP_ROLE: worker`. As a result, the Python worker is completely orphaned from deployment, containerization, and automated execution.
- **Actionable Remediation**:
  1. Author an Architecture Decision Record (ADR) defining the service boundary: either deprecate the Python worker if its functionality was ported to Rust, or formalize it as a containerized microservice.
  2. If keeping Python: Create `infra/Dockerfile.worker`, add a `worker-python` service definition to `infra/compose.yaml` and `infra/compose.scale.yaml`, and configure environment variables, healthchecks, and Kafka consumer group tracking.

---

### [OPS-ARC-02] Dual-Database Architecture with Schema Duplication & Relational Boundary Breakdown
- **Subsystem**: `infra`
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `infra/compose.yaml` (lines 4–29: `db`, lines 30–52: `vector-db`, lines 119–120: `DATABASE_URL` and `VECTOR_DATABASE_URL`)
  - `infra/compose.scale.yaml` (lines 30–31, 62–63, 97–98)
  - `backend/migrations/`
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: Provisioning two independent PostgreSQL instances destroys relational integrity and wastes resources.
- **Concrete Impact**:
  `compose.yaml` provisions two independent PostgreSQL containers (`hastag-db` on port 5432 and `hastag-vector-db` on port 5433), both running identical `pgvector/pgvector:pg16` images. Both databases mount `001_records.sql`, `002_pgvector.sql`, and `003_rag_profile_chunks.sql`.
  Relational integrity between relational entities (users, profiles, matches) and vector embeddings is completely severed at the database engine level. Foreign keys cannot cross independent PostgreSQL instance connections, forcing the application layer to implement manual eventual consistency. Doubles database maintenance overhead, memory consumption, connection pooling complexity, and backup pipelines.
- **Actionable Remediation**:
  1. Consolidate into a single primary PostgreSQL 16 container that hosts both relational tables and vector embeddings using schemas (`public` and `vectors`) or unified tables.
  2. If physical isolation is genuinely required for scaling vector search, document the exact distributed consistency architecture and replace duplicated migrations with clean, disjoint schemas.

---

### [OPS-ARC-03] Conflicting Dual Railway Deployment Descriptors (`railway.json` vs `railway.toml`)
- **Subsystem**: `root scripts/tooling` & `infra`
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `railway.json` (lines 1–11)
  - `railway.toml` (lines 1–9)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Conflicting Infrastructure-as-Code manifests create deployment precedence ambiguities.
- **Concrete Impact**:
  Both `railway.json` and `railway.toml` are committed at the root of the repository. `railway.toml` specifies `startCommand = "/usr/local/bin/hastag-api"` and `healthcheckPath = "/health"`, whereas `railway.json` specifies `restartPolicyMaxRetries: 5` but omits `healthcheckPath`. Furthermore, both configs only define a single service building `infra/Dockerfile`. Multiple production domains are referenced in code (`hastag-api-production.up.railway.app`, `hastag-chat-production.up.railway.app`), but there is no multi-service IaC definition.
- **Actionable Remediation**:
  1. Eliminate `railway.json` and standardize on `railway.toml` as the sole source of truth.
  2. Implement a multi-service Railway deployment configuration or establish an explicit GitHub Actions deploy workflow.

---

### [OPS-ARC-04] Web Build Bypassed via Brittle AST Regex Monkey-Patching Scripts
- **Subsystem**: `root scripts/tooling`
- **Category**: Architecture & Design
- **File Paths & Code References**:
  - `scripts/bundle-web.js` (lines 1–70)
  - `scripts/build-persona-bundle.js` (lines 1–82)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: Bypasses standard web compiler toolchain with fragile string regex replacement of numeric Metro module IDs.
- **Concrete Impact**:
  Rather than utilizing standard Expo/Metro web export (`npx expo export --platform web`), these scripts load an already-exported minified bundle (`index-*.js`), transpile individual TypeScript source files with `typescript.transpileModule`, create a fake React Native mock object `_rn` and fake `require()` function, and regex-replace hardcoded Metro module IDs (`140, 189, 190, 191, 194, 195, 197, 198, 199, 205, 206`).
  Any change to mobile dependencies or clean Expo export regenerates numeric module IDs, immediately breaking the monkey-patched bundle with unhandled runtime errors (`Unknown require: ...`).
- **Actionable Remediation**:
  1. Retire `scripts/bundle-web.js` and `scripts/build-persona-bundle.js`.
  2. Standardize on the official Expo build pipeline: `npm --prefix mobile run export:web` with appropriate webpack/metro configuration plugins for web polyfills.

---

```
================================================================================
DIMENSION 2: CODE QUALITY & MAINTAINABILITY
================================================================================
```

### [BE-CQ-01] Hardcoded Mock Users Catalog & Dev Hacks in Production Persistence Layers
- **Subsystem**: `backend`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `backend/src/mock_users.rs` (lines 1–54)
  - `backend/src/infrastructure/store/records.rs` (lines 561–589, `save_notification_with_outbox`)
  - `backend/src/application/usecases/auth.rs` (lines 132–146, `verify_phone_otp`)
  - `backend/src/application/usecases/media/mod.rs` (lines 405–440, 533–563)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: 254KB static test fixture compiled into binary and hardcoded into production persistence and business paths.
- **Concrete Impact**:
  `mock_users.rs` includes a 254KB static JSON catalog (`include_str!("mock_users_catalog.json")`) compiled directly into the binary. In `store/records.rs`, `save_notification_with_outbox` contains production logic that inspects `crate::mock_users::find_mock_user_by_id(&notification.user_id)` and invents placeholder phones. In `auth.rs`, OTP verification intercepts phones in `find_mock_user_by_phone`. In `media/mod.rs`, public photo listings synthesize mock photos if active assets are empty. This tightly couples testing fixtures with core business and persistence paths, introducing confusing branches and masking real production bugs.
- **Actionable Remediation**:
  1. Isolate mock user catalog generation and seeding into standalone database seeding scripts (e.g. `scripts/seed-cloud-200.mjs` or a Rust CLI migration tool).
  2. Remove references to `crate::mock_users` from `store/records.rs`, `media/mod.rs`, and `auth.rs`.
  3. Ensure production repositories rely solely on database state.

---

### [BE-CQ-02] Fragile SQL Array Formatting for PostgreSQL Vector Indexing
- **Subsystem**: `backend`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `backend/src/infrastructure/matching/indexing.rs` (lines 271–294)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: SQL string trimming corrupts PostgreSQL GIN array indexes.
- **Concrete Impact**:
  In `index_profile`, hobbies are serialized to a JSON string (`tags_json`) and passed to PostgreSQL via:
  `string_to_array(trim(both '[]' from $5), ',')::text[]`
  If a user has hobbies with spaces, quotes, or commas (e.g., `["cafe hopping", "books, music"]`), `string_to_array` does not handle JSON escaping. Every element retains outer quote characters (`"\"cafe hopping\""`). Worse, if hobbies is empty `[]`, `trim(both '[]' from "[]")` produces an empty string `""`, and in PostgreSQL, `string_to_array("", ",")` evaluates to `{""}` (an array with one empty string element), NOT an empty array `{}`. This corrupts GIN index lookups and hashtag matching.
- **Actionable Remediation**:
  1. Pass tags directly as a native PostgreSQL array parameter (`Vec<String>`) rather than string interpolation through JSON trimming.
  2. In SeaORM, bind `profile.hobbies.clone()` as a native string array value, or use `ARRAY(SELECT jsonb_array_elements_text($5::jsonb))` which safely converts any JSON array to a Postgres `text[]`.

---

### [BE-CQ-03] Database Table Bloat from Unpruned Sessions & Rate Limit Records
- **Subsystem**: `backend`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `backend/src/infrastructure/store/records.rs` (lines 42–69, 197–227)
  - `backend/src/presentation/http/middleware.rs` (lines 155–181, fallback rate limiting)
  - `backend/src/application/usecases/auth.rs` (lines 191–204, 215–226)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Unbounded PostgreSQL table growth degrading index size and query latency.
- **Concrete Impact**:
  Sessions (`kind = 'session'`) and rate limit records (`kind = 'rate_limit'`) are saved directly into the `records` table with `expires_at` timestamps inside their JSON payloads. However, there is no TTL mechanism, reaper task, or scheduled cleanup job in the backend. Over weeks and months of operation, hundreds of thousands of expired session and rate-limit rows remain indefinitely in the `records` table. This causes table and index bloat on `records_owner_kind_id` and `records_peer_kind_id`, increasing I/O latency for all entity lookups.
- **Actionable Remediation**:
  1. Implement a periodic background cleanup task (e.g., inside `outbox_relay` or a dedicated cron worker) that deletes expired sessions:
     `DELETE FROM records WHERE kind = 'session' AND (data::jsonb->>'expires_at')::bigint < EXTRACT(EPOCH FROM NOW());`
  2. For rate limiting, mandate Redis in production environments so ephemeral counters expire automatically via Redis `EXPIRE` without touching PostgreSQL.

---

### [BE-CQ-04] Duplicate HTTP Route Registrations and API Versioning Drift
- **Subsystem**: `backend`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `backend/src/presentation/http/mod.rs` (lines 79–133)
- **Priority**: **Low**
  - *Risk*: Low | *Effort*: Low
  - *Rationale*: Technical drift and maintenance confusion across mobile and frontend clients.
- **Concrete Impact**:
  In `router()`, multiple pairs of redundant routes are registered:
  - `/api/auth/otp/request` AND `/v1/auth/otp/request`
  - `/api/auth/otp/verify` AND `/v1/auth/otp/verify`
  - `/api/profile/birth-chart/interpret` AND `/v1/profile/birth-chart/interpret`
  - `/api/notifications` AND `/v1/notifications`
  - `/api/notifications/read` AND `/v1/notifications/read`
  This duplication was introduced during iterative frontend migrations and now requires maintaining multiple routes and tests in parallel.
- **Actionable Remediation**:
  1. Standardize on the `/v1/` and `/v2/` versioned path prefixes.
  2. Deprecate unversioned `/api/` paths with 301 redirects or formal deprecation headers.

---

### [MOB-CQ-01] TypeScript Compilation Failure in Core Match Component
- **Subsystem**: `mobile`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `mobile/src/components/PersonaMatchCard.tsx` (lines 89, 259, 260, 302, 305, 306, 310, 311, 405)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Low
  - *Rationale*: Fails `tsc --noEmit` with 9 errors, breaking CI build validation.
- **Concrete Impact**:
  Running `npm run typecheck` produces 9 fatal compiler errors:
  - Line 89: `TS2367: This comparison appears to be unintentional because the types '"interest"' and '"pass"' have no overlap.`
  - Lines 259, 260, 302, 305, 306, 310, 311, 405: `TS2339: Property 'identity' | 'eyebrow' | 'chips' | 'chip' | 'chipText' does not exist on type ...`
  Blocks CI/CD pipelines and causes elements in the match card detail view (badges, tags, chips) to render unstyled or misaligned.
- **Actionable Remediation**:
  1. Fix the boolean branching on line 89 (`const direction = decision === 'pass' ? -1 : 1`).
  2. Add the missing style definitions (`identity`, `eyebrow`, `chips`, `chip`, `chipText`) to `StyleSheet.create`.

---

### [MOB-CQ-02] Monolithic Screen Components & High Cyclomatic Complexity
- **Subsystem**: `mobile`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `mobile/src/screens/PersonaMatchesScreen.tsx` (1,492 lines)
  - `mobile/App.tsx` (1,091 lines)
  - `mobile/src/screens/PersonaScreen.tsx` (827 lines)
  - `mobile/src/screens/DashboardScreen.tsx` (749 lines)
  - `mobile/src/screens/ProfileScreen.tsx` (720 lines)
  - `mobile/src/components/PersonaMatchCard.tsx` (688 lines)
  - `mobile/src/screens/ChatScreen.tsx` (663 lines)
- **Priority**: **High**
  - *Risk*: Medium | *Effort*: High
  - *Rationale*: 7 files contain over 70% of the mobile codebase; excessive re-render cascades and cognitive overload.
- **Concrete Impact**:
  Core screens encapsulate hundreds of lines of inline styles, business logic, nested modal sub-trees, and state management in single monolithic files. In `PersonaMatchesScreen`, typing a character into the conversational search input causes the entire 1,500-line component tree to re-evaluate, causing noticeable input latency on mobile devices.
- **Actionable Remediation**:
  Decompose monolithic screens into dedicated sub-components:
  - Extract conversational search drawer/modal into `ConversationalSearchModal.tsx`.
  - Extract the 5-card deck selector strip into `DeckSlotStrip.tsx`.
  - Move styles into co-located or feature-scoped style modules.

---

### [MOB-CQ-03] Synthetic / Mock Data Hardcoded in Production UI
- **Subsystem**: `mobile`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `mobile/src/screens/DashboardScreen.tsx` (lines 190, 198, 203, 211, 219)
  - `mobile/App.tsx` (line 610)
  - `mobile/src/screens/ProfileScreen.tsx` (lines 116–118)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Fake metrics display fabricated match counts to new users.
- **Concrete Impact**:
  Multiple screens contain hardcoded fallback mock values that disguise empty or uninitialized data:
  - `DashboardScreen.tsx`: `peopleMatched || 7`, `mutual || 2`, `'Waiting on one reply'`, `conversations.filter(...).length || 1`, `impressions || 18`.
  - `App.tsx`: `<Text style={s.tabCountText}>3</Text>` hardcoded History badge.
  - `ProfileScreen.tsx`: Uploads a mock 1x1 base64 transparent PNG image for natal chart analysis.
  A newly onboarded user with 0 connections sees fabricated statistics (7 matches, 2 mutual connections, 18 views, 3 history items).
- **Actionable Remediation**:
  Replace synthetic fallbacks with honest empty states (`0` or neutral placeholders like `—`). Connect natal chart interpretation to a real image picker asset.

---

### [MOB-CQ-04] Chat List Virtualization Anti-Pattern (ScrollView vs Inverted FlatList)
- **Subsystem**: `mobile`
- **Category**: Code Quality & Maintainability / Performance
- **File Paths & Code References**:
  - `mobile/src/screens/ChatScreen.tsx` (lines 158–177, 299–348)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Medium
  - *Rationale*: Non-virtualized chat thread causes memory bloat and scroll flicker.
- **Concrete Impact**:
  Chat messages are rendered using a plain `ScrollView` rather than an inverted virtualized `FlatList`. Manual layout height measurement hacks (`onMessagesContentSizeChange`) attempt to preserve scroll position when loading older history. Visible scroll jumping/flickering occurs when loading older messages, and unbounded memory consumption degrades performance on long chats.
- **Actionable Remediation**:
  Refactor chat thread to an inverted `FlatList` (`inverted={true}`) with `maintainVisibleContentPosition`.

---

### [MOB-CQ-05] Dead / Orphaned Code
- **Subsystem**: `mobile`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `mobile/src/components/InteractiveEditorialStage.tsx` (lines 1–9)
- **Priority**: **Low**
  - *Risk*: Low | *Effort*: Low
  - *Rationale*: Unused component clutter.
- **Concrete Impact**:
  An empty component stub returning `null` that is never imported or referenced anywhere in the mobile subsystem.
- **Actionable Remediation**:
  Delete `InteractiveEditorialStage.tsx`.

---

### [MOB-CQ-06] Inconsistent Localization & Brand Inconsistency
- **Subsystem**: `mobile`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `mobile/src/screens/PersonaMatchesScreen.tsx` (lines 535, 675, 688)
  - `mobile/src/components/PersonaMatchCard.tsx` (lines 174, 186)
  - `mobile/src/screens/MatchHistoryScreen.tsx` (lines 20–65)
  - `mobile/src/screens/IntroScreen.tsx` (lines 51, 86)
  - `mobile/app.json` (lines 3, 10, 13)
- **Priority**: **Medium**
  - *Risk*: Low | *Effort*: Medium
  - *Rationale*: Hardcoded mixed-language strings and conflicting app branding (`hastag#` vs `luma`).
- **Concrete Impact**:
  Hardcoded Thai strings are mixed into JSX alongside English strings without an i18n system. Additionally, the application branding is mixed between `hastag#` (in manifests and backend) and `luma` (in Intro and navigation headers), creating a fragmented user experience.
- **Actionable Remediation**:
  Implement `i18next` and `expo-localization`. Consolidate all Thai and English text into structured locale dictionaries. Unify branding to `hastag#` across all manifests and components.

---

### [OPS-CQ-01] Broken Core Seed Script Crashing on Missing `fixtures/users.json`
- **Subsystem**: `root scripts/tooling`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `scripts/seed.mjs` (line 6)
  - `package.json` (lines 25–26: `"seed": "SEED_COUNT=1000 node scripts/seed.mjs"`, `"seed:1000": "SEED_COUNT=1000 node scripts/seed.mjs"`)
  - `scripts/test-containers.sh` (line 42)
  - `scripts/verify-postgres.mjs` (line 5)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Low
  - *Rationale*: Core developer seeding command crashes immediately with `ENOENT`.
- **Concrete Impact**:
  `scripts/seed.mjs` line 6 attempts to load `../fixtures/users.json`. The `fixtures/` directory does not exist in the repository. Running `npm run seed`, `npm run seed:1000`, or `scripts/test-containers.sh` immediately crashes with `ENOENT: no such file or directory, open '.../fixtures/users.json'`, completely blocking local developer onboarding and container verification.
- **Actionable Remediation**:
  1. Update `scripts/seed.mjs` to read from the existing verified dataset (`data/mock_users_200.json`) or generate synthetic accounts in-memory via `scripts/lib/persona-generator.mjs`.
  2. Ensure all references to `fixtures/users.json` across `seed.mjs` and `verify-postgres.mjs` are updated to valid dataset paths.

---

### [OPS-CQ-02] Broken Persona Verification Script Crashing on Missing Fixture
- **Subsystem**: `root scripts/tooling`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `scripts/verify-personas.mjs` (line 20)
  - `package.json` (line 28: `"verify:personas": "node scripts/verify-personas.mjs"`)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Low
  - *Rationale*: Persona verification pipeline inoperable due to missing `fixtures/personas-1000.json`.
- **Concrete Impact**:
  `scripts/verify-personas.mjs` line 20 attempts to load `../fixtures/personas-1000.json`. This file does not exist in the repository. Running `npm run verify:personas` crashes with an unhandled `ENOENT` exception when reading the manifest.
- **Actionable Remediation**:
  Modify `scripts/verify-personas.mjs` to either accept a dynamic manifest path argument with fallback to `data/mock_users_200.json`, or generate the test personas dynamically using `buildPersonas()` from `scripts/persona-1000.mjs`.

---

### [OPS-CQ-03] Hardcoded Developer Brain Directory Paths in Web Bundling Script
- **Subsystem**: `root scripts/tooling`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `scripts/bundle-web.js` (lines 80, 83)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Absolute host filesystem paths break script on any machine other than original author's.
- **Concrete Impact**:
  `scripts/bundle-web.js` contains hardcoded user-specific filesystem paths:
  `/Users/nammon/.gemini/antigravity/brain/7a5954d9-a269-48eb-94e8-72aa1b4cbd45/preview-mobile.png`.
  Running this script in CI or on another developer's workstation throws fatal `ENOENT` errors when attempting to write screenshots.
- **Actionable Remediation**:
  Replace hardcoded absolute paths with repo-relative paths (`path.resolve(process.cwd(), 'artifacts/preview-mobile.png')`).

---

### [OPS-CQ-04] Unhandled Ephemeral File Dependency on `.tmp/local-users-200.json` in Migrations
- **Subsystem**: `root scripts/tooling`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `scripts/migrate-personas-provider.mjs` (lines 8, 20)
  - `package.json` (line 7: `"seed:provider:200": "node scripts/migrate-personas-provider.mjs"`)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Hidden dependency on git-ignored files breaks repeatable execution on fresh checkouts.
- **Concrete Impact**:
  `scripts/migrate-personas-provider.mjs` defaults `PERSONA_MANIFEST` to `.tmp/local-users-200.json`. Because `.tmp/` is ignored by `.gitignore`, running `npm run seed:provider:200` fails on a fresh checkout with an unhandled exception.
- **Actionable Remediation**:
  Default the manifest path to the committed dataset `data/mock_users_200.json`. Add an explicit file-existence check with an informative error message.

---

### [OPS-CQ-05] Code Duplication in AWS SigV4 Request Signers Across Scripts
- **Subsystem**: `root scripts/tooling`
- **Category**: Code Quality & Maintainability
- **File Paths & Code References**:
  - `scripts/lib/r2-uploader.mjs` (lines 100–220)
  - `scripts/cleanup-orphan-r2-photos.mjs` (lines 14–85)
  - `scripts/tests/test_m1_adversarial_network_security.mjs` (lines 29–110)
- **Priority**: **Medium**
  - *Risk*: Low | *Effort*: Low
  - *Rationale*: Cryptographic signature code copy-pasted across three scripts with minor divergence.
- **Concrete Impact**:
  AWS Signature Version 4 calculation has been re-implemented from scratch across three separate files with slight variations in header handling, date formatting, and canonical request hashing, increasing maintenance overhead and bug risk.
- **Actionable Remediation**:
  Consolidate SigV4 request signing into a single exported utility in `scripts/lib/s3-signer.mjs`, or adopt the official `@aws-sdk/client-s3` dependency.

---

```
================================================================================
DIMENSION 3: DEPENDENCIES & SECURITY / VULNERABILITIES
================================================================================
```

### [BE-SEC-01] Unauthenticated Public Admin / Batch Publish Endpoint
- **Subsystem**: `backend`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `backend/src/presentation/http/handlers/persona.rs` (lines 110–143, `persona_batch_publish`)
  - `backend/src/presentation/http/mod.rs` (lines 103–105)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Low
  - *Rationale*: Broken authentication / authorization on an administrative endpoint with massive Denial of Service and Data Tampering risk.
- **Concrete Impact**:
  The route `/v2/persona/batch-publish` accepts a POST request with up to 16MB of JSON payload (`DefaultBodyLimit::max(16 * 1024 * 1024)`). Crucially, **no authentication check** exists on this endpoint:
  ```rust
  pub(crate) async fn persona_batch_publish(
      State(service): State<AppState>,
      Json(items): Json<Vec<BatchPublishItem>>,
  ) -> ApiResult
  ```
  It does not check for a bearer token, does not check `is_admin_authorized`, and does not verify `x-admin-key`. Any anonymous attacker can:
  1. Overwrite any user's persona and profile in the database by supplying their `user_id`.
  2. Send batches without embeddings, forcing the backend to invoke Gemini/OpenAI embedding APIs in a loop (`p_svc.ai.embeddings(...)`), causing severe financial cost exhaustion and provider quota starvation.
- **Actionable Remediation**:
  1. Immediately add administrative authorization to `persona_batch_publish`:
     ```rust
     if !super::auth::is_admin_authorized(&headers) {
         return Err(HttpError::App(AppError(ErrorKind::Forbidden, "Admin authorization required".into())));
     }
     ```
  2. Rate limit and restrict the endpoint to private VPC / internal cluster ingress only.

---

### [BE-SEC-02] Missing Production SMS Delivery Provider in OTP Flow
- **Subsystem**: `backend`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `backend/src/infrastructure/adapters/redis.rs` (lines 482–491, `request_otp`)
  - `backend/src/application/usecases/auth.rs` (lines 40–46)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Medium
  - *Rationale*: Core authentication pathway is non-functional in production; real users cannot log in.
- **Concrete Impact**:
  In `RedisAdapter::request_otp`, when an OTP is requested:
  `let code = generate_otp_code();`
  The code is stored in Redis under `otp:code:{phone}`. Then:
  ```rust
  if !is_production_env() {
      println!("[OTP MOCK] Sent OTP {} to {}", code, phone);
      self.last_codes.write().await.insert(phone.to_string(), code);
  }
  ```
  In production (`APP_ENV=production`), console logging is disabled and `demo_code` is not returned. However, **there is no SMS delivery provider** implemented (no Twilio, AWS SNS, Infobip, or ThaiBulkSMS integration). As a result, the OTP code is generated and saved in Redis, but is never sent to the user's phone. Real users in production cannot authenticate or register.
- **Actionable Remediation**:
  1. Define an `SmsDeliveryPort` in `application/ports.rs`.
  2. Implement an SMS delivery adapter using a reputable SMS gateway (e.g., Twilio or ThaiBulkSMS for Thailand E.164 numbers).
  3. Wire the SMS port into `request_otp` so codes are dispatched when `APP_ENV=production`.

---

### [BE-SEC-03] Missing Python Dependency `google-generativeai` in `worker/requirements.txt`
- **Subsystem**: `worker`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `worker/requirements.txt` (lines 1–6)
  - `worker/visual_profiler.py` (lines 19–21)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Missing package causes runtime import failure on clean worker installs.
- **Concrete Impact**:
  `worker/visual_profiler.py` imports `google.generativeai`. However, `worker/requirements.txt` omits it. If an operator sets up the worker environment using `pip install -r worker/requirements.txt`, `genai` fails to import, and Tier 2 Gemini VLM vibe enrichment silently fails and falls back to deterministic heuristics.
- **Actionable Remediation**:
  Add `google-genai` (or `google-generativeai`) to `worker/requirements.txt` with pinned versions.

---

### [BE-SEC-04] Deprecated Google GenAI Library in Worker
- **Subsystem**: `worker`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `worker/visual_profiler.py` (lines 19, 52–58, 112)
- **Priority**: **Low**
  - *Risk*: Low | *Effort*: Low
  - *Rationale*: `google.generativeai` has been superseded by Google's official `google-genai` SDK.
- **Concrete Impact**:
  Google officially deprecated `google.generativeai` in favor of the unified `google-genai` SDK (`from google import genai`). Using deprecated libraries risks future API incompatibility and lack of security patches.
- **Actionable Remediation**:
  Upgrade `worker/visual_profiler.py` to use `google-genai`:
  ```python
  from google import genai
  client = genai.Client(api_key=os.environ.get("GEMINI_API_KEY"))
  ```

---

### [MOB-SEC-01] Insecure Plaintext Storage for Sensitive Auth Tokens
- **Subsystem**: `mobile`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `mobile/src/platform/storage/storage.web.ts` (lines 32–39, 73)
  - `mobile/src/platform/storage/types.ts` (lines 6–9)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Low
  - *Rationale*: Sensitive authentication credentials stored in plaintext without hardware-backed encryption.
- **Concrete Impact**:
  JWT authentication tokens (`hastag_token`) and user sessions are stored unencrypted in `window.localStorage` on Web and in plain memory on Native. Lacks OS-level hardware-backed KeyStore / Keychain security on mobile, and is vulnerable to XSS extraction on Web.
- **Actionable Remediation**:
  Install and implement `expo-secure-store` for native token persistence. On web, consider `httpOnly` secure cookies or an encrypted storage wrapper.

---

### [MOB-SEC-02] Hardcoded Production API and WebSocket Endpoints in Client Code
- **Subsystem**: `mobile`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `mobile/src/lib/api.ts` (lines 93–94)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Live production Railway URLs hardcoded in client application bundle.
- **Concrete Impact**:
  `DEFAULT_API_URL` (`https://hastag-api-production.up.railway.app`) and `DEFAULT_WS_URL` (`wss://hastag-chat-production.up.railway.app/ws`) are hardcoded as fallbacks in client code. Leaks production architecture details into client source code, and causes staging/testing environments to accidentally hit live production.
- **Actionable Remediation**:
  Move all endpoint URLs to environment variables (`EXPO_PUBLIC_API_URL` / `EXPO_PUBLIC_WS_URL`) managed by Expo configuration. Fail fast in non-production environments if missing.

---

### [MOB-SEC-03] Missing Critical Native Expo Dependencies
- **Subsystem**: `mobile`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `mobile/package.json` (lines 14–22)
  - `mobile/src/components/PhotoGallery.tsx` (lines 108–111, 174)
  - `mobile/src/components/PersonaMatchCard.tsx` (lines 105–138)
- **Priority**: **High**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Missing fundamental packages degrade native graphics, gestures, and security.
- **Concrete Impact**:
  - Missing `expo-linear-gradient`: Photo scrims fall back to flat black boxes on mobile.
  - Missing `react-native-gesture-handler` & `react-native-reanimated`: Forces cards to use legacy JS-thread `PanResponder`, causing swipe stutter.
  - Missing `expo-secure-store`: Required for secure token storage.
  - Missing `expo-haptics`: Missing tactile feedback on match actions.
- **Actionable Remediation**:
  Install standard Expo packages:
  `npx expo install expo-secure-store expo-linear-gradient expo-haptics react-native-gesture-handler react-native-reanimated`

---

### [MOB-SEC-04] Anomalous TypeScript Dependency Version
- **Subsystem**: `mobile`
- **Category**: Dependencies & Security
- **File Paths & Code References**:
  - `mobile/package.json` (line 26)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Pre-release TypeScript version causes package manager instability.
- **Concrete Impact**:
  `package.json` declares `"typescript": "~6.0.3"`. TypeScript 6.x is not a released stable branch (current stable is 5.8.x). Results in non-deterministic compiler behavior across developer workstations.
- **Actionable Remediation**:
  Pin TypeScript to `~5.8.2` or the version validated by Expo SDK 58.

---

### [OPS-SEC-01] Hardcoded Production Google Gemini API Key in Source Control
- **Subsystem**: `root scripts/tooling`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `scripts/publish-all-personas.mjs` (line 13)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Low
  - *Rationale*: Live production API credential exposed in plaintext in public repository files.
- **Concrete Impact**:
  Line 13 contains:
  ```javascript
  const GEMINI_KEY = process.env.GEMINI_API_KEY || '<REDACTED-LEAKED-KEY-revoke-in-Google-AI-Studio>';
  ```
  Anyone with repository access can consume the Gemini API quota, view associated Google Cloud projects, or incur unexpected billing costs.
- **Actionable Remediation**:
  1. **Immediately revoke** the exposed Gemini API key in the Google AI Studio / Google Cloud console.
  2. Remove the hardcoded string from `scripts/publish-all-personas.mjs` and require `process.env.GEMINI_API_KEY` to be passed explicitly.
  3. Purge the credential from git history using `git-filter-repo` or BFG Repo-Cleaner.

---

### [OPS-SEC-02] Multiple Maintenance Scripts Default Directly to Production Railway API
- **Subsystem**: `root scripts/tooling`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `scripts/sync-200-users-auth.mjs` (line 13)
  - `scripts/publish-all-personas.mjs` (line 12)
  - `scripts/seed-cloud-200.mjs` (line 12)
  - `scripts/bind-cloud-phones.mjs` (line 5)
  - `scripts/sync-200-visual-profiles.mjs` (line 13)
  - `.env` (lines 1–4)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Maintenance scripts inadvertently modify production data when run locally without environment variables.
- **Concrete Impact**:
  Operational and maintenance scripts fall back to `https://hastag-api-production.up.railway.app` by default. A developer executing `node scripts/bind-cloud-phones.mjs` or `node scripts/seed-cloud-200.mjs` locally will inadvertently execute seedings, phone binds, or data deletions against the **live production database**.
- **Actionable Remediation**:
  Change default fallbacks in all scripts to `http://127.0.0.1:8080`. Require an explicit flag (`--target=production` or `ALLOW_PRODUCTION=true`) before connecting to production domains.

---

### [OPS-SEC-03] Path Traversal Vulnerability (CWE-22) in Custom Static File Server
- **Subsystem**: `root scripts/tooling`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `scripts/serve-dist.js` (lines 25–29, 35)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Custom HTTP server lacks path containment checks, allowing remote exfiltration of host files.
- **Concrete Impact**:
  `scripts/serve-dist.js` resolves requested paths via `path.join(root, urlPath)`. There is no check verifying that `filePath.startsWith(root)`. If a request contains directory traversal sequences (`/../../package.json` or encoded `%2e%2e`), `path.join(root, urlPath)` traverses out of `mobile/dist` and streams arbitrary files (`.env`, source code, credentials) from the host machine to any client reaching port 8081.
- **Actionable Remediation**:
  Normalize the resolved path and enforce `resolved.startsWith(root)`, or replace the custom server with an audited package like `npx serve`.

---

### [OPS-SEC-04] Default Insecure Passwords, Unauthenticated Redis, and Unencrypted Kafka in Compose
- **Subsystem**: `infra`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `infra/compose.yaml` (lines 8–11, 34–37, 53–67, 71–89)
  - `infra/compose.scale.yaml` (lines 30, 32, 33)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Predictable passwords, unauthenticated Redis, and plaintext Kafka listeners.
- **Concrete Impact**:
  If compose ports (5432, 5433, 6379, 9092) are exposed on host networks, unauthenticated attackers can flush Redis keys, publish rogue Kafka messages, or dump PostgreSQL tables.
- **Actionable Remediation**:
  1. Enforce strict `127.0.0.1` binding for exposed database ports in development.
  2. Fail container startup if default credentials are used in non-development environments (`APP_ENV=production`).
  3. Enable Redis authentication (`--requirepass`) and Kafka SASL_PLAINTEXT in staging and scale environments.

---

### [OPS-SEC-05] Unpinned and Unverified HuggingFace Model Weights Download
- **Subsystem**: `root scripts/tooling`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `scripts/enrich_visual_archetypes.py` (lines 8–9, 54)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: PyTorch pickle deserialization of unpinned remote weights creates arbitrary code execution risk.
- **Concrete Impact**:
  `scripts/enrich_visual_archetypes.py` calls `hf_hub_download(repo_id="Anzhc/Race-Classification-FairFace-YOLOv8", filename="Race-CLS-FairFace_yolov8m.pt")` without commit pinning or SHA-256 verification. If the upstream repository is compromised, loading the `.pt` file executes arbitrary Python code via pickle deserialization.
- **Actionable Remediation**:
  Pin the exact HuggingFace commit hash (revision parameter) and verify SHA-256 checksums before loading model weights.

---

### [OPS-SEC-06] High-Severity Dependency Vulnerabilities and Lack of Root Monorepo Workspaces
- **Subsystem**: `root` & `mobile`
- **Category**: Dependencies & Security / Vulnerabilities
- **File Paths & Code References**:
  - `package.json` (lines 1–37)
  - `mobile/package.json` (lines 1–28)
  - `mobile/package-lock.json`
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: 26 vulnerabilities in mobile dependencies and disjoint package management trees.
- **Concrete Impact**:
  `npm audit` in `mobile/` identifies 26 vulnerabilities (including 6 High severity in `tar` and `uuid`). The absence of an npm workspace (`"workspaces": ["mobile"]`) causes version drift and awkward `--prefix mobile` command flags.
- **Actionable Remediation**:
  1. Convert root to an npm workspace: add `"workspaces": ["mobile"]` to root `package.json`.
  2. Add `"engines": { "node": ">=20.12.0" }` to root `package.json`.
  3. Run `npm update` and resolve vulnerable transitive dependencies in `mobile/`.

---

```
================================================================================
DIMENSION 4: TEST COVERAGE & QUALITY
================================================================================
```

### [BE-TST-01] Broken Compilation in Integration Test Suite (`challenger_dyn_backend_tests.rs`)
- **Subsystem**: `backend`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `backend/tests/challenger_dyn_backend_tests.rs` (lines 16–41)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Compiler errors prevent the automated backend test suite from executing.
- **Concrete Impact**:
  Running `cargo test` or `cargo check --tests --manifest-path backend/Cargo.toml` fails immediately:
  ```
  error[E0063]: missing fields `visual_archetypes` and `visual_summary` in initializer of `SelfProfile`
    --> tests/challenger_dyn_backend_tests.rs:16:23
  ```
  When visual archetype fields were added to `SelfProfile`, this test fixture was omitted. As a result, `cargo test` aborts before executing any unit or integration tests, masking potential regressions.
- **Actionable Remediation**:
  1. Update `sample_valid_persona_v3()` in `tests/challenger_dyn_backend_tests.rs` to include:
     ```rust
     visual_archetypes: vec![],
     visual_summary: String::new(),
     ```
  2. Implement `Default` or a builder pattern for `SelfProfile` (`..Default::default()`) to insulate fixtures from future schema additions.

---

### [BE-TST-02] Zero Test Coverage for `worker/` Subsystem
- **Subsystem**: `worker`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `worker/` (entire directory)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: Entire Python visual profiling subsystem has zero automated test coverage.
- **Concrete Impact**:
  There are no unit tests, integration tests, or mock tests anywhere in `worker/`. FairFace classification parsing, multi-photo probability averaging, VLM JSON response cleaning, and CLI parameter parsing are 100% uncovered. If Gemini outputs unexpected markdown or FairFace returns unexpected tensor shapes, the worker crashes without warning.
- **Actionable Remediation**:
  1. Introduce `pytest` test suite in `worker/tests/` (e.g. `test_visual_profiler.py`).
  2. Add unit tests with synthetic test images and mock Gemini responses.
  3. Add a CI step in GitHub Actions to execute `pytest worker/`.

---

### [BE-TST-03] Production PostgreSQL Tests Marked `#[ignore]` & SQLite Behavioral Differences
- **Subsystem**: `backend`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `backend/tests/postgres_identity.rs` (line 9)
  - `backend/tests/postgres_notifications.rs` (line 9)
  - `backend/tests/common/mod.rs` (lines 17–22)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Medium
  - *Rationale*: Standard test runs bypass PostgreSQL, testing only SQLite which lacks pgvector and SKIP LOCKED.
- **Concrete Impact**:
  Every routine test run (`cargo test`) tests against in-memory SQLite (`Store::connect("sqlite::memory:")`). SQLite does not support pgvector, does not support `FOR UPDATE SKIP LOCKED`, does not enforce JSONB constraints, and handles parameter binding differently. The few tests that actually target PostgreSQL are explicitly marked `#[ignore]`. As a result, regressions in PostgreSQL schema, vector distance calculations, and outbox concurrency cannot be caught by standard CI pipelines.
- **Actionable Remediation**:
  1. Provide a Dockerized PostgreSQL test harness (e.g. using `testcontainers` or Docker Compose service `db` in CI).
  2. Enable running ignored PostgreSQL tests automatically in CI via `cargo test -- --ignored`.

---

### [BE-TST-04] Concurrency-Unsafe `std::env::set_var` in Shared Test Harness
- **Subsystem**: `backend`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `backend/tests/common/mod.rs` (line 18)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Global process environment variable mutation causes data races in parallel test runners.
- **Concrete Impact**:
  In `setup_app_and_store()`, the code calls `std::env::set_var("DEMO_MODE", "true")`. Cargo runs integration tests in parallel across multiple threads. Modifying process environment variables while other threads read them causes data races. Tests testing production environment guards (`is_production_env()` or `DEMO_MODE=false`) flake intermittently when executed simultaneously.
- **Actionable Remediation**:
  Replace global environment variable mutations with explicit dependency injection in application configuration (`AppConfig` struct passed into `app_with_integrations`).

---

### [MOB-TST-01] 0% Component & Screen Test Coverage
- **Subsystem**: `mobile`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `mobile/src/screens/*` (8 screen files)
  - `mobile/src/components/*` (7 component files)
  - `mobile/src/ui/*` (4 UI files)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Medium
  - *Rationale*: Zero automated tests exist for any screen or UI component in the mobile subsystem.
- **Concrete Impact**:
  None of the 8 screens (`PersonaMatchesScreen`, `ChatScreen`, `ProfileScreen`, `DashboardScreen`, `MatchHistoryScreen`, `PersonaScreen`, `IntroScreen`, `SocialScreen`) have any tests. Broken renders and regressions (such as the 9 TypeScript errors in `PersonaMatchCard.tsx`) are completely invisible to automated test runners.
- **Actionable Remediation**:
  1. Configure Jest with `jest-expo` and `@testing-library/react-native`.
  2. Implement snapshot and interaction tests for key screens and components (`PersonaMatchCard`, `ChatScreen`, `DashboardScreen`).

---

### [MOB-TST-02] Three Mobile Test Suites Omitted from CI / npm test
- **Subsystem**: `mobile`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `package.json` (line 11)
  - `mobile/src/lib/__tests__/interest-history.test.mjs`
  - `mobile/src/lib/__tests__/match-gesture.test.mjs`
  - `mobile/src/lib/__tests__/realtime.test.mjs`
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: 3 of 5 existing test suites are excluded from `npm test`.
- **Concrete Impact**:
  In root `package.json`, `test:unit:js` runs only:
  `node --test --test-isolation=none mobile/src/lib/__tests__/persona.test.mjs mobile/src/lib/__tests__/theme-regressions.test.mjs infra/media-cdn/worker.test.mjs`
  Three existing test files (`interest-history`, `match-gesture`, and `realtime`) are completely excluded. Regressions breaking realtime messaging logic or gesture thresholds pass `npm test` without detection.
- **Actionable Remediation**:
  Update `test:unit:js` in `package.json` to include all mobile test suites, or use a test glob (`mobile/src/lib/__tests__/**/*.test.*`).

---

### [MOB-TST-03] Fragile String-Replacement / new Function Test Execution
- **Subsystem**: `mobile`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `mobile/src/lib/__tests__/realtime.test.mjs` (lines 6–10, 39)
  - `mobile/src/lib/__tests__/persona.test.mjs` (lines 4–7)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: Tests read TypeScript files as raw strings and regex-strip imports for `new Function()` execution.
- **Concrete Impact**:
  Because no standard transpiler or test runner (like Vitest/Jest) is configured, test files read source TypeScript files as raw text using `readFileSync`, strip types with Node's experimental `stripTypeScriptTypes`, strip imports with regex, and execute them via `new Function(...)`. Extremely brittle: minor import syntax changes break test execution. Node emits experimental warnings on every run.
- **Actionable Remediation**:
  Migrate to a standard TypeScript test runner (Vitest or Jest with `ts-jest` / `babel-jest`).

---

### [OPS-TST-01] Complete Absence of Automated CI/CD Pipelines and PR Verification
- **Subsystem**: `root scripts/tooling`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `.github/workflows/` (entirely missing)
  - Root directory (no `.gitlab-ci.yml`, `Jenkinsfile`, or CircleCI configs)
- **Priority**: **Critical**
  - *Risk*: Critical | *Effort*: Medium
  - *Rationale*: Zero automated PR or commit testing allows broken builds to merge unnoticed.
- **Concrete Impact**:
  There is zero automated Continuous Integration pipeline configured for the repository. Broken scripts, syntax errors, and regressions (such as the 9 TypeScript errors in `PersonaMatchCard.tsx` and the missing fixture files in `scripts/seed.mjs`) are committed directly to main branches without detection.
- **Actionable Remediation**:
  Create `.github/workflows/ci.yml` running:
  - Rust unit and integration tests (`cargo test --manifest-path backend/Cargo.toml`)
  - Mobile typecheck (`npm --prefix mobile run typecheck`)
  - Container smoke verification (`bash scripts/test-containers.sh`)
  - Script integrity tests (`npm run test:unit:js`)

---

### [OPS-TST-02] Disconnected and Unmonitored Security/Adversarial Test Suites in `scripts/tests/`
- **Subsystem**: `root scripts/tooling`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `scripts/tests/adversarial_photo_integrity.mjs` (22KB)
  - `scripts/tests/test_m1_adversarial_network_security.mjs` (28KB, 736 lines)
  - `scripts/tests/test_m1_photos.mjs` (11KB)
  - `scripts/tests/test_m2_persona.mjs` (13KB)
  - `scripts/tests/test_mock_dataset.mjs` (1.8KB)
  - `package.json` (lines 8–21)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: 1,500+ lines of security and adversarial tests are completely disconnected from any runner.
- **Concrete Impact**:
  A comprehensive suite of 5 test files exists under `scripts/tests/`, including detailed adversarial security tests (signature tampering, path traversal, concurrency). None of these test files are wired into `npm test`, `npm run test:unit`, `npm run test:all`, or any script in `package.json`. Over 1,500 lines of rigorous test code are completely dormant.
- **Actionable Remediation**:
  1. Add an `npm run test:scripts` entry to `package.json` running `node --test scripts/tests/*.mjs`.
  2. Include `test:scripts` in `npm run test:all`.

---

### [OPS-TST-03] Database Engine Parity Discrepancy Between Local E2E Tests (SQLite) and Compose (PostgreSQL)
- **Subsystem**: `root scripts/tooling`
- **Category**: Test Coverage & Quality
- **File Paths & Code References**:
  - `playwright.config.ts` (lines 14, 55–79)
  - `package.json` (lines 14, 15)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: E2E tests run against SQLite while production runs PostgreSQL with pgvector.
- **Concrete Impact**:
  In `playwright.config.ts`, non-containerized E2E runs (`npm run test:e2e`) launch the backend with SQLite:
  `DEMO_MODE=true DATABASE_URL=sqlite://.tmp/e2e.db?mode=rwc`
  Conversely, containerized tests (`npm run test:e2e:containers`) use PostgreSQL 16 with pgvector. SQLite does not support pgvector, PostgreSQL array types (`json_array_elements_text`), Kafka outbox event streaming, or PostgreSQL migrations. E2E tests passing locally on SQLite fail when deployed against PostgreSQL.
- **Actionable Remediation**:
  Standardize E2E testing to always run against a live PostgreSQL container, or clearly partition test suites into `test:e2e:mock` vs `test:e2e:integration` with explicit capability assertions.

---

```
================================================================================
DIMENSION 5: INFRASTRUCTURE & CONFIGURATION
================================================================================
```

### [BE-INF-01] Containerization Disconnect Between Backend Image and Python Worker
- **Subsystem**: `infra` / `worker` / `backend`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `infra/Dockerfile` (lines 15–28)
  - `infra/compose.yaml` (lines 99–151)
  - `infra/compose.scale.yaml` (lines 79–110)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: Dockerfile builds a pure Rust binary; Python worker cannot run in containerized environments.
- **Concrete Impact**:
  `infra/Dockerfile` builds `debian:bookworm-slim` containing only the compiled Rust binary `/usr/local/bin/hastag-api` and assets. Python is not installed. In `infra/compose.scale.yaml`, the `worker:` service builds from `infra/Dockerfile` and runs `APP_ROLE=worker` (the Rust outbox/media worker). There is no Dockerfile for `worker/visual_profiler.py`, and no service in `compose.yaml` or `compose.scale.yaml` executes it. The Python worker only functions on developer laptops with manual `venv` setup.
- **Actionable Remediation**:
  1. If Python worker is retained: create `infra/Dockerfile.worker` based on a PyTorch/Python image, and add a `visual-worker` service to `compose.yaml`.
  2. If Python worker is retired: remove `worker/` and consolidate all visual profiling into the pure Rust `tract-onnx` pipeline already present in `backend/src/domain/visual_profile.rs`.

---

### [BE-INF-02] Redundant / Dead `vector-db` Container in Docker Compose
- **Subsystem**: `infra` / `backend`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `infra/compose.yaml` (lines 30–51, service `vector-db`)
  - `backend/src/main.rs` (lines 11–26)
- **Priority**: **Low**
  - *Risk*: Low | *Effort*: Low
  - *Rationale*: Unused PostgreSQL container running on port 5433 wastes RAM and CPU.
- **Concrete Impact**:
  `infra/compose.yaml` spins up two PostgreSQL 16 instances with pgvector: `db` on port 5432 (`hastag`) and `vector-db` on port 5433 (`hastag_vectors`). However, in `backend/src/main.rs`, the application only connects to `DATABASE_URL` (`db`). The environment variable `VECTOR_DATABASE_URL` is never used to instantiate a second connection pool in `main.rs`. All tables (`records`, `profile_vectors`, `user_profile_chunks`) are migrated and queried on `db`. Running `vector-db` consumes ~150MB of RAM and background CPU for no reason.
- **Actionable Remediation**:
  Remove the redundant `vector-db` service from `infra/compose.yaml` and `infra/compose.scale.yaml`. Maintain a single PostgreSQL instance with pgvector for both relational and vector data.

---

### [BE-INF-03] Fragile Database Casting in Vector Search Query Causing Platform-Wide Crashes
- **Subsystem**: `backend`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `backend/src/infrastructure/matching/search.rs` (lines 385–392)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Unhandled SQL runtime casting exception leading to total vector search failure for all users.
- **Concrete Impact**:
  In `search_store`, the production hybrid search query includes:
  `AND EXTRACT(YEAR FROM age(CURRENT_DATE,(p.data::jsonb->>'birth_date')::date)) BETWEEN $6 AND $7`
  In PostgreSQL, casting text to `::date` is strict. If even a single profile row in `records` has an empty string `""`, `null`, or an unexpected date format (e.g. from legacy records or mock users), PostgreSQL aborts the entire transaction with:
  `ERROR: invalid input syntax for type date: ""`
  Because `records.data` is an untyped TEXT column without schema validation, a single malformed profile causes every vector search query across the entire application to fail.
- **Actionable Remediation**:
  1. Replace strict `::date` casting with safe regex date handling or pre-calculated birth year extraction:
     `AND (p.data::jsonb->>'birth_date') ~ '^\d{4}-\d{2}-\d{2}$'`
     `AND EXTRACT(YEAR FROM age(CURRENT_DATE, NULLIF(p.data::jsonb->>'birth_date', '')::date)) BETWEEN $6 AND $7`
  2. Better yet, query the typed `birth_date` column on `users` table instead of parsing raw JSON text from `records.data`.

---

### [BE-INF-04] 60MB Binary ONNX Model and SQLite WAL Artifacts Committed to Git
- **Subsystem**: `backend`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `backend/assets/fairface_yolov8m.onnx` (60MB)
  - `backend/hastag.db`, `backend/hastag.db-shm`, `backend/hastag.db-wal` (815KB)
- **Priority**: **Medium**
  - *Risk*: Low | *Effort*: Low
  - *Rationale*: Large binary models and active database transaction files committed to Git repository.
- **Concrete Impact**:
  A 60MB binary ONNX model is stored directly in git history under `backend/assets/fairface_yolov8m.onnx`. In addition, runtime SQLite database files (`hastag.db`, `hastag.db-wal` totaling ~850KB) are tracked and committed. Binary commits cause Git repository bloat, slow down CI checkouts, and tracking active database files creates merge conflicts whenever tests or local servers run.
- **Actionable Remediation**:
  1. Add `*.db`, `*.db-shm`, and `*.db-wal` to `.gitignore` and remove tracked files from Git index (`git rm --cached backend/hastag.db*`).
  2. Store large ML models (`*.onnx`, `*.pt`) in Git LFS or download them during build/deployment from an asset bucket (S3 / Cloudflare R2 / HuggingFace Hub).

---

### [MOB-INF-01] Missing EAS Build Configuration (`eas.json`)
- **Subsystem**: `mobile`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `mobile/app.json` (lines 29–33)
  - `mobile/package.json` (line 25)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: EAS project ID configured in `app.json`, but `eas.json` is missing from repository.
- **Concrete Impact**:
  Running `eas build` fails immediately. Developers and CI cannot produce cloud iOS (.ipa) or Android (.aab) distribution binaries.
- **Actionable Remediation**:
  Create `mobile/eas.json` defining `development`, `preview`, and `production` build profiles with credentials and environment configuration.

---

### [MOB-INF-02] Incomplete Application Manifest in `app.json`
- **Subsystem**: `mobile`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `mobile/app.json` (lines 1–35)
- **Priority**: **High**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Missing app icon, splash screen, and deep link URL scheme declarations.
- **Concrete Impact**:
  `app.json` is missing standard production metadata:
  - Missing `"icon"` and `"adaptiveIcon"` (app displays default Expo icon).
  - Missing `"splash"` screen configuration (causes jarring blank white flash during native boot).
  - Missing `"scheme"` (prevents deep linking on iOS and Android).
  App stores reject builds without production icons and splash screens.
- **Actionable Remediation**:
  Add `"icon"`, `"splash"`, `"adaptiveIcon"`, and `"scheme"` to `mobile/app.json`.

---

### [MOB-INF-03] Total Absence of Mobile CI/CD Pipelines
- **Subsystem**: `mobile`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - Repository root (absence of `.github/workflows/`)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: No automated CI pipeline exists for mobile typechecking, testing, or building.
- **Concrete Impact**:
  Allows broken code (like the 9 TypeScript errors in `PersonaMatchCard.tsx`) to be committed and merged unnoticed.
- **Actionable Remediation**:
  Add a GitHub Actions workflow `.github/workflows/mobile-ci.yml` that runs `npm --prefix mobile run typecheck`, runs mobile unit tests, and verifies Expo exports (`npx expo export`).

---

### [MOB-INF-04] Missing Linting and Code Formatting Tooling
- **Subsystem**: `mobile`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `mobile/package.json` (lines 6–13)
- **Priority**: **Medium**
  - *Risk*: Low | *Effort*: Low
  - *Rationale*: No ESLint or Prettier configurations in `mobile/`.
- **Concrete Impact**:
  Code style degradation and undetected syntax or lint anti-patterns across screens and components.
- **Actionable Remediation**:
  Install `eslint`, `eslint-config-expo`, and `prettier`. Add `"lint": "eslint ."` to `mobile/package.json`.

---

### [OPS-INF-01] Incompatible Commercial Nginx Plus Directive in `infra/nginx.scale.conf`
- **Subsystem**: `infra`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `infra/nginx.scale.conf` (lines 8–19)
  - `infra/compose.scale.yaml` (lines 112–132)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: NGINX Plus commercial syntax crashes open-source `nginx:1.27-alpine` on startup.
- **Concrete Impact**:
  `infra/nginx.scale.conf` configures upstream groups with:
  ```nginx
  upstream hastag_api {
    zone hastag_api 64k;
    least_conn;
    server backend:8080 resolve;
    server api2:8080 resolve;
  }
  ```
  The `server ... resolve` parameter inside an upstream block is exclusively an **NGINX Plus commercial feature**. In open-source NGINX (`nginx:1.27-alpine` as specified in `compose.scale.yaml`), passing `resolve` causes an immediate fatal configuration parsing error: `nginx: [emerg] invalid parameter "resolve"`.
  `docker compose -f infra/compose.scale.yaml up` fails to launch the load balancer, rendering the multi-instance scaled topology completely broken.
- **Actionable Remediation**:
  In open-source NGINX, dynamic DNS resolution of upstream containers must be implemented using variables with the `resolver` directive:
  ```nginx
  resolver 127.0.0.11 valid=10s ipv6=off;
  location / {
    set $upstream_backend "backend:8080";
    proxy_pass http://$upstream_backend;
  }
  ```
  Remove `server ... resolve;` syntax from `nginx.scale.conf`.

---

### [OPS-INF-02] Production URLs Hardcoded as Build Defaults in Frontend Dockerfile
- **Subsystem**: `infra`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `infra/Dockerfile.frontend` (lines 10–15)
  - `infra/compose.yaml` (lines 157–159)
- **Priority**: **High**
  - *Risk*: High | *Effort*: Low
  - *Rationale*: Local Docker Compose builds permanently embed production URLs into web client JavaScript.
- **Concrete Impact**:
  `infra/Dockerfile.frontend` defines:
  ```dockerfile
  ARG EXPO_PUBLIC_API_URL=https://hastag-api-production.up.railway.app
  ARG EXPO_PUBLIC_WS_URL=wss://hastag-chat-production.up.railway.app/ws
  ```
  Because Expo web exports compile environment variables into the static JavaScript bundle at build time, any container built without explicitly overriding these build args permanently embeds production Railway URLs into client bundles. Developers building containers locally (`docker compose up --build`) inadvertently connect their local web UI to the **production backend and production chat servers**.
- **Actionable Remediation**:
  Change default build arguments in `infra/Dockerfile.frontend` to local development URLs (`http://localhost:8080` and `ws://localhost:8080/ws`). In production CI/CD, inject the production URLs explicitly via build args.

---

### [OPS-INF-03] Frontend Nginx Container Runs as Root with Missing Security & Cache Headers
- **Subsystem**: `infra`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `infra/Dockerfile.frontend` (lines 19–45)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Container process runs as root without standard HTTP security headers or asset compression.
- **Concrete Impact**:
  Container breakout vulnerability if an Nginx remote code execution flaw occurs. Suboptimal frontend web delivery performance (uncompressed assets, no browser caching).
- **Actionable Remediation**:
  1. Run Nginx as non-root user `nginx` (or use `nginxinc/nginx-unprivileged:alpine`).
  2. Add an explicit `nginx.conf` template configuring security headers (`CSP`, `X-Content-Type-Options`, `X-Frame-Options`), gzip/brotli compression, and immutable caching for `/assets/`.

---

### [OPS-INF-04] Fragile Semicolon-Split Migrations Executed Out of Order Without Tracking
- **Subsystem**: `infra`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `backend/src/infrastructure/store/mod.rs` (lines 132–235)
  - `backend/migrations/`
- **Priority**: **High**
  - *Risk*: High | *Effort*: Medium
  - *Rationale*: Migrations split on `;` and re-executed on every boot without a migration tracking table.
- **Concrete Impact**:
  In `Store::migrate()`:
  1. Migrations are executed out of sequence: `001 -> 004 -> 005 -> 006 -> 002 -> 003`.
  2. SQL files are split via naive string splitting: `for sql in migration.split(';')`. If a stored procedure, trigger, or string literal contains a semicolon, the statement is broken into invalid syntax fragments.
  3. There is no migration tracking table (e.g. `_migrations`). All SQL statements are re-executed on every single server boot. Future `ALTER TABLE` statements will fail or crash the startup sequence.
- **Actionable Remediation**:
  1. Adopt a standard migration manager (e.g. `sea-orm-migration` or `sqlx-cli`).
  2. Enforce chronological migration execution (`001 -> 002 -> 003 -> 004 -> 005 -> 006`) and record applied migrations in a dedicated tracking table.

---

### [OPS-INF-05] Complete Absence of Rust Dependency Layer Caching in Backend Dockerfile
- **Subsystem**: `infra`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `infra/Dockerfile` (lines 11–13)
- **Priority**: **Medium**
  - *Risk*: Low | *Effort*: Low
  - *Rationale*: Every single line change recompiles 150+ Rust crates, causing 10–15 minute Docker build times.
- **Concrete Impact**:
  All backend source code is copied before `cargo build`. There is no layer caching for external crates or `librdkafka` compilation. Rebuilding the backend container takes 10–15+ minutes, severely degrading CI and local container development velocity.
- **Actionable Remediation**:
  Integrate `cargo-chef` in the multi-stage Dockerfile:
  - Stage 1: `cargo chef prepare --recipe-path recipe.json`
  - Stage 2: `cargo chef cook --release --recipe-path recipe.json`
  - Stage 3: `COPY backend/ . && cargo build --release`

---

### [OPS-INF-06] Missing Container Resource Limits and Complete Absence of Telemetry/Monitoring
- **Subsystem**: `infra`
- **Category**: Infrastructure & Configuration
- **File Paths & Code References**:
  - `infra/compose.yaml` (lines 1–182)
  - `infra/compose.scale.yaml` (lines 1–136)
- **Priority**: **Medium**
  - *Risk*: Medium | *Effort*: Low
  - *Rationale*: Containers lack CPU/memory limits and zero Prometheus/OpenTelemetry metrics are collected.
- **Concrete Impact**:
  Neither `compose.yaml` nor `compose.scale.yaml` define resource limits (`cpus`, `mem_limit`) for containers. Under load testing (e.g. `k6` executing 10,000 VUs via `infra/load-chat.js`), a memory leak or CPU spike in PostgreSQL, Kafka, or backend can exhaust host OS memory and trigger container OOM kills. Zero observability into production performance bottlenecks or websocket connection churn.
- **Actionable Remediation**:
  1. Add resource reservations and limits in compose files (`mem_limit: 1024M`).
  2. Provision a lightweight observability sidecar (Prometheus metrics endpoint and OpenTelemetry collector) in `infra/compose.yaml`.

---

## 4. Master Issue Reference Matrix

| ID | Title / Summary | Subsystem | Category | Priority |
| :--- | :--- | :--- | :--- | :---: |
| **BE-ARC-01** | Disconnected / Orphaned `worker/` Subsystem & Fragile Subprocess Invocation | `worker` / `backend` | Architecture & Design | **High** |
| **BE-ARC-02** | God-Interface & Segregation Violation in `Repository` Port | `backend` | Architecture & Design | **Medium** |
| **BE-ARC-03** | Duplicate & Divergent Identity Data Models (`records` vs `users`) | `backend` | Architecture & Design | **High** |
| **BE-ARC-04** | Non-Transactional Row Locking in Outbox Relay Worker | `backend` (worker) | Architecture & Design | **High** |
| **MOB-ARC-01** | Native Session Non-Persistence: Missing Native Storage Driver | `mobile` | Architecture & Design | **Critical** |
| **MOB-ARC-02** | Ad-hoc Page-State Routing Instead of Standard Mobile Navigation | `mobile` | Architecture & Design | **High** |
| **MOB-ARC-03** | Metro Platform-Splitting Violation in Storage Module | `mobile` | Architecture & Design | **Medium** |
| **MOB-ARC-04** | Monolithic Mutable Singleton Realtime Store | `mobile` | Architecture & Design | **High** |
| **MOB-ARC-05** | Fragile API Origin Fallback & Simulator Production Leak | `mobile` | Architecture & Design | **Medium** |
| **OPS-ARC-01** | Complete Exclusion of Standalone Python Worker from Containerization | `infra` & `root` | Architecture & Design | **High** |
| **OPS-ARC-02** | Dual-Database Architecture with Schema Duplication & Relational Boundary Breakdown | `infra` | Architecture & Design | **High** |
| **OPS-ARC-03** | Conflicting Dual Railway Deployment Descriptors (`railway.json` vs `railway.toml`) | `root scripts/tooling` | Architecture & Design | **Medium** |
| **OPS-ARC-04** | Web Build Bypassed via Brittle AST Regex Monkey-Patching Scripts | `root scripts/tooling` | Architecture & Design | **High** |
| **BE-CQ-01** | Hardcoded Mock Users Catalog & Dev Hacks in Production Persistence Layers | `backend` | Code Quality & Maintainability | **Medium** |
| **BE-CQ-02** | Fragile SQL Array Formatting for PostgreSQL Vector Indexing | `backend` | Code Quality & Maintainability | **Medium** |
| **BE-CQ-03** | Database Table Bloat from Unpruned Sessions & Rate Limit Records | `backend` | Code Quality & Maintainability | **High** |
| **BE-CQ-04** | Duplicate HTTP Route Registrations and API Versioning Drift | `backend` | Code Quality & Maintainability | **Low** |
| **MOB-CQ-01** | TypeScript Compilation Failure in Core Match Component | `mobile` | Code Quality & Maintainability | **Critical** |
| **MOB-CQ-02** | Monolithic Screen Components & High Cyclomatic Complexity | `mobile` | Code Quality & Maintainability | **High** |
| **MOB-CQ-03** | Synthetic / Mock Data Hardcoded in Production UI | `mobile` | Code Quality & Maintainability | **High** |
| **MOB-CQ-04** | Chat List Virtualization Anti-Pattern (ScrollView vs Inverted FlatList) | `mobile` | Code Quality & Maintainability | **Medium** |
| **MOB-CQ-05** | Dead / Orphaned Code | `mobile` | Code Quality & Maintainability | **Low** |
| **MOB-CQ-06** | Inconsistent Localization & Brand Inconsistency | `mobile` | Code Quality & Maintainability | **Medium** |
| **OPS-CQ-01** | Broken Core Seed Script Crashing on Missing `fixtures/users.json` | `root scripts/tooling` | Code Quality & Maintainability | **Critical** |
| **OPS-CQ-02** | Broken Persona Verification Script Crashing on Missing Fixture | `root scripts/tooling` | Code Quality & Maintainability | **Critical** |
| **OPS-CQ-03** | Hardcoded Developer Brain Directory Paths in Web Bundling Script | `root scripts/tooling` | Code Quality & Maintainability | **Medium** |
| **OPS-CQ-04** | Unhandled Ephemeral File Dependency on `.tmp/local-users-200.json` in Migrations | `root scripts/tooling` | Code Quality & Maintainability | **Medium** |
| **OPS-CQ-05** | Code Duplication in AWS SigV4 Request Signers Across Scripts | `root scripts/tooling` | Code Quality & Maintainability | **Medium** |
| **BE-SEC-01** | Unauthenticated Public Admin / Batch Publish Endpoint | `backend` | Dependencies & Security | **Critical** |
| **BE-SEC-02** | Missing Production SMS Delivery Provider in OTP Flow | `backend` | Dependencies & Security | **Critical** |
| **BE-SEC-03** | Missing Python Dependency `google-generativeai` in `worker/requirements.txt` | `worker` | Dependencies & Security | **Medium** |
| **BE-SEC-04** | Deprecated Google GenAI Library in Worker | `worker` | Dependencies & Security | **Low** |
| **MOB-SEC-01** | Insecure Plaintext Storage for Sensitive Auth Tokens | `mobile` | Dependencies & Security | **Critical** |
| **MOB-SEC-02** | Hardcoded Production API and WebSocket Endpoints in Client Code | `mobile` | Dependencies & Security | **High** |
| **MOB-SEC-03** | Missing Critical Native Expo Dependencies | `mobile` | Dependencies & Security | **High** |
| **MOB-SEC-04** | Anomalous TypeScript Dependency Version | `mobile` | Dependencies & Security | **Medium** |
| **OPS-SEC-01** | Hardcoded Production Google Gemini API Key in Source Control | `root scripts/tooling` | Dependencies & Security | **Critical** |
| **OPS-SEC-02** | Multiple Maintenance Scripts Default Directly to Production Railway API | `root scripts/tooling` | Dependencies & Security | **High** |
| **OPS-SEC-03** | Path Traversal Vulnerability (CWE-22) in Custom Static File Server | `root scripts/tooling` | Dependencies & Security | **High** |
| **OPS-SEC-04** | Default Insecure Passwords, Unauthenticated Redis, and Unencrypted Kafka in Compose | `infra` | Dependencies & Security | **Medium** |
| **OPS-SEC-05** | Unpinned and Unverified HuggingFace Model Weights Download | `root scripts/tooling` | Dependencies & Security | **Medium** |
| **OPS-SEC-06** | High-Severity Dependency Vulnerabilities and Lack of Root Monorepo Workspaces | `root` & `mobile` | Dependencies & Security | **Medium** |
| **BE-TST-01** | Broken Compilation in Integration Test Suite (`challenger_dyn_backend_tests.rs`) | `backend` | Test Coverage & Quality | **High** |
| **BE-TST-02** | Zero Test Coverage for `worker/` Subsystem | `worker` | Test Coverage & Quality | **High** |
| **BE-TST-03** | Production PostgreSQL Tests Marked `#[ignore]` & SQLite Behavioral Differences | `backend` | Test Coverage & Quality | **Medium** |
| **BE-TST-04** | Concurrency-Unsafe `std::env::set_var` in Shared Test Harness | `backend` | Test Coverage & Quality | **Medium** |
| **MOB-TST-01** | 0% Component & Screen Test Coverage | `mobile` | Test Coverage & Quality | **Critical** |
| **MOB-TST-02** | Three Mobile Test Suites Omitted from CI / npm test | `mobile` | Test Coverage & Quality | **High** |
| **MOB-TST-03** | Fragile String-Replacement / new Function Test Execution | `mobile` | Test Coverage & Quality | **High** |
| **OPS-TST-01** | Complete Absence of Automated CI/CD Pipelines and PR Verification | `root scripts/tooling` | Test Coverage & Quality | **Critical** |
| **OPS-TST-02** | Disconnected and Unmonitored Security/Adversarial Test Suites in `scripts/tests/` | `root scripts/tooling` | Test Coverage & Quality | **High** |
| **OPS-TST-03** | Database Engine Parity Discrepancy Between Local E2E Tests (SQLite) and Compose (PostgreSQL) | `root scripts/tooling` | Test Coverage & Quality | **High** |
| **BE-INF-01** | Containerization Disconnect Between Backend Image and Python Worker | `infra` / `worker` / `backend` | Infrastructure & Configuration | **High** |
| **BE-INF-02** | Redundant / Dead `vector-db` Container in Docker Compose | `infra` / `backend` | Infrastructure & Configuration | **Low** |
| **BE-INF-03** | Fragile Database Casting in Vector Search Query Causing Platform-Wide Crashes | `backend` | Infrastructure & Configuration | **High** |
| **BE-INF-04** | 60MB Binary ONNX Model and SQLite WAL Artifacts Committed to Git | `backend` | Infrastructure & Configuration | **Medium** |
| **MOB-INF-01** | Missing EAS Build Configuration (`eas.json`) | `mobile` | Infrastructure & Configuration | **High** |
| **MOB-INF-02** | Incomplete Application Manifest in `app.json` | `mobile` | Infrastructure & Configuration | **High** |
| **MOB-INF-03** | Total Absence of Mobile CI/CD Pipelines | `mobile` | Infrastructure & Configuration | **High** |
| **MOB-INF-04** | Missing Linting and Code Formatting Tooling | `mobile` | Infrastructure & Configuration | **Medium** |
| **OPS-INF-01** | Incompatible Commercial Nginx Plus Directive in `infra/nginx.scale.conf` | `infra` | Infrastructure & Configuration | **High** |
| **OPS-INF-02** | Production URLs Hardcoded as Build Defaults in Frontend Dockerfile | `infra` | Infrastructure & Configuration | **High** |
| **OPS-INF-03** | Frontend Nginx Container Runs as Root with Missing Security & Cache Headers | `infra` | Infrastructure & Configuration | **Medium** |
| **OPS-INF-04** | Fragile Semicolon-Split Migrations Executed Out of Order Without Tracking | `infra` | Infrastructure & Configuration | **High** |
| **OPS-INF-05** | Complete Absence of Rust Dependency Layer Caching in Backend Dockerfile | `infra` | Infrastructure & Configuration | **Medium** |
| **OPS-INF-06** | Missing Container Resource Limits and Complete Absence of Telemetry/Monitoring | `infra` | Infrastructure & Configuration | **Medium** |

---

## 5. Phased Remediation Roadmap

The remediation plan is sequenced across four logical, risk-weighted phases. Each phase builds upon the stability and verification gates established by the preceding phase.

### Phase 0: Immediate Critical Fixes & Security Triage (Week 1)
*Goal: Plug severe security vulnerabilities, eliminate credential leaks, unbreak core compilation gates, and restore native session persistence.*

1. **Security & Secrets Revocation**:
   - Invalidate exposed Google Gemini API key and remove plaintext string from `scripts/publish-all-personas.mjs` (`OPS-SEC-01`).
   - Add administrative authentication (`is_admin_authorized`) and rate limiting to `/v2/persona/batch-publish` (`BE-SEC-01`).
   - Patch path traversal vulnerability in `scripts/serve-dist.js` (`OPS-SEC-03`).
   - Neutralize production URL fallbacks across all scripts in `scripts/` to default to `http://127.0.0.1:8080` (`OPS-SEC-02`).
2. **Build & Compilation Unbreaking**:
   - Fix 9 TypeScript compiler errors in `mobile/src/components/PersonaMatchCard.tsx` (`MOB-CQ-01`).
   - Fix missing `SelfProfile` fields in backend test fixture `challenger_dyn_backend_tests.rs` (`BE-TST-01`).
   - Fix SQL `::date` casting vulnerability in vector search query (`BE-INF-03`).
3. **Core Functionality Restoration**:
   - Install `expo-secure-store` and `@react-native-async-storage/async-storage` in mobile to restore native session persistence (`MOB-ARC-01`, `MOB-SEC-01`).
   - Define `SmsDeliveryPort` and integrate SMS delivery gateway for production OTP authentication (`BE-SEC-02`).
   - Fix broken seed scripts (`scripts/seed.mjs`, `scripts/verify-personas.mjs`) by redirecting missing fixture paths to verified dataset `data/mock_users_200.json` (`OPS-CQ-01`, `OPS-CQ-02`).

### Phase 1: Core Architectural Stability & CI/CD Foundations (Weeks 2–3)
*Goal: Establish continuous integration gates, fix container scaling topology, resolve worker service boundaries, and unify database instances.*

1. **Continuous Integration & Automation**:
   - Create `.github/workflows/ci.yml` running Rust unit/integration tests, mobile typecheck, and script smoke tests on every pull request (`OPS-TST-01`, `MOB-INF-03`).
   - Connect the 3 omitted mobile test suites and 5 dormant security test suites in `scripts/tests/` into `npm test` (`MOB-TST-02`, `OPS-TST-02`).
2. **Infrastructure & Containerization Cleanup**:
   - Replace commercial NGINX Plus `resolve` directive in `infra/nginx.scale.conf` with variable-based DNS resolution for open-source NGINX (`OPS-INF-01`).
   - Update `infra/Dockerfile.frontend` build args to default to `http://localhost:8080` (`OPS-INF-02`).
   - Deprecate and remove redundant `vector-db` container in `infra/compose.yaml` (`BE-INF-02`, `OPS-ARC-02`).
   - Reorder migrations chronologically (`001 -> 002 -> 003 -> 004 -> 005 -> 006`) and introduce migration tracking table (`OPS-INF-04`).
3. **Worker & Concurrency Foundations**:
   - Author ADR on worker boundary: either formalize `infra/Dockerfile.worker` or consolidate inference into Rust `tract-onnx` (`BE-ARC-01`, `OPS-ARC-01`, `BE-INF-01`).
   - Fix non-transactional `FOR UPDATE SKIP LOCKED` in outbox relay to prevent duplicate event delivery (`BE-ARC-04`).
   - Add missing `google-genai` dependency to `worker/requirements.txt` (`BE-SEC-03`).

### Phase 2: Code Quality, Refactoring & Test Hardening (Weeks 3–4)
*Goal: Decompose monolithic screens, modernize mobile navigation, segregate backend ports, and introduce UI component testing.*

1. **Mobile Modernization**:
   - Migrate mobile routing from `useState<PageKey>` to Expo Router or React Navigation with Android hardware back-button support (`MOB-ARC-02`).
   - Decompose 1,500-line monolithic screens (`PersonaMatchesScreen.tsx`, `App.tsx`) into modular sub-components (`MOB-CQ-02`).
   - Remove fake hardcoded statistics from `DashboardScreen.tsx` and `App.tsx` (`MOB-CQ-03`).
   - Refactor `ChatScreen.tsx` from plain ScrollView to inverted `FlatList` (`MOB-CQ-04`).
   - Set up Jest + `@testing-library/react-native` and replace fragile regex `new Function` test harnesses with Vitest (`MOB-TST-01`, `MOB-TST-03`).
   - Install missing native Expo packages (`expo-linear-gradient`, `expo-haptics`, `react-native-reanimated`) (`MOB-SEC-03`).
2. **Backend & Persistence Refactoring**:
   - Segregate monolithic `Repository` trait into domain-specific ports (`KeyValueStorePort`, `ChatRepositoryPort`) without unimplemented stubs (`BE-ARC-02`).
   - Unify identity data model: deprecate untyped `records` user rows in favor of relational `users` table (`BE-ARC-03`).
   - Decouple 254KB static mock users catalog from production persistence paths (`BE-CQ-01`).
   - Implement automated reaper task to prune expired sessions and rate limits from PostgreSQL (`BE-CQ-03`).
   - Fix array binding in PostgreSQL vector indexing (`BE-CQ-02`).
   - Add unit tests for Python visual profiler worker (`BE-TST-02`).

### Phase 3: Infrastructure, Scalability & Performance Polish (Weeks 5–6)
*Goal: Build caching optimization, release engineering, telemetry observability, and repository hygiene.*

1. **Docker & Build Acceleration**:
   - Implement `cargo-chef` in `infra/Dockerfile` for Rust crate layer caching (`OPS-INF-05`).
   - Retire AST regex monkey-patching scripts (`bundle-web.js`) in favor of official `npx expo export` (`OPS-ARC-04`, `OPS-CQ-03`).
   - Run frontend Nginx as non-root user with security headers and asset compression (`OPS-INF-03`).
2. **Release Engineering**:
   - Create `mobile/eas.json` with development, preview, and production profiles (`MOB-INF-01`).
   - Complete `mobile/app.json` with app icons, splash screens, and deep-link schemes (`MOB-INF-02`).
   - Establish npm monorepo workspaces and resolve vulnerable mobile dependencies (`OPS-SEC-06`).
   - Consolidate Railway deployment manifests onto `railway.toml` (`OPS-ARC-03`).
3. **Observability & Hygiene**:
   - Configure container resource limits and integrate Prometheus/OpenTelemetry sidecars (`OPS-INF-06`).
   - Purge committed SQLite database files (`hastag.db*`) from git and move 60MB ONNX model to LFS/CDN (`BE-INF-04`).
   - Standardize API versioning and deprecate redundant `/api/` aliases (`BE-CQ-04`).
   - Configure ESLint and Prettier for mobile (`MOB-INF-04`).
   - Implement unified internationalization with `i18next` (`MOB-CQ-06`).

---

### Roadmap Dependency Flow

```
+-----------------------------------------------------------------------------------+
| PHASE 0: CRITICAL TRIAGE (Days 1–5)                                               |
| - Revoke Gemini Key [OPS-SEC-01]        - Auth on /persona/batch-publish [BE-SEC-01]  |
| - Patch Path Traversal [OPS-SEC-03]      - Neutralize Script Defaults [OPS-SEC-02]    |
| - Fix 9 TS Errors [MOB-CQ-01]            - Fix Backend Test Compilation [BE-TST-01]  |
| - Native Storage Driver [MOB-ARC-01]     - Production SMS Gateway [BE-SEC-02]        |
| - Fix Broken Seed Scripts [OPS-CQ-01]    - Fix Vector ::date Casting [BE-INF-03]     |
+-----------------------------------------------------------------------------------+
                                          |
                                          v
+-----------------------------------------------------------------------------------+
| PHASE 1: CI/CD & ARCHITECTURAL FOUNDATIONS (Weeks 2–3)                            |
| - Implement GitHub Actions CI [OPS-TST-01, MOB-INF-03]                            |
| - Connect All 8 Test Suites to npm test [MOB-TST-02, OPS-TST-02]                  |
| - Fix Nginx Scale DNS Upstream [OPS-INF-01]                                       |
| - Worker Containerization ADR & Image [BE-ARC-01, OPS-ARC-01, BE-INF-01]         |
| - Outbox Transactional Row Locking [BE-ARC-04]                                    |
| - Deprecate Redundant vector-db [BE-INF-02, OPS-ARC-02]                           |
| - Ordered Migrations & Schema Tracking [OPS-INF-04]                               |
+-----------------------------------------------------------------------------------+
                                          |
                                          v
+-----------------------------------------------------------------------------------+
| PHASE 2: CODE QUALITY, REFACTORING & TEST HARDENING (Weeks 3–4)                   |
| - Modernize Navigation with Android BackHandler [MOB-ARC-02]                      |
| - Decompose 1,500-Line Screens & Modals [MOB-CQ-02]                               |
| - Replace Fake UI Stats with Honest Empty States [MOB-CQ-03]                      |
| - Virtualize Chat with Inverted FlatList [MOB-CQ-04]                              |
| - Set up Jest / RNTL & Vitest Runners [MOB-TST-01, MOB-TST-03]                   |
| - Segregate Repository Trait into Granular Ports [BE-ARC-02]                      |
| - Unify Identity Schema (users over records) [BE-ARC-03]                          |
| - Decouple Mock Catalog & Prune Expired Sessions [BE-CQ-01, BE-CQ-03]             |
+-----------------------------------------------------------------------------------+
                                          |
                                          v
+-----------------------------------------------------------------------------------+
| PHASE 3: INFRASTRUCTURE, SCALABILITY & POLISH (Weeks 5–6)                         |
| - Rust Crate Layer Caching with cargo-chef [OPS-INF-05]                           |
| - Clean Expo Web Bundling (Retire AST monkey-patching) [OPS-ARC-04]               |
| - EAS Build Profiles & app.json Manifest Completion [MOB-INF-01, MOB-INF-02]     |
| - Container Resource Limits & Telemetry [OPS-INF-06]                              |
| - Git Purge of SQLite DB Files & LFS Model Storage [BE-INF-04]                    |
| - Monorepo npm Workspaces & Dependency Auditing [OPS-SEC-06]                      |
+-----------------------------------------------------------------------------------+
```

---

## 6. Verification & Audit Integrity Confirmation

In compliance with the mandatory integrity constraints of this audit:
1. **Zero Project Code Modifications**: No source code files, dependencies, database configurations, container definitions, or scripts in `backend/`, `mobile/`, `worker/`, `infra/`, or `scripts/` were modified, altered, or overwritten.
2. **Evidence-Grounded Findings**: All 66 technical debt items cite verified file paths, line ranges, and reproduction mechanisms observed in the repository.
3. **Sole Deliverable**: This report (`docs/technical-debt-audit.md`) is the exclusive output artifact generated outside agent workspace directories.

---
*Report certified by Teamwork Technical Debt Synthesis Worker — November 10, 2026*
