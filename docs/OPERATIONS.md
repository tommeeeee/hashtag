# Operations & Deployment Runbook (`hastag#`)

This document describes local development, container deployment, production topology, database scaling, secret handling, observability, and remaining external release gates for `hastag#`.

---

## 1. System Architecture Summary

### Backend (`hastag-api`)
- **Stack**: Rust (2021 edition, stable), Axum 0.8 HTTP server, SeaORM 1.1 persistence, PostgreSQL with `pgvector` in production (or SQLite in `DEMO_MODE=true`).
- **Clean Architecture Boundaries**:
  - `domain`: Core entities (`Profile`, `Candidate`, `Interest`), value constraints (18+ age validation, privacy rules hiding `status` and `birth_chart` from candidate summaries), and domain errors.
  - `application`: Use cases and ports (repository traits, embedding/agent matching traits, consent/block/authorization enforcement).
  - `infrastructure`: SeaORM persistence adapters, transactional interest + notification writes, `pgvector` HNSW similarity retrieval, and OpenAI-compatible embedding/agent HTTP adapters.
  - `presentation` & composition root: Axum handlers, middleware (timeout, concurrency limit, CORS, tracing), and startup wiring in `main.rs` / `lib.rs`.
- **Port & Health**: Listens on `BIND_ADDR` (default `127.0.0.1:8080` locally; container uses `0.0.0.0:8080`). Public health endpoint at `GET /health`.
- **API Surface (`/v1`)**:
  - Public: `POST /v1/auth/register`, `POST /v1/auth/login` (`{ email, password }` -> `{ token, user_id }`).
  - Protected (`Authorization: Bearer <token>`):
    - `GET / PUT /v1/profile`
    - `POST /v1/matches`
    - `POST / GET /v1/interests` and `POST /v1/interests/{id}/respond`
    - `GET /v1/notifications`
    - `GET /v1/conversations` and `GET / POST /v1/conversations/{id}/messages`
    - `POST /v1/blocks`

### Mobile & Web Client (`hastag-mobile`)
- **Stack**: Expo ~54.0.0, React 19.1.0, React Native 0.81.5 (`mobile/`).
- **Notifications**: Durable database notifications written atomically inside the same database transaction as interest state transitions; the client polls `GET /v1/notifications` every 10 seconds while the Connections screen is open. Native push (APNs/FCM) and WebSockets are not implemented yet.

---

## 2. Environment Variables & Secrets Management

Credentials and environment-specific settings are injected strictly via environment variables. Never commit `.env` files, API keys, or database passwords into source control.

| Variable | Default | Required in Prod | Description |
| :--- | :--- | :--- | :--- |
| `DEMO_MODE` | `false` (container) | Yes (`false`) | `true` enables local SQLite & deterministic demo matching without external AI keys; `false` requires PostgreSQL + `pgvector` and AI credentials. |
| `DATABASE_URL` | `sqlite://hastag.db?mode=rwc` (demo) | Yes | Connection string, e.g., `postgres://hastag:<password>@db:5432/hastag`. |
| `BIND_ADDR` | `127.0.0.1:8080` locally | No | Socket address for `hastag-api`. |
| `CORS_ORIGINS` | `http://localhost:8081,http://localhost:19006,http://127.0.0.1:8081` | Yes | Comma-separated allowed origins. |
| `AI_BASE_URL` | `https://api.openai.com/v1` | No | Base URL for OpenAI-compatible embedding and agent completion endpoints. |
| `AI_API_KEY` | *(none)* | Yes (unless overridden) | Shared API key for embedding and agent requests when `DEMO_MODE=false`. |
| `EMBEDDING_BASE_URL` | Falls back to `AI_BASE_URL` | No | Optional dedicated base URL for embeddings. |
| `EMBEDDING_API_KEY` | Falls back to `AI_API_KEY` | No | Optional dedicated API key for embeddings. |
| `EMBEDDING_MODEL` | `text-embedding-3-small` | No | Embedding model producing 1536-dimensional vectors (`vector(1536)`). |
| `AGENT_BASE_URL` | Falls back to `AI_BASE_URL` | No | Optional dedicated base URL for match explanation generation. |
| `AGENT_API_KEY` | Falls back to `AI_API_KEY` | No | Optional dedicated API key for match explanation generation. |
| `AGENT_MODEL` | `gpt-4.1-mini` | No | Chat completion model for candidate ranking/explanations. |
| `RUST_LOG` | `info` | No | `tracing` log filter (e.g., `info,hastag_api=debug`). |
| `EXPO_PUBLIC_API_URL` | Platform default | Yes (client build) | Explicit backend URL override for mobile/web builds. |

