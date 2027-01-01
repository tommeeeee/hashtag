# hastag#

Prompt-based, mutual-consent matching built with Expo React Native and Rust. One native UI targets Android/iOS and runs on web for Playwright. This repository is a runnable MVP with production-oriented seams; see release gates below.

## Run locally

Requirements: Node.js 20.19+ (tested with 24), npm, Rust/Cargo. Run commands from this folder.

```sh
npm install
npm --prefix mobile install
# Terminal 1 (explicit deterministic AI demo; SQLite persists locally)
DEMO_MODE=true cargo run --manifest-path backend/Cargo.toml
# Terminal 2
npm --prefix mobile run web
# Optional: generate 12 fictional adult accounts, passwords in fixtures/users.json
npm run seed
```

Open http://localhost:8081. Register with a password of at least 10 characters, complete all profile fields, then describe a match. In another browser context register a second adult: receive interest under Connections, accept, then chat. Birth chart notes are optional text. Financial status, date of birth and birth chart are excluded from public candidates and provider embedding context.

Native: `npm --prefix mobile run ios` or `npm --prefix mobile run android` with a simulator/Expo Go. Android emulator defaults to API `http://10.0.2.2:8080`; iOS uses localhost. Physical devices require `EXPO_PUBLIC_API_URL=http://YOUR_LAN_IP:8080` and API `BIND_ADDR=0.0.0.0:8080`. Use HTTPS for deployed builds. No native device or App Store/Play Store release has been validated here.

## Clean Architecture

```text
backend/src/
  domain/              # entities, persona scoring/validation, safe projection, errors (no I/O)
  application/
    ports.rs           # Repository / Matcher / Otp / Cache / RateLimiter / EventBus contracts
    services/          # service layer: Services container + shared primitives + persona contracts
    usecases/          # use-case layer: auth, profile, matching, persona, social, notifications
    query_planner.rs   # deterministic, LLM-free criteria fallback
  infrastructure/      # SeaORM/SQLite/PostgreSQL+pgvector, Redis, Argon2, AI providers
  presentation/http/   # handler layer (handlers/*), middleware, error mapping, router
  composition.rs       # the only place wiring concrete adapters + outbox relay
```

Domain and application have no dependency on Axum, SeaORM, reqwest or concrete adapters. HTTP handlers only authenticate, enforce quotas and call use cases; use cases depend on ports that infrastructure implements. Repository interfaces isolate persistence. Production matching uses PostgreSQL/pgvector HNSW; demo SQLite uses cached deterministic embeddings and bounded cosine retrieval (up to 500 candidates), with no silent production fallback. The record-oriented ORM schema is an MVP tradeoff; stronger typed repositories and normalized tables are recommended as product scope grows.

## Provider mode

The API loads `.env` from its working directory or parents without overriding exported variables; copy `.env.example` into your environment or use container environment configuration. `DEMO_MODE=false` requires PostgreSQL, the pgvector extension, embedding and agent credentials. Profile creation indexes embeddings; queries retrieve candidates and an OpenAI-compatible agent produces constrained explanations. API keys remain on the backend. Supported provider settings are documented in `.env.example` and [operations](docs/OPERATIONS.md). Provider model availability must be verified for your account.

## Verify

```sh
cargo fmt --manifest-path backend/Cargo.toml -- --check
cargo test --manifest-path backend/Cargo.toml
npm --prefix mobile run typecheck
npm --prefix mobile run export:web
npx playwright install chromium
npm run test:e2e
```

## Docker-first baseline

Prerequisites: Docker Engine or Docker Desktop with Compose v2 and at least 8 GB of available memory.
The Docker baseline runs Cargo and frontend checks sequentially, then starts the API in deterministic demo
mode for a health smoke. It deliberately leaves all paid AI credentials empty.

```sh
npm run test:docker-baseline
# equivalent:
bash scripts/docker-baseline.sh
```

The runner maps the repository into containers and uses project-scoped named volumes for Cargo and npm caches.
Each run gets a unique Compose project and removes only its containers, network and cache volumes at exit.
It executes:

