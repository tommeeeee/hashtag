# Validation — 5 November 2026 (Asia/Bangkok)

## Passed

| Check | Evidence |
| --- | --- |
| Rust compile and formatting | `cargo check --offline`; `cargo fmt -- --check` |
| Rust behavior | `cargo test --offline`: 7 module tests + 3 API integration tests |
| Rust lint | `cargo clippy --offline --all-targets -- -D warnings` |
| Native source types | `npm --prefix mobile run typecheck` |
| Web artifact build | `npm --prefix mobile run export:web`, Metro export successful |
| Browser E2E | `npm run test:e2e`: 2 tests passed, 1.1 min, Chromium |
| Real PostgreSQL + pgvector | Local Docker PostgreSQL17; automatic schema/index migration; 12 users seeded through real HTTP API; `scripts/verify-postgres.mjs` returned Arun/Niran for male+Thailand search; self exclusion and private field projection checked |
| Container configuration | `POSTGRES_PASSWORD=local_validation_only docker compose -f infra/compose.yaml config --quiet` |
| Synthetic fixture generator | 1–1000 deterministic users, unique emails, all adults; live seed of 12 accounts passed |
| k6 health smoke | 1 VU / 3 seconds, 6 requests, zero failures |
| k6 authenticated search smoke | 5 VUs / 5 seconds, 100 requests total (50 health + 50 search), 150 checks passed; match p95 168.73 ms; zero request failures |

The PostgreSQL and k6 runs used deterministic demo embeddings, a debug Rust build, twelve synthetic profiles, and local Docker. They validate integration and the load script. They do **not** establish viral-scale capacity or real-provider latency. PostgreSQL HNSW query-plan/recall analysis on a large dataset remains necessary.

## Coverage and review

Rust integration tests exercise registration/login, exact adult boundary/invalid dates and required fields, private candidate projection, self/gender/country exclusion, recipient-only acceptance, concurrent acceptance (one winner), idempotent interest notification, third-party and pre-consent chat denial, two-way chat, rejection and blocking.

Playwright runs two isolated browser contexts through UI account creation and profile completion, matching prompt, interest, recipient notification, acceptance, two-way chat and block. A 390 px viewport check verifies no horizontal overflow. Screenshots were visually inspected:

- `e2e/artifacts/mobile-welcome.png`
- `e2e/artifacts/mutual-chat.png`

Nine Codex agents implemented independent areas, with Antigravity CLI as Agent10 for infrastructure/operations. Concurrency limits required waves. Coordinator reviewed all work and corrected provider empty-variable fallback, transactional interest+notification writes, participant lookup indexes, live PostgreSQL retrieval wiring, migration comment parsing, safe sender summaries, Docker build context exclusions, configuration defaults and operational documentation.

Clean Architecture review: domain/application have no references to Axum, SeaORM, reqwest or concrete infrastructure. Domain owns profile/adult rules and candidate projection; application uses Repository, Matcher and Passwords ports. HTTP controllers map requests/errors; composition wires adapters.

## Not validated / remaining release work

- Physical Android/iOS devices, native simulator builds and store submission/signing.
- Paid provider calls with real credentials (OpenAI-compatible adapter exists; local validation used explicit demo mode).
- Full Docker API image build, managed deployment, cloud autoscaling and failover.
- Large-profile retrieval recall/query plans, sustained/soak/burst load and distributed throttling.
- Cursor pagination for long message histories, interests and notification lists; these currently return the collection and require bounded pages before a high-volume production launch.
- Native push notifications, background delivery and WebSocket chat; current social UI polls every 10 seconds while open.
- Production moderation/reporting, deletion/export, password recovery, session revocation and block/send race hardening.
- Profile/vector publication uses sequential writes; a transactional profile+vector update or versioned durable indexing outbox is required for production resilience against intermediate failures.

## Reproduce isolated PostgreSQL smoke

Start a disposable PostgreSQL17 instance with pgvector, then:

```sh
DEMO_MODE=true DATABASE_URL=postgres://USER:PASSWORD@127.0.0.1:PORT/DB BIND_ADDR=127.0.0.1:8092 cargo run --manifest-path backend/Cargo.toml
BASE_URL=http://127.0.0.1:8092 node scripts/seed.mjs
BASE_URL=http://127.0.0.1:8092 node scripts/verify-postgres.mjs
BASE_URL=http://127.0.0.1:8092 node scripts/load-smoke.mjs
```

Only run `load-smoke.mjs` against seeded disposable environments: it authenticates using public fixture credentials. It passes the token to k6 through the child process environment and never prints it.