### Secret Handling Policy
- **Compose / Container Runtime**: `infra/compose.yaml` enforces `${POSTGRES_PASSWORD:?...}` so `docker compose` fails fast if a password is not supplied via the environment.
- **Production Secrets**: Store `DATABASE_URL`, `POSTGRES_PASSWORD`, `AI_API_KEY`, `EMBEDDING_API_KEY`, and `AGENT_API_KEY` in your platform's secret manager (AWS Secrets Manager, GCP Secret Manager, Vault, or Kubernetes ExternalSecrets) and mount them as runtime environment variables.

---

## 3. Local Development & Verification Workflows

### Backend (Local Demo Mode)
```bash
DEMO_MODE=true cargo run --manifest-path backend/Cargo.toml
```

### Mobile / Web Client
```bash
npm --prefix mobile install
npm --prefix mobile run typecheck
npm --prefix mobile run web
npm --prefix mobile run export:web
```
- **API Connectivity by Target**:
  - **Web / iOS Simulator**: Defaults to `http://localhost:8080`.
  - **Android Emulator**: Defaults to `http://10.0.2.2:8080` (host loopback alias).
  - **Physical Device (LAN) / Production**: Set `EXPO_PUBLIC_API_URL=http://<LAN_IP_OR_DOMAIN>:8080` before starting or exporting Expo.

### Seeding & Browser E2E Tests
```bash
npm install
npm run seed
npm run test:e2e
```

---

## 4. Containerized Stack (`infra/Dockerfile` & `infra/compose.yaml`)

### Container Build (`infra/Dockerfile`)
- **Multi-stage Rust build**: Uses `rust:1-bookworm` to compile `hastag-api` (`--release --bin hastag-api`) with dependency layer caching, then copies only the compiled binary into `debian:bookworm-slim`.
- **Non-root execution**: Runs as system user/group `hastag:hastag` (`UID 10001` / `GID 10001`).
- **Healthcheck**: Probes `http://127.0.0.1:8080/health`.

### Docker Compose (`infra/compose.yaml`)
- **Database**: `pgvector/pgvector:pg17` with persistent `pgdata` volume and `pg_isready` health check.
- **API**: Builds from context `..` with `dockerfile: infra/Dockerfile`.
- **Invocation**:
  ```bash
  POSTGRES_PASSWORD=change-me-local \
  AI_API_KEY=sk-... \
  docker compose -f infra/compose.yaml up --build
  ```
  *(For local container testing without external OpenAI credentials, pass `DEMO_MODE=true` along with `POSTGRES_PASSWORD`.)*

---

## 5. Production Topology, Scaling & Migrations

### Horizontal API Replicas & Connection Pooling
- **Stateless API Replicas**: `hastag-api` stores all state (users, sessions, profiles, `profile_vectors`, interests, notifications, messages, blocks) in PostgreSQL. Run **2+ horizontal API replicas** behind a load balancer for high availability.
- **Database Pool Budget (`16` connections per replica)**:
  - Each `hastag-api` instance configures a bounded SeaORM connection pool of **16 maximum connections** (with 128 max in-flight HTTP requests and 45s request timeouts; auth concurrency is capped at 4).
  - Size PostgreSQL `max_connections` (or PgBouncer transaction pooler) according to:
    $$\text{Total App Connections} = \text{Replica Count} \times 16 + \text{Admin/Migration Headroom (20)}$$
  - For example, 4 API replicas require at least $4 \times 16 + 20 = 84$ available PostgreSQL connections. When scaling beyond 8–10 replicas, place PgBouncer in front of PostgreSQL.
- **Chat scale topology**: `docker compose -f infra/compose.yaml -f infra/compose.scale.yaml up --build --wait`
  starts two `APP_ROLE=api` nodes behind an Nginx WebSocket/HTTP load balancer plus one
  `APP_ROLE=all` worker. Sticky sessions are not required because PostgreSQL is authoritative
  and Redis carries private events across replicas.
- **File descriptors**: set host/container `nofile` to at least 65,536 before a 10k-socket run.
  Each API also enforces `WS_MAX_CONNECTIONS` (default 12,000) and
  `WS_MAX_SOCKETS_PER_USER` (default 5).

### Database Migrations & Startup Coordination
- On startup, `hastag-api` automatically executes idempotent schema bootstrap (`CREATE TABLE IF NOT EXISTS ...`) and, on PostgreSQL, enables `CREATE EXTENSION IF NOT EXISTS vector`, creates `profile_vectors (profile_id, embedding vector(1536))`, and builds the `profile_vectors_hnsw_cosine` HNSW cosine index (`vector_cosine_ops`).
- **Deployment Ordering Rule**: To avoid concurrent DDL lock contention across replicas during rollout, run a **single migration/bootstrap job** (or bring up 1 canary replica until `/health` reports `200 OK`) **before** starting or scaling out the remaining API replicas.
- For an existing large `records` table, create `records_kind_owner_created_id` with
  `CREATE INDEX CONCURRENTLY` in a controlled production migration. Do not let replica startup
  be the first process to build this index.

