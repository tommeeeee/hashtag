# hashtag# — Runtime Architecture & Sequence Diagrams

> Purpose: end-to-end runtime flow of the hastag# backend, for cross-agent review.
> Every diagram is grounded in source; see the [file:line evidence](#fileline-evidence) table to verify each step.
> Stack: Rust (axum + sea-orm + tokio + tract-onnx) · PostgreSQL 17 + pgvector · React Native (Expo) · Gemini (extract/chat/embeddings) · Cloudflare R2 · Kafka + Redis (outbox fanout).

## 1. Layered architecture

```
presentation/http   router + middleware (request_id, load_shed, auth, per-user rate limit) + handlers
        │           handlers only parse input, authenticate, enforce quota, delegate — NO business rules
        ▼
application/usecases orchestration (auth, media, persona, matching)
        │
        ├── domain            pure business rules: persona validation, scoring, visual_profile (ONNX), semantic matcher
        └── infrastructure    adapters: Gemini provider, pgvector store, R2/S3, media worker, hybrid_rag, outbox, realtime
```

Composition root: `backend/src/composition/mod.rs` wires `Services` and spawns background workers (media pool, outbox relay, expired-records reaper). Entry: `backend/src/main.rs` → `app(store)`.

### Participant glossary

| Participant | Role | Source |
|---|---|---|
| Mobile (Expo) | React Native client; calls API, PUTs bytes directly to R2, opens WebSocket | `mobile/src/lib/media.ts` |
| Axum API | Router + middleware: `request_id`, `load_shed` (semaphore + 90s timeout), `authenticate_token`, `enforce_user_rate_limit` | `presentation/http/mod.rs`, `middleware.rs` |
| Auth usecase | register/login/OTP → session token (SHA256 hash stored) | `application/usecases/auth.rs`, `handlers/auth.rs` |
| Media usecase | upload intents, finalize, process_asset, visual summary | `application/usecases/media/mod.rs` |
| R2 / S3 | object storage; presigned PUT (query-string auth), variants, original deleted after publish | `infrastructure/storage/s3.rs`, `infrastructure/sigv4.rs` |
| Durable Queue + Worker | background pool (concurrency 4), lease 2 min, recoverable after restart | `infrastructure/media_worker.rs` |
| ONNX visual | FairFace (race) + MediaPipe selfie segmenter (skin tone), on `spawn_blocking` | `domain/visual_profile.rs` |
| Persona usecase | extract / confirm / search / agent_chat orchestration | `application/usecases/persona.rs` |
| Gemini Provider | `PersonaAI`: extract (two-prompt), chat_complete, embeddings (DIM 1536, L1/L2 cache) | `infrastructure/persona/ai_provider.rs` |
| Validator | `validate_persona_with_matcher` — semantic grounding (dense cosine + lexical), anti-hallucination | `domain/persona/validation.rs` |
| Semantic matcher | `SemanticMatcher` / `HybridMatcher` / `LexicalMatcher` / `text_key` | `domain/persona/semantic.rs` |
| pgvector Index | `persona_profiles` dual vector (self + preference) + HNSW cosine; dual-direction ANN | `infrastructure/persona/store.rs` |
| Scoring | `score_pair_with_matcher` — hard filters + confidence gating + semantic components | `domain/persona/scoring.rs` |
| Repository | Postgres `records`: profile, session, persona_draft, block, social, outbox | `application/ports`, `infrastructure/store` |
| Outbox relay | transactional outbox → Kafka topics + Redis pub/sub | `composition/outbox.rs`, `composition/messaging.rs` |
| Realtime hub | exact per-user WebSocket routing (no wildcard broadcast) | `presentation/http/realtime_hub.rs` |

## 2. Overview — full lifecycle

```mermaid
sequenceDiagram
    autonumber
    actor U as User
    participant M as Mobile Expo
    participant API as Axum API
    participant W as Worker + ONNX
    participant AI as Gemini Provider
    participant IDX as pgvector Index
    participant SC as Scoring

    U->>M: sign up + self story and partner spec
    M->>API: POST /v1/auth/register or login
    API-->>M: session token
    M->>API: PUT /v1/profile
    M->>API: POST /v1/profile/photos (upload intent)
    API-->>M: presigned PUT URL
    M->>W: PUT bytes to R2 then finalize into queue
    W->>W: render variants + FairFace race + MediaPipe skin
    W-->>API: persist visual_profile onto profile
    M->>API: POST /v2/persona/extract (two prompts)
    API->>AI: extract + grounding embeddings
    AI-->>API: persona draft (validated)
    API-->>M: draft_id
    M->>API: POST /v2/persona/confirm
    API->>AI: embed self + preference
    API->>IDX: publish dual vectors (HNSW)
    M->>API: POST /v2/matches (search prompt)
    API->>AI: extract prefs + embed query
    API->>IDX: dual ANN forward + reverse
    IDX-->>API: candidate pool
    API->>SC: hard filters + semantic + confidence gate
    SC-->>API: score + tier
    API-->>M: ranked matches (primary / also_like)
    U->>M: refine spec with Hashtag agent
    M->>API: POST /v2/agent/chat
    API->>AI: chat_complete
    AI-->>API: reply + updated_partner_prompt + show_people
    API-->>M: message + people cards
```

## 3. Photo upload + ONNX visual pipeline (async)

Key invariants:
- R2 presigned PUT authenticates via the **query string** (`host;x-amz-content-sha256` = `UNSIGNED-PAYLOAD`). The client must echo `x-amz-content-sha256` but must **NOT** send an `Authorization: Bearer` header (it conflicts with the signature → R2 400). Bearer is only for the local `/v1/media-sandbox/` path.
- `finalize` is idempotent; it verifies real bytes (`head_object`) and sniffs the format before queuing.
- ONNX inference is CPU-bound → runs on `spawn_blocking`, off the async runtime.
- The **original is deleted** after variants exist (GPS/EXIF privacy). Per-photo analyses are cached on the profile so the aggregate can be recomputed without re-downloading originals.

```mermaid
sequenceDiagram
    autonumber
    participant M as Mobile
    participant API as Media handler
    participant MD as Media usecase
    participant R2 as R2 S3
    participant Q as Durable Queue
    participant W as Worker bg
    participant ONX as ONNX visual
    participant DB as Repository

    M->>API: POST /v1/profile/photos {files}
    API->>API: authenticate_token + rate limit 15/60s
    API->>MD: create_upload_intents
    MD->>R2: presign PUT (UNSIGNED-PAYLOAD)
    MD->>DB: insert asset (Pending)
    MD-->>M: uploads url headers asset_id
    M->>R2: PUT bytes (query auth, NO bearer)
    M->>API: POST /v1/profile/photos/{id}/finalize
    API->>MD: finalize_upload
    MD->>R2: head_object + get_prefix (sniff format)
    MD->>DB: mark_processing
    MD->>Q: enqueue_processing (Notify)
    MD-->>M: asset (Processing)
    Note over W: background loop, concurrency 4
    Q-->>W: claim_processing (lease 2 min)
    W->>MD: process_asset
    MD->>R2: get_object (original)
    MD->>MD: transform.render into variants
    MD->>R2: put_object (each variant)
    MD->>DB: mark_ready
    MD->>ONX: spawn_blocking analyze_photo (FairFace + MediaPipe)
    ONX-->>MD: race + skin_tone + confidence
    MD->>DB: persist visual_photo_analyses[photo_id]
    MD->>MD: refresh_profile_visual_summary (avg up to 5 photos)
    MD->>DB: persist visual_profile
    MD->>R2: delete_object (original — GPS/EXIF)
    loop poll until analysis appears
        M->>API: GET /v1/profile
        API-->>M: visual_photo_analyses + visual_profile
    end
```

## 4. Persona two-prompt + semantic grounding (no hardcode)

Key invariants:
- The extractor emits **canonical English trait values** against **verbatim source-language evidence** (e.g. value `baking` vs evidence `ชอบทำขนม`). Grounding this cross-language gap requires dense multilingual embeddings — a fixed synonym/alias table cannot cover open vocabulary.
- `grounding_matcher` embeds every trait/criterion/attribute value+evidence and builds a `HybridMatcher` (dense cosine fused with lexical overlap). Validation accepts at **0.5**; evidence **ownership** is enforced first, so fabricated quotes are still rejected (anti-hallucination preserved).
- `confirm` computes **two** embeddings (self + preference) and publishes both into pgvector with HNSW cosine indexes.

```mermaid
sequenceDiagram
    autonumber
    participant M as Mobile
    participant API as Persona handler
    participant PU as Persona usecase
    participant AI as Gemini Provider
    participant V as Validator grounding
    participant DB as Repository
    participant IDX as pgvector Index

    M->>API: POST /v2/persona/extract {self_prompt, partner_prompt}
    API->>API: user() + rate limit 10/60s
    API->>PU: extract
    PU->>AI: extract(self, partner)
    AI->>AI: Gemini builds persona + verbatim evidence
    AI->>AI: grounding_matcher embed values+evidence
    AI->>V: validate_persona_with_matcher (HybridMatcher)
    V-->>AI: ok / sanitize partner evidence
    AI-->>PU: persona
    PU->>AI: grounding_matcher(persona)
    PU->>V: validate_persona_with_matcher
    V-->>PU: ok (cross-language grounded >= 0.5)
    PU->>DB: store persona_draft (owner, expires_at)
    PU-->>M: draft_id + persona
    M->>API: POST /v2/persona/confirm {draft_id, accept_observations}
    API->>PU: confirm
    PU->>DB: get persona_draft + ownership check
    PU->>AI: embeddings([self_text, pref_text])
    AI-->>PU: 2 vectors (DIM 1536)
    PU->>IDX: publish(uid, record, self_vec, pref_vec)
    IDX->>IDX: INSERT persona_profiles + HNSW cosine
    IDX-->>PU: ok
    PU-->>M: saved:true + persona
```

## 5. Search / reciprocal matching (dual ANN)

Key invariants:
- **Dual-direction ANN**: `forward` = candidates whose `self_embedding` is nearest the viewer's `preference_embedding` (who matches my desires); `reverse` = candidates whose `preference_embedding` is nearest the viewer's `self_embedding` (who desires someone like me). Pool = forward ∪ reverse.
- Blocks, embedding-model version, and already-seen `exclude` are filtered **before** each ANN `LIMIT 150`, so the limit is not wasted on ineligible candidates.
- Visual archetypes/skin live on the **profile** record (written by ONNX), backfilled into the candidate persona at search time.
- Scoring runs on `spawn_blocking`: hard filters (gender/age/location/dealbreaker) → confidence gating (real `race_conf`, `skin_conf`) → semantic components (cosine + lexical). Exclusions are counted by `PairExclusion` variant.
- Final score blends forward/reverse (0.75/0.25 when reciprocal evidence exists) → tier `primary` / `also_like` / `below_threshold`. Identity-only users stay searchable but are marked `one_sided` (reciprocal fit unknown).

```mermaid
sequenceDiagram
    autonumber
    participant M as Mobile
    participant PU as Persona usecase
    participant AI as Gemini Provider
    participant V as Validator
    participant IDX as pgvector Index
    participant DB as Repository
    participant SC as Scoring blocking

    M->>PU: POST /v2/matches {prompt, exclude}
    PU->>IDX: get(uid) -> viewer persona
    alt has search prompt
        PU->>AI: extract(self_prompt, prompt) -> new prefs
        PU->>AI: grounding_matcher
        PU->>V: validate (on fail relax criteria to evidence)
        PU->>AI: embeddings([pref_text]) -> query_vector
    end
    PU->>IDX: retrieve(uid, query_vector, exclude)
    Note over IDX: filter block + model + exclude BEFORE ANN limit
    IDX->>IDX: forward self_embedding vs viewer.pref (LIMIT 150)
    IDX->>IDX: reverse pref_embedding vs viewer.self (LIMIT 150)
    IDX-->>PU: pool = forward union reverse
    PU->>DB: blocked_peers + get_many(profile)
    PU->>PU: backfill visuals (archetypes, skin_tone, confidence)
    PU->>AI: batch embed all specs -> HybridMatcher 0.9
    PU->>SC: spawn_blocking score each candidate
    loop each candidate
        SC->>SC: score_pair_with_matcher
        SC->>SC: hard filters gender age location dealbreaker
        SC->>SC: confidence gate race_conf skin_conf
        SC->>SC: semantic components cosine + lexical
        SC-->>PU: PairScore / PairExclusion
    end
    PU->>PU: blend forward/reverse -> tier primary also_like
    PU->>PU: build_match_explanation + shared_attributes
    PU-->>M: ranked matches + exclusion counts
```

## 6. Agent chat + social + realtime (event-driven)

Key invariants:
- `agent_chat` returns strict JSON `{reply, updated_partner_prompt, show_people}` (one strict retry on a formatting miss). A spec edit triggers `publish_partner_prompt` (re-extract + validate + re-embed + publish); `show_people` attaches a fresh match set without touching the spec.
- Social writes (interest/message) persist the record **and** an outbox event in the **same transaction** (transactional outbox → no lost events).
- The relay claims events with `SKIP LOCKED` (concurrent replicas never duplicate), publishes to Kafka topics + Redis fanout, then marks processed.
- Realtime hub routes **exactly per user** — generic topics / wildcard broadcasts never reach private sockets.

```mermaid
sequenceDiagram
    autonumber
    participant M as Mobile
    participant API as Axum API
    participant PU as Persona usecase
    participant AI as Gemini Provider
    participant IDX as pgvector Index
    participant DB as Repo + outbox
    participant OB as Outbox relay bg
    participant K as Kafka + Redis
    participant H as Realtime hub
    participant WS as WebSocket

    M->>API: POST /v2/agent/chat {message, history}
    API->>PU: agent_chat
    PU->>AI: chat_complete (best-friend system prompt)
    AI-->>PU: JSON reply / updated_prompt / show_people
    alt spec edited
        PU->>AI: extract + grounding_matcher
        PU->>IDX: publish_partner_prompt re-embed + publish
    end
    alt show_people true
        PU->>PU: search attach people cards
    end
    PU-->>M: reply + people cards
    M->>API: POST /v1/interests or messages
    API->>DB: write record + outbox event (one transaction)
    API-->>M: ok
    Note over OB: background relay loop
    OB->>DB: claim_unprocessed_outbox_events SKIP LOCKED
    OB->>K: publish per topic + Redis fanout
    OB->>DB: mark_outbox_event_processed
    K-->>H: dispatch_realtime_event(target user)
    H->>WS: deliver to that user's socket (exact)
    WS-->>M: notification / message realtime
```

## 7. File:line evidence

Verify each flow against source (paths relative to repo root):

| Flow | Step | Source |
|---|---|---|
| Entry | server bootstrap, prod requires Postgres, no demo in prod | `backend/src/main.rs:8-32` |
| Routing | all endpoint groups + middleware stack | `backend/src/presentation/http/mod.rs:45-181` |
| Middleware | request_id / load_shed / authenticate_token / rate limit | `backend/src/presentation/http/middleware.rs:26,50,131,205` |
| Auth | register / login / otp_request / otp_verify + session token | `backend/src/presentation/http/handlers/auth.rs:15,25,87,223,465-478` |
| Media | intents / finalize handlers + sandbox bearer-only path | `backend/src/presentation/http/handlers/media.rs:41,72,99` |
| Media | create_upload_intents / finalize_upload / process_asset | `backend/src/application/usecases/media/mod.rs:92,184,257` |
| Media | ONNX on spawn_blocking + persist + aggregate + delete original | `backend/src/application/usecases/media/mod.rs:339-373,379,415` |
| Worker | durable queue, concurrency, lease, claim loop | `backend/src/infrastructure/media_worker.rs:20-88` |
| ONNX | FairFace race + MediaPipe skin tone | `backend/src/domain/visual_profile.rs` (`analyze_photo_with_onnx_or_fallback`) |
| Storage | presign PUT signs host;x-amz-content-sha256=UNSIGNED-PAYLOAD | `backend/src/infrastructure/storage/s3.rs`, `backend/src/infrastructure/sigv4.rs` |
| Persona | extract / confirm / search / publish_partner_prompt / agent_chat | `backend/src/application/usecases/persona.rs:57,126,215,841,975` |
| Grounding | grounding_matcher provided method (embed values+evidence) | `backend/src/application/services/persona.rs` (`PersonaAI::grounding_matcher`) |
| Validation | value_supported (matcher, threshold 0.5) / validate_persona_with_matcher | `backend/src/domain/persona/validation.rs:232-273,340` |
| Semantic | SemanticMatcher / HybridMatcher / LexicalMatcher / text_key | `backend/src/domain/persona/semantic.rs` |
| Provider | extract repair block + embeddings (L1/L2 cache, DIM 1536) | `backend/src/infrastructure/persona/ai_provider.rs:800-860,877` |
| Index | publish dual vectors + HNSW cosine indexes | `backend/src/infrastructure/persona/store.rs:30-34,57-76` |
| Index | retrieve dual-direction ANN SQL (forward/reverse, filter before limit) | `backend/src/infrastructure/persona/store.rs:177-228` |
| Scoring | score_pair_with_matcher / PairExclusion / hard filters / confidence gate | `backend/src/domain/persona/scoring.rs:269,562-844,906` |
| Search | backfill visuals + batch embed HybridMatcher 0.9 + spawn_blocking scoring | `backend/src/application/usecases/persona.rs:294-503` |
| Outbox | claim SKIP LOCKED / relay loop / spawn | `backend/src/composition/outbox.rs:128,327,473` |
| Realtime | register / dispatch per-user WebSocket routing | `backend/src/presentation/http/realtime_hub.rs:29,82` |

## 8. Review notes / known constraints

- **No hardcoded matching**: spec synonymy is resolved by LLM + dense embeddings (HybridMatcher), never a fixed alias table. Remaining structural canonicalization (`normalize_value`, `ontology_path`, `scalar_supported` gender/country enum) is finite identity mapping, flagged as follow-up.
- **Visual matching limits**: FairFace has no dedicated Thai class; Thai faces fall between East Asian / Southeast Asian with low top-1 confidence (~0.2–0.3). Race/skin are **soft hints**, confidence-gated, text-dominant fusion. Skin tone = mean luminance over MediaPipe skin pixels (fair >= 145, warm_tan >= 110, deep_tan < 110).
- **Pro paywall**: the ฿199 Pro modal is mock-only; no real payment provider is wired.
- **Production guard**: seed scripts refuse the production-named API without `ALLOW_PRODUCTION=true`; production DB secret reads are blocked.