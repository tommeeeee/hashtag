# Codebase Architecture Survey Report (Step 0)

## 1. Observation

### 1.1 Architecture & Technology Stack
- **Backend**: Rust 2021 edition (`hastag-api`), located in `/Users/nammon/Documents/ChatGPT/New project/hastag/backend`.
  - **Frameworks & Core Crates**: `axum 0.8` (with WebSocket features), `tokio 1.x`, `sea-orm 1.1` (with `sqlx-postgres` and `sqlx-sqlite`), `tower 0.5` and `tower-http 0.6` (CORS, Trace, load shedding via Semaphore), `reqwest 0.12` (OpenAI-compatible client), `argon2 0.5`, `sha2 0.10`, `redis 1.8.1`, `rdkafka 0.39.0`.
  - **Clean Architecture Hierarchy**:
    - `backend/src/domain/`: Pure business entities and rules.
      - `persona.rs` (980 lines): Contains `Persona`, `SelfProfile`, `PartnerPreferences`, `EvidenceTrait`, `Criterion`, `wu_palmer` (Least Common Subsumer graph path similarity), `harmonic_mean` (RECON reciprocal scoring: $2ab/(a+b)$), hard criteria / dealbreakers evaluation, and `ScoreThresholds` (70.0% primary, 40.0% also-like).
      - `rag_chunks.rs` (377 lines): Multi-aspect profile decomposition (`LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`), contextual chunk builder (`format_contextual_chunk`), and `HardFilterMetadata` (target gender, min/max age, location, smoking, drinking, intent).
      - `entities.rs`: `User`, `NotificationItem`, `OutboxEvent`, `Profile`.
      - `error.rs`: `AppError`, `ErrorKind`, `DomainError`.
    - `backend/src/application/`: Ports and use cases.
      - `persona.rs` (222 lines): `extract`, `confirm`, `get`, `matches` use cases, defining `PersonaAI` and `PersonaIndex` ports.
      - `query_planner.rs`: `QueryPlanner` for natural language sub-queries and aspect weighting.
      - `ports.rs`: `Repository`, `Passwords`, `Matcher`, `EventBusPort`, `RealtimeFanoutPort`, `OtpPort`.
      - `service.rs`: Legacy auth, messaging, connections, interests, and profile services.
    - `backend/src/infrastructure/`: Concrete adapters.
      - `hybrid_rag.rs` (517 lines): `HybridRagEngine` featuring BM25 lexical scoring, dense vector cosine similarity, exact hashtag match ratio, RRF (Reciprocal Rank Fusion) across multi-aspect sub-queries, and TwoWayBreakdown reranking with max-aspect boosting.
      - `persona.rs` (829 lines): `ProviderPersonaAI` (OpenAI-compatible API client with `gpt-4.1-mini` / `text-embedding-3-small`, and deterministic demo mode) and `PersonaStore` (managing `persona_profiles` table with dual HNSW cosine indexes on `self_embedding` and `preference_embedding`).
      - `store.rs`: SeaORM database connector and record repository.
      - `adapters.rs`: Redis fanout/OTP adapters and Argon2 password hasher.
    - `backend/src/presentation/`:
      - `http.rs` (1205 lines): Axum HTTP router with load shedding, rate limiting (atomic Redis Lua script), OTP auth (`/api/auth/otp/request`, `/api/auth/otp/verify`), Persona v2 endpoints (`GET /v2/persona`, `POST /v2/persona/extract`, `POST /v2/persona/confirm`, `POST /v2/matches`), and Social endpoints (`/v1/interests`, `/v1/conversations/{id}/messages`, `/v1/blocks`, `/ws`).
    - `backend/src/composition.rs` (648 lines): Composition root and background Outbox Relay worker (`outbox_events` -> Kafka -> Redis Pub/Sub -> WebSockets).

