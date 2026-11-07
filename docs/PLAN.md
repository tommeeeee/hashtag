# hastag# implementation plan

## Product
Adults-only consent-based matching: required socioeconomic status, education, date of birth, gender, occupation, hobbies, preferences and country; optional birth chart text. Prompt -> constrained candidate retrieval -> explainable suggestions -> interest notification -> recipient acceptance -> private chat. Reject, block and authorization must prevent unwanted contact. Do not expose financial status or birth chart in candidate summaries.

## Architecture and delivery
Expo React Native (Android/iOS/web), Rust Axum API, SeaORM PostgreSQL with pgvector, configurable OpenAI-compatible embedding and agent providers. Explicit deterministic demo provider supports local E2E without credentials. Database is authoritative; no in-memory production persistence. Horizontal API scaling, bounded connections/requests, durable notifications, vector indexes and observability. Push delivery and native store builds require external credentials. Performance claims require measured load tests.

## Ten agents / exclusive ownership
1 API: backend/src/{main,lib,api,models}.rs + Cargo.toml
2 Persistence: backend/src/store.rs + backend/migrations/**
3 Retrieval/providers: backend/src/matching.rs
4 Onboarding: mobile/src/screens/ProfileScreen.tsx
5 Discovery: mobile/src/screens/DiscoverScreen.tsx
6 Social: mobile/src/screens/SocialScreen.tsx
7 Fixtures: scripts/seed.mjs + fixtures/**
8 API tests: backend/tests/**
9 Browser E2E: e2e/** + playwright.config.ts
10 Operations: infra/** + docs/OPERATIONS.md
Coordinator owns integration, mobile shell/client, configuration, README and review.
Runtime limit: three child agents at once, so ten agents are scheduled in waves.

## Shared API contract (v1)
JSON; error {error:string}; bearer token required except /health and POST /v1/auth/register, /v1/auth/login. Auth requests {email,password}; response {token,user_id}. GET/PUT /v1/profile -> Profile. Profile {id,display_name,status,education,birth_date,gender,occupation,hobbies:string[],preferences,country,birth_chart?:string}. POST /v1/matches {prompt} -> {matches:[{profile:Candidate,score:number,reason:string}]}; Candidate {id,display_name,education,gender,occupation,hobbies,country}. POST /v1/interests {recipient_id} -> Interest; GET /v1/interests -> {interests:Interest[]}; POST /v1/interests/{id}/respond {accept:boolean} -> Interest. Interest {id,sender_id,recipient_id,status:'pending'|'accepted'|'rejected'}. GET /v1/conversations -> {conversations:[{id,other_user_id,other_name}]}; conversation id equals accepted interest id. GET/POST /v1/conversations/{id}/messages (POST {body}) -> GET {messages:Message[]}, POST Message. Message {id,conversation_id,sender_id,body,created_at}. POST /v1/blocks {user_id}. GET /v1/notifications -> {notifications:[{id,kind,actor_id,interest_id,created_at}]}. GET /health.

## Completion gates
Cargo fmt/check/test; mobile TypeScript and web export; real API integration tests covering acceptance/chat authorization, age validation, search filters and privacy; Playwright two-user flow against running Rust backend; generated fixtures; operational limits documented. Native simulator/device validation and cloud load tests reported separately if unavailable.

## Accepted amendment: Clean Architecture
Backend follows inward dependencies: domain entities/errors; application use cases and repository/matching ports; infrastructure SeaORM and provider adapters; presentation Axum handlers. HTTP only extracts/maps requests; business authorization/consent/validation lives in application. Composition root wires concrete adapters. Compatibility root reexports preserve API integration tests. This requirement is a completion gate, not a future refactor.

## Current implementation review
Coordinator upgraded interest transitions and notifications to one database transaction, and replaced global interest scans with indexed participant lookups. Production matching now uses PostgreSQL pgvector retrieval; SQLite demo remains bounded. Native push, store release, production load validation and deployment credentials remain external release gates.

## Final review status
All ten work areas delivered and reviewed: API/Clean Architecture, persistence, retrieval/providers, onboarding, discovery, social, fixtures, API tests, Playwright, operations. Agent10 ran through the user-provided Antigravity CLI; session-scoped read-command permissions were used after headless read commands were initially denied. Coordinator corrected integration and documentation issues and validated the combined app. See VALIDATION.md for passed checks and remaining production gates. Local API8080 and Expo8081 are running with twelve synthetic users for review; the disposable PostgreSQL verification container was removed after tests.
