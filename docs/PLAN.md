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

## Full Dev Backend Deployment Plan (Cloud & Services)

### 1. Required Accounts & Services Checklist
| Service | สถานะ | วัตถุประสงค์ในระบบ | ค่าใช้จ่ายเบื้องต้น |
| :--- | :---: | :--- | :--- |
| **Railway** | **จำเป็น (Required)** | รัน 3 Services (`hastag-api`, `hastag-chat`, `hastag-worker`) + PostgreSQL (pgvector) + Redis | Free / Hobby ($5/mo) หรือตามปริมาณใช้จริง |
| **Cloudflare R2** | **จำเป็น (Required)** | จัดเก็บรูป Profile, Presigned Direct Upload, และ CDN แจกจ่ายรูปภาพ | ฟรี 10 GB แรก/เดือน (Zero Egress Fee) |
| **OpenAI / AI Provider** | **จำเป็น (สำหรับ Real AI Matching)** | Vector Embeddings (`text-embedding-3-small`) สำหรับ RAG & Profile Matching | Pay-per-token (ไม่กี่เซนต์สำหรับ Dev) |
| **Firebase** | **ยังไม่จำเป็น (Not Needed)** | ระบบ Auth/Realtime เราทำเองใน Rust หมดแล้ว (จะใช้เฉพาะตอนทำ Push Notification บน Mobile Native) | ฟรี |
| **Upstash Kafka** | **ทางเลือก (Optional)** | รองรับ Event Stream Outbox ถ้าต้องการต่อ External Worker ในอนาคต | มี Free Tier (10k msgs/day) หรือปล่อยว่างใน Dev |

### 2. Service Topology on Railway
- **`hastag-api`**: `APP_ROLE=api`, `HTTP_ROLE=api`, รับทราฟฟิก REST (`/v1/*`), `DB_MAX_CONNECTIONS=16`
- **`hastag-chat`**: `APP_ROLE=chat`, `HTTP_ROLE=chat`, รับเฉพาะ WebSocket (`/ws`) และ `/health`, `CHAT_DB_MAX_CONNECTIONS=16`
- **`hastag-worker`**: `APP_ROLE=worker`, `HTTP_ROLE=worker`, รัน Media worker (แปลงรูปภาพ) และ Outbox relay
- **Postgres Plugin**: ติดตั้ง Extension `vector` (pgvector)
- **Redis Plugin**: รองรับ Pub/Sub Cross-Replica Fanout, Token Cache, Rate Limiting

### 3. Step-by-Step Deployment Roadmap
1. **Setup Cloudflare R2**:
   - สร้าง Bucket `hastag-media-dev`
   - ใส่ CORS Policy อนุญาต `PUT, GET, HEAD`
   - ผูก Custom Domain หรือเปิด Public R2.dev เพื่อให้ได้ `MEDIA_CDN_BASE_URL`
   - สร้าง R2 API Token (Read & Write)
2. **Setup Railway Project**:
   - เพิ่ม PostgreSQL Plugin + รัน Migration (`001_records.sql` ถึง `006_chat_ordering.sql`)
   - เพิ่ม Redis Plugin
   - Deploy 3 Services จาก GitHub Repo เดียวกันโดยใช้ `infra/Dockerfile`
   - กำหนด Environment Variables กลาง (Postgres URL, Redis URL, S3/R2 credentials, OpenAI Key)
3. **Verify Dev Backend**:
   - Health check: `GET /health` บน API และ Chat
   - Photo upload flow: Request upload -> Direct PUT เข้า R2 -> Finalize -> Worker resize เป็น 3 variants
   - Real-time chat: ต่อ WSS ทดสอบรับส่งข้อความผ่าน Redis Fanout