- **Mobile / Frontend**: React Native `0.81.5` with Expo `~54.0.0`, React `19.1.0`, `react-native-web` `^0.21.0`, located in `/Users/nammon/Documents/ChatGPT/New project/hastag/mobile`.
  - **Screens & Components**:
    - `mobile/App.tsx`: OTP phone authentication flow, 3-tab segmented navigation (`Discover`, `Connections`, `Profile`), responsive layout.
    - `mobile/src/screens/PersonaScreen.tsx` (122 lines): 3-stage onboarding wizard:
      - Step 1: "About You" free-form text input (`self-prompt`, testID `self-prompt`, max 6000 chars).
      - Step 2: "Your Ideal Person" free-form text input (`partner-prompt`, testID `partner-prompt`, max 6000 chars) with 18+ adult attestation checkbox. Calls `POST /v2/persona/extract`.
      - Step 3: Review extracted facts and criteria with "hard" vs "soft" badges and evidence quotes. Calls `POST /v2/persona/confirm`.
    - `mobile/src/screens/PersonaMatchesScreen.tsx` (97 lines):
      - Displays matched candidate cards with mutual match percentage (`percentage(match.match_percent)`).
      - Bidirectional score breakdown: Forward score ("เขาตรงกับที่คุณมองหา") and reverse score ("คุณตรงกับที่เขามองหา").
      - Coverage ratio ("ข้อมูลประกอบการเทียบ X%").
      - Expandable dimensional explanation ("ดูเหตุผลรายข้อ +" -> `ComponentRow` with direction, attribute, desired, actual, status, evidence quote).
      - "You might also like" section (`also_like` cards with relaxed compatibility: score >= 40% and < 70%).
      - One-click interest button ("อยากรู้จักคนนี้ →") creating an interest for mutual consent chat.

- **Infrastructure & Services**:
  - `infra/compose.yaml`:
    - `hastag-db`: PostgreSQL 16 + pgvector, port 5432.
    - `hastag-vector-db`: Dedicated pgvector instance, port 5433.
    - `hastag-redis`: Redis 7-alpine, port 6379.
    - `hastag-kafka`: Apache Kafka 3.7.0, port 9092.
    - `hastag-backend`: Rust Axum API container, port 8080.
    - `hastag-frontend`: Expo Web container, port 8081.
  - Migrations in `backend/migrations/`:
    - `001_records.sql`: `records`, `users`, `notifications`, `outbox_events`.
    - `002_pgvector.sql`: pgvector extension, `profile_vectors`, `prompt_embeddings` with HNSW cosine indexes.
    - `003_rag_profile_chunks.sql`: `user_profile_chunks` (parent-child multi-aspect chunks with HNSW vector, GIN TSVECTOR simple FTS, and JSONB expression indexes).
    - Runtime Persona schema (in `infrastructure/persona.rs`): `persona_profiles` (storing `self_embedding vector(1536)` and `preference_embedding vector(1536)` with dual HNSW cosine indexes).

- **Research Document**:
  - `docs/research/user-provided-human-inference.txt` (120,580 bytes): Details the complete 6-layer human inference taxonomy:
    1. GUMO / UserML situational triples (Auxiliary + Predicate + Range) with `u2m:durability` tags (`seconds` to `permanent`).
    2. Explicit Facts vs Inferential Clues (USP Scene-Consistent Attributes OF vs SC, Staab et al. 2024, Inferential Clues Benchmark).
    3. Psychometrics: NEO-PI-R 30 facets (OCEAN) & HEXACO Honesty-Humility (4 facets + Altruism).
    4. Schwartz 19 Refined Values on circular motivational continuum with `attained` vs `constrained` stance.
    5. AIO 21 psychographics & Bourdieu Cultural Capital (Embodied, Objectified, Institutionalized) / Habitus & Taste (Highbrow, Omnivore, Lowbrow).
    6. Mate Selection: Ideal Standards Model (ISM 3 dimensions), 7 Dealmakers, 7 Dealbreakers, Red Flags.