```sh
PROJECT="hashtag-baseline-manual-$(date +%s)-$$"
docker compose -p "$PROJECT" -f infra/compose.baseline.yaml run --rm rust-baseline
docker compose -p "$PROJECT" -f infra/compose.baseline.yaml run --rm js-baseline
docker compose -p "$PROJECT" -f infra/compose.baseline.yaml up -d --build --wait api-sqlite
API_ADDRESS="$(docker compose -p "$PROJECT" -f infra/compose.baseline.yaml port api-sqlite 8080)"
curl --fail --silent --show-error "http://${API_ADDRESS}/health"
docker compose -p "$PROJECT" -f infra/compose.baseline.yaml down --volumes --remove-orphans
```

The Rust and JavaScript/Expo services are SQLite/local checks unless a PostgreSQL or pgvector service is
explicitly configured. To inspect the existing pgvector database stack, use:

```sh
docker compose -f infra/compose.yaml up -d db
docker compose -f infra/compose.yaml ps db
```

This only starts and verifies PostgreSQL with pgvector. It does not claim pgvector retrieval tests passed,
and no member data or paid LLM provider is used by the baseline runner.

Playwright starts an isolated API on 8089 and Expo on 8081. Stop your development web server before running it. Tests cover two real browser contexts, signup/profile/search, interest notifications, recipient acceptance, two-way private messages and blocking. Rust tests cover age/required fields, candidate privacy, auth/authorization, concurrent acceptance and rejection. Synthetic fixtures support 1–1000 users: `SEED_COUNT=100 node scripts/seed.mjs`.

## 1,000-persona staging check

Exercises the real two-prompt pipeline end to end. PostgreSQL is required: the SQLite demo intentionally caps retrieval at 500 candidates.

```sh
docker compose -f infra/compose.yaml up -d db vector-db redis
DEMO_MODE=true \
DATABASE_URL=postgres://hastag:hastag_dev_pass@127.0.0.1:5432/hastag \
VECTOR_DATABASE_URL=postgres://hastag_vec:hastag_vec_pass@127.0.0.1:5433/hastag_vectors \
REDIS_URL=redis://127.0.0.1:6379 \
cargo run --manifest-path backend/Cargo.toml
```

In another terminal:

```sh
npm run seed:personas     # 1000 self + partner prompts → extract → confirm
npm run verify:personas   # hard filters, reciprocity, traps, hero ranking, blocking
```

Each synthetic user is a natural-language self description plus a partner description. The manifest at `fixtures/personas-1000.json` stores the API-assigned id and the ground truth extracted from each prompt. Seeding is idempotent/resumable with `PERSONA_COUNT=1000 node scripts/persona-1000.mjs --resume`. Never load these fixtures into production.

Web E2E against the already-seeded stack:

```sh
docker build -f infra/Dockerfile.frontend \
  --build-arg EXPO_PUBLIC_API_URL=http://127.0.0.1:8080 -t hastag-frontend:local .
docker run -d --rm -p 127.0.0.1:8081:8081 --name hastag-frontend-local hastag-frontend:local
npm run test:e2e:personas
```

The verifier creates a female viewer in Thailand seeking a male, 24–38, non-smoking partner, then asserts every returned candidate satisfies both sides' hard constraints, that the known hero (`Hastag0001`) ranks at ≥70%, that five deliberately incompatible traps never appear, and that blocking removes a candidate from the next response.

## Delivery and release gates

The [plan](docs/PLAN.md) assigns ten exclusive work areas: nine Codex agents and Antigravity for operations. Runtime permits three Codex child agents concurrently, so work ran in waves. Coordinator reviewed integration and transactional notification delivery.

Notifications and chat currently use 10-second polling while Connections is open. Native push, WebSocket delivery, media/image birth-chart upload, account recovery, moderation/reporting, session revocation/logout endpoint, deletion/export flows and distributed rate limiting are remaining product work. Logout clears the current in-memory client token; existing tokens expire server-side. Performance, PostgreSQL query plans and native device behavior require release validation. Container configuration is a deployment starting point; production readiness is not established by architecture alone.

See [validation evidence](docs/VALIDATION.md) and [operations](docs/OPERATIONS.md) for current results and limitations.

Implementation references: [Expo setup](https://docs.expo.dev/router/installation/), [SeaORM migrations](https://www.sea-ql.org/SeaORM/docs/migration/setting-up-migration/), [embedding API](https://developers.openai.com/api/reference/resources/embeddings/methods/create).

## Profile photos

Profile supports up to five photos, direct bucket upload, retry, deletion, main-photo ordering,
and candidate photo galleries on Discover and Persona Matches. See [R2 setup](docs/MEDIA.md).