### Ingress, TLS & Rate Limiting
- **TLS Termination**: Terminate HTTPS (TLS 1.2/1.3) at the edge ingress controller, reverse proxy (Nginx, Envoy, Cloudflare), or cloud ALB in front of `hastag-api`.
- **CORS**: Set `CORS_ORIGINS` to the exact production web origin(s) (e.g., `https://app.example.com`).
- **Rate Limiting**: Enforce edge rate limits per IP and per bearer token in addition to the backend's 32 KiB body limit and 128 concurrency cap:
  - `/v1/auth/register` & `/v1/auth/login`: Strict burst/sustained rate limit (e.g., 5–10 req/min per IP) to mitigate credential stuffing and Argon2 CPU exhaustion.
  - `/v1/matches`: Rate-limit per user (e.g., 10–20 req/min) to bound upstream embedding/LLM spend and `pgvector` query load.

---

## 6. Backups & Observability

### PostgreSQL Backups
- **Automated Snapshots & PITR**: Enable daily automated volume snapshots and continuous WAL archiving (Point-in-Time Recovery) on the managed PostgreSQL 17 (`pgvector`) instance.
- **Logical Dumps**: For pre-deployment checkpoints, run `pg_dump --format=custom --dbname="$DATABASE_URL" -f hastag_$(date +%Y%m%d_%H%M%S).dump`.
- **Restore Verification**: Regularly test restoring snapshots into an isolated staging instance and verify `profile_vectors` HNSW index integrity.

### Observability
- **Structured Logging**: `hastag-api` uses `tracing` + `tracing-subscriber` (`env-filter` controlled via `RUST_LOG`) and `tower_http::trace::TraceLayer`. Collect stdout/stderr logs centrally. Redact `Authorization` headers and never log request bodies containing passwords or private profile fields (`status`, `birth_chart`).
- **Health Checks & Metrics**:
  - Poll `GET /health` from load balancers and uptime monitors.
  - Track HTTP latency percentiles (`p50`, `p95`, `p99`), HTTP `5xx` / `429` / `503` load-shed rates, PostgreSQL connection saturation, and upstream OpenAI API latency/error rates.

---

## 7. Load Verification (`infra/load.js`)

A baseline [k6](https://k6.io/) script is provided at `infra/load.js`. It uses modest defaults (`VUS=1`, `DURATION=10s`) to verify `/health` and optionally authenticated `/v1/matches` search without making unmeasured capacity claims.

### Running the Smoke / Load Script
```bash
# 1. Health endpoint only
k6 run infra/load.js

# 2. Health + authenticated match search
BASE_URL=http://127.0.0.1:8080 \
TOKEN="<bearer-token>" \
VUS=5 \
DURATION=30s \
k6 run infra/load.js
```

> **Note on Capacity Claims**: Production PostgreSQL `pgvector` HNSW retrieval is implemented in code, but capacity and latency claims under production concurrency require executing `infra/load.js` against a live PostgreSQL + `pgvector` environment populated with representative vector volume.

For chat, seed accepted pairs and run the dedicated WebSocket scenario on a host that can
open 10,000 file descriptors (do not run the load generator on the API host):

```bash
PAIRS=5000 API_URL=http://staging.example node scripts/seed-chat-load.mjs
VUS=10000 API_URL=http://staging.example k6 run infra/load-chat.js
```

The enforced gates are delivery p95 below 500 ms, history p95 below 200 ms, and WebSocket
errors below 1%. Treat these as release gates measured on representative infrastructure, not
as claims from a laptop run.

---

## 8. Native Mobile Builds & External Release Gates

Before production launch, the following external gates and credentials must be provisioned and validated:

1. **Production PostgreSQL `pgvector` Runtime & Load Validation**:
   - Execute end-to-end and `k6` load tests (`infra/load.js`) against a live `pgvector/pgvector:pg17` deployment with production-scale embeddings to establish measured `p95`/`p99` latency and throughput baselines.
2. **Native Store Build Credentials**:
   - **iOS**: Apple Developer account, App Store Connect app record, provisioning profiles, signing certificates, and EAS Build / Xcode Cloud configuration.
   - **Android**: Google Play Console account, upload keystore, and EAS Build / Gradle release signing configuration.
   - **Device/Simulator Sign-off**: Run interactive verification on iOS Simulator, Android Emulator (`10.0.2.2`), and physical devices via `EXPO_PUBLIC_API_URL`.
3. **Real-Time Delivery & Push Notification Infrastructure**:
   - Current notifications are durable in PostgreSQL and polled by the client every 10 seconds.
   - Native background push notifications require configuring APNs keys (iOS), FCM credentials (Android), device push token registration endpoints, and/or WebSocket/SSE live streaming.