- **Existing Tests & Verification**:
  - `backend/tests/two_prompt_flow.rs`: Integration tests for two-prompt extract, confirm, primary / also-like scoring, and privacy. (Passed).
  - `backend/tests/api_flow.rs`: 7 tests covering auth, OTP, messaging, blocks, and outbox relay. (Passed).
  - `backend/tests/rag_recall_benchmark.rs`: High-recall benchmark verifying Hybrid RAG recall > 90%. (Passed).
  - `e2e/two-prompt.spec.ts`: Playwright test covering two-prompt onboarding, extraction review, mutual matching, "You might also like", interest creation, acceptance, and chat.

---

## 2. Logic Chain

1. **Alignment with Requirement R1 (Two-Sided Prompt Interface & Full-Stack Application)**:
   - *Observation*: `mobile/src/screens/PersonaScreen.tsx` provides two distinct free-form text input fields for self-description (`testID="self-prompt"`) and desired partner criteria (`testID="partner-prompt"`), with no mandatory structured form fields. Candidate cards in `mobile/src/screens/PersonaMatchesScreen.tsx` render mutual match %, bidirectional breakdown (`forward_percent`, `reverse_percent`), dimensional evidence breakdown (`ComponentRow`), and "You might also like" recommendations (`also_like`).
   - *Logic*: The user-facing UI and API contracts for R1 are fundamentally established and operational.

2. **Alignment with Requirement R2 (Taxonomy-Guided Two-Sided Persona Extraction)**:
   - *Observation*: `backend/src/domain/persona.rs` and `backend/src/infrastructure/persona.rs` implement two-sided extraction that strictly isolates `self_profile` from `partner_preferences`, preventing preference ownership confusion. However, the current data structures (`SelfProfile`, `Criterion`, `EvidenceTrait`) only extract a baseline set of attributes (age, gender, country, education, occupation, mbti, pet_affinity, smoking, drinking, relationship_goal, hobby, values).
   - *Logic*: The extraction pipeline lacks the deep 6-layer human inference taxonomy specified in `ORIGINAL_REQUEST.md` and `docs/research/user-provided-human-inference.txt` (GUMO situational triples with durability tags, NEO-PI-R 30 facets, HEXACO honesty-humility, Schwartz 19 Refined Values with stance indicators, AIO 21 psychographics, Bourdieu cultural capital habitus, and ISM dealmakers/dealbreakers).

3. **Alignment with Requirement R3 (Hybrid Ontological & Vector Reciprocal Matching Engine)**:
   - *Observation*: The repository contains two distinct matching subsystems:
     - Subsystem A (`backend/src/infrastructure/hybrid_rag.rs`): A multi-aspect Hybrid RAG engine indexing `user_profile_chunks` with BM25 lexical text search, dense vector cosine similarity, exact hashtag matching, and Reciprocal Rank Fusion (RRF).
     - Subsystem B (`backend/src/domain/persona.rs` & `backend/src/infrastructure/persona.rs`): A two-prompt reciprocal engine using dual vector retrieval (`persona_profiles`) and Wu & Palmer LCS ontological distance with RECON harmonic mean scoring ($2ab/(a+b)$).
   - *Critical Directive*: The user explicitly stated: *"มันต้อง match กันด้วย RAG นะ ไม่ลืมใช่ไหมเพราะเรามี module ตัวนั้นแล้ว"*.
   - *Logic*: Currently, `/v2/matches` runs isolated vector queries directly against `persona_profiles` and does not invoke `HybridRagEngine`. To fulfill R3 and user intent, the multi-aspect Hybrid RAG engine (`hybrid_rag.rs`) must be unified directly with the 6-layer persona ontology: the 6 layers must decompose into multi-aspect chunks (`user_profile_chunks`), Hybrid RAG must execute the high-recall candidate retrieval, and the Wu & Palmer ontological distance + RECON harmonic mean must compute the final mutual scores.

4. **Alignment with Requirement R4 (Match Scoring, Explainability & Alternative Recommendations)**:
   - *Observation*: `score_pair` in `domain/persona.rs` computes overall match percentage, forward/reverse percentage, and coverage; enforces hard criteria violations (returning `None` for ineligible pairs); and categorizes candidates into primary (>= 70%) and also-like (>= 40% and < 70%).
   - *Logic*: While the scoring mechanics and tiered thresholds are implemented, the explainability components currently only surface basic hobby/trait overlap. Extending the model to explain overlapping cultural capital (Bourdieu habitus), compatible Schwartz value continuums, and psychometric facets will fully satisfy R4.

---

## 3. Caveats

1. **Dual System Disconnection**:
   - The multi-aspect Hybrid RAG system (`user_profile_chunks` + `hybrid_rag.rs`) and the Persona dual-vector system (`persona_profiles` + `persona.rs`) currently exist in parallel rather than being unified into a single coherent pipeline.
2. **Taxonomy Schema Granularity**:
   - `Persona` currently limits traits to a small hardcoded attribute list (`allowed()` in `domain/persona.rs`), which will reject inputs containing GUMO triples, NEO-PI-R facets, or Schwartz values unless updated.
3. **Hardware / Provider Mode**:
   - By default, the system runs with `DEMO_MODE=true` utilizing local SQLite and deterministic SHA-256 pseudo-embeddings. Real OpenAI provider mode (`DEMO_MODE=false`) requires PostgreSQL with `pgvector` and an active OpenAI API key (`AI_API_KEY`).

---

## 4. Conclusion

The hastag codebase possesses a solid, high-quality architectural foundation with clean domain boundaries, robust test coverage, and a functioning end-to-end two-prompt UX. However, to fully meet Requirements R1–R4 and satisfy the user's explicit directive, the team must address two primary gaps:
1. **Extend the Persona Extraction Schema & Prompt**: Upgrade the LLM extraction pipeline and domain structures across all 6 layers of the human inference taxonomy (GUMO triples, NEO-PI-R 30 facets, HEXACO honesty-humility, Schwartz 19 Refined Values, AIO / Bourdieu cultural capital, and ISM dealmakers/dealbreakers).
2. **Unify Hybrid RAG with Reciprocal Ontological Matching**: Integrate `HybridRagEngine` (`hybrid_rag.rs`) as the retrieval backbone for two-prompt persona matching, feeding candidate chunks into the Wu & Palmer LCS ontological distance calculator and the RECON harmonic mean scorer.

---

## 5. Verification Method

To independently verify the current codebase state and findings:

1. **Verify Backend Tests**:
   ```sh
   cargo test --manifest-path backend/Cargo.toml -- --test-threads=1
   ```
   *Expected*: `api_flow.rs`, `rag_recall_benchmark.rs`, and `two_prompt_flow.rs` pass.

2. **Verify Mobile TypeScript**:
   ```sh
   npm --prefix mobile run typecheck
   ```
   *Expected*: TypeScript exits cleanly with zero diagnostic errors.

3. **Inspect Key Architectural Artifacts**:
   - Two-sided persona domain: `backend/src/domain/persona.rs` (lines 8–104, 215–266, 756–818).
   - Existing Hybrid RAG module: `backend/src/infrastructure/hybrid_rag.rs` (lines 32–53, 238–380).
   - Multi-aspect profile chunks: `backend/src/domain/rag_chunks.rs` (lines 3–29, 197–250).
   - Two-prompt onboarding UI: `mobile/src/screens/PersonaScreen.tsx` (lines 65–96).
   - Candidate match cards & breakdown UI: `mobile/src/screens/PersonaMatchesScreen.tsx` (lines 27–87).
   - Research taxonomy source: `docs/research/user-provided-human-inference.txt`.
