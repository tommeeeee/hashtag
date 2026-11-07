# Project: Deep Persona Two-Sided Dating Application with Hybrid RAG & Ontological Reciprocal Matching

## Architecture
- **Clean Architecture Hierarchy (Backend in Rust / Axum)**:
  - `domain/persona.rs` & `domain/rag_chunks.rs`: Pure business entities for the 6-layer human inference taxonomy (GUMO triples with durability, NEO-PI-R 30 facets, HEXACO honesty-humility, Schwartz 19 Refined Values with attained/constrained stance, AIO 21 dimensions & Bourdieu cultural capital with 4D taste vibe vector $\mathbf{v}_c$, ISM mate selection criteria, 7 Dealmakers, 7 Dealbreakers, 6 Red Flags, Wu & Palmer LCS distance, RECON harmonic mean scoring, preference ownership isolation, and 4-aspect chunk decomposition).
  - `application/`: `persona.rs` use cases (`extract`, `confirm`, `matches`) and `query_planner.rs` multi-aspect sub-query planner.
  - `infrastructure/`:
    - `hybrid_rag.rs`: `HybridRagEngine` combining dense vector cosine similarity, BM25 lexical search, hashtag overlap, RRF across multi-aspect chunks, and RECON reciprocal harmonic mean reranking.
    - `persona.rs`: `ProviderPersonaAI` (OpenAI Structured Outputs JSON schema, system prompt, and deterministic fallback demo extractor) and `PersonaStore` (managing `persona_profiles` and in-memory cosine fallback ranking).
  - `presentation/http.rs`: Axum HTTP gateway exposing `/v2/persona/extract`, `/v2/persona/confirm`, `/v2/matches` with 6-layer transparent dimensional breakdowns and "You might also like" recommendations.
- **Frontend / Mobile (React Native / Expo Web)**:
  - `mobile/src/screens/PersonaScreen.tsx`: Two-sided prompt UX accepting free-form self-description and partner criteria, draft review with 6-layer badges, and confirmation.
  - `mobile/src/screens/PersonaMatchesScreen.tsx`: Matched candidate cards with mutual %, forward/reverse breakdown, coverage, 6-layer expandable rationale, and "You might also like" cards.
- **E2E & Verification Suite**:
  - Synthetic persona generator producing diverse test pairs across all 6 inference layers.
  - Automated benchmark evaluation suite validating extraction accuracy, harmonic reciprocal symmetry, RAG retrieval recall ($\ge 90\%$), and UI responsiveness.

## Feature Inventory
| # | Feature | Description | Milestone | Source |
|---|---------|-------------|-----------|--------|
| 1 | Two-Sided Prompt UX & Web Flow | Self-description and partner-preference free-text inputs, dynamic discovered attribute review (NO fixed rows or "ยังไม่ได้ระบุ" placeholders), match discovery cards | M4 | ORIGINAL_REQUEST §R1, Follow-up 2026-11-06T07:42:44Z |
| 2 | Dynamic 6-Layer Persona Domain Entities | Generic open-ended dynamic attributes (`DiscoveredAttribute` with dimension, label, value, evidence, confidence, filter_type, ontology_path, vibe_vector) + 6-layer research taxonomy | M1, M2 | ORIGINAL_REQUEST §R2, Follow-up 2026-11-06T07:42:44Z |
| 3 | Preference Ownership Isolation | Strict separation between self-profile and partner-preference vectors with verbatim evidence verification | M1 | ORIGINAL_REQUEST §R2 |
| 4 | Live Dynamic LLM Extraction Pipeline | OpenAI Structured Outputs with open-ended dynamic attribute schema (NO hardcoded filter fields, NO keyword-map default); offline test stub strictly isolated | M2 | ORIGINAL_REQUEST §R2, Follow-up 2026-11-06T07:42:44Z |
| 5 | 4-Aspect Chunk Decomposition | Mapping dynamic attributes and 6-layer persona into LifestyleHobbies, PersonalityValues, IdealPartnerCriteria, SynthesizedPersonaTags | M1, M2 | ORIGINAL_REQUEST §R2, User RAG Clarification |
| 6 | Dynamic QueryPlanner (Ontology-Driven) | Planning 4 aspect sub-queries driven by LLM-extracted ontology paths and dynamic embeddings (NO hardcoded hashtag clusters or keyword maps) | M2 | User RAG Clarification, Follow-up 2026-11-06T07:42:44Z |
| 7 | Hybrid RAG Multi-Aspect Retrieval | Dense cosine similarity, BM25 lexical, hashtag match, RRF fusion, and in-memory cosine candidate ranking | M3 | ORIGINAL_REQUEST §R3, User RAG Clarification |
| 8 | Ontological & Cultural Distance Engine | Expanded lifestyle ontology tree, Wu & Palmer LCS distance, 4D taste vibe cosine, and dual-layer relatedness ($Rel = 0.6 Sim_{WP} + 0.4 \cos(\mathbf{v}_c)$) | M1, M3 | ORIGINAL_REQUEST §R3 |
| 9 | Reciprocal RECON Reranker & Dealbreakers | RECON Harmonic Mean ($2ab/(a+b)$), asymmetric dealbreaker penalties ($3.0\times$ weight), and structured audit logging | M3 | ORIGINAL_REQUEST §R3, §R4 |
| 10 | Explainability & "You Might Also Like" | 6-layer transparent dimensional alignment and 4 sociological bridging mechanisms for $[40\%, 70\%)$ matches | M3, M4 | ORIGINAL_REQUEST §R1, §R4 |
| 11 | Synthetic Persona Test Generator | Parameterized generator creating diverse test pairs across all 6 inference layers | E2E Track | ORIGINAL_REQUEST Verification Resources |
| 12 | Automated Benchmark Evaluation Suite | Benchmark measuring extraction precision, harmonic symmetry, RAG retrieval recall ($\ge 90\%$), and latency | E2E Track, M5 | ORIGINAL_REQUEST Verification Resources |

## Milestones & Workstreams
| # | Milestone Name | Scope & Exclusive File Boundaries | Dependencies | Status |
|---|----------------|------------------------------------|--------------|--------|
| M1 | 6-Layer Taxonomy & Persona RAG Domain Entities | `backend/src/domain/persona.rs`, `backend/src/domain/rag_chunks.rs` | none | DONE |
| M2 | Dynamic LLM Extraction Pipeline & Dynamic Query Planner | `backend/src/infrastructure/persona.rs`, `backend/src/application/query_planner.rs`, `backend/src/domain/persona.rs` | M1 | IN_PROGRESS (Redesigning for Dynamic LLM Attributes) |
| M3 | Hybrid RAG Reciprocal Engine & Ontological Matching | `backend/src/infrastructure/hybrid_rag.rs`, `backend/src/application/persona.rs`, `backend/src/presentation/http.rs` | M1, M2 | PLANNED |
| M4 | Mobile Dynamic Attributes UI & Matches Screen | `mobile/src/screens/PersonaScreen.tsx`, `mobile/src/screens/PersonaMatchesScreen.tsx`, `mobile/src/lib/persona.ts` | M2, M3 (API contracts) | PLANNED |
| M5 | Final Milestone: E2E Integration & Benchmark Hardening | Phase 1: 100% E2E test pass (Tiers 1-4). Phase 2: Adversarial coverage hardening (Tier 5). | M1-M4, TEST_READY | PLANNED |
| E2E | E2E Testing Track | `scripts/synthetic-persona-generator.mjs`, `backend/tests/fixtures/synthetic_personas.rs`, `backend/tests/reciprocal_matching_benchmark.rs`, `e2e/two-prompt.spec.ts` | none (independent) | PLANNED |

## Interface Contracts

### 1. Identity Onboarding & Profile API (Prompt 1: `POST /api/profile/identity`)
- **Purpose**: One-time setup at user registration or profile edit. Extracts atomic SELF NODES and persists them into the RAG vector store.
- **Request Body**:
  ```json
  {
    "user_id": "UUID string (optional if authenticated)",
    "self_prompt": "String (min 20, max 6000 chars)"
  }
  ```
- **Response Body**:
  ```json
  {
    "user_id": "UUID",
    "self_nodes": [
      {
        "dimension": "lifestyle",
        "label": "สัตว์เลี้ยง",
        "value": "ทาสแมว เลี้ยงแมว 2 ตัว",
        "evidence": "เลี้ยงแมว 2 ตัว รักสัตว์มาก",
        "confidence": 0.95,
        "ontology_path": "lifestyle/pets/cat",
        "vibe_vector": [0.3, 0.8, 0.4, 0.6]
      }
    ],
    "status": "persisted_in_rag",
    "chunks_stored": 4
  }
  ```

### 2. Conversational Search & Matching API (Prompt 2: `POST /api/matches/search`)
- **Purpose**: Unlimited interactive exploration. User prompts partner criteria; agent extracts PREFERENCE NODES, searches against candidates' persisted SELF NODES in RAG store.
- **Request Body**:
  ```json
  {
    "searcher_id": "UUID string",
    "partner_prompt": "String (search criteria or chat message)",
    "session_id": "UUID string (optional for multi-turn conversational exploration)",
    "limit": 50
  }
  ```
- **Response Body**:
  ```json
  {
    "session_id": "UUID",
    "follow_up_question": "String (probing question from agent e.g. ชอบคนดื่มเพื่อสังสรรค์ในระดับไหนคะ?)",
    "extracted_preference_nodes": [
      {
        "dimension": "habit",
        "label": "สูบบุหรี่",
        "value": "ไม่สูบบุหรี่เด็ดขาด",
        "evidence": "ขอคนไม่สูบบุหรี่เลยนะคะ",
        "confidence": 1.0,
        "filter_type": "DEALBREAKER",
        "ontology_path": "health/habits/smoking_free",
        "vibe_vector": null
      }
    ],
    "matches": [
      {
        "candidate_id": "UUID",
        "match_percent": 88.5,
        "forward_percent": 90.0,
        "reverse_percent": 87.0,
        "tier": "strong_match",
        "matched_node_pairs": [
          {
            "preference_node": "ทาสแมว",
            "candidate_self_node": "เลี้ยงแมว 2 ตัว",
            "evidence": "เลี้ยงแมว 2 ตัว รักสัตว์มาก",
            "score": 0.95
          }
        ]
      }
    ],
    "you_might_also_like": [
      {
        "candidate_id": "UUID",
        "match_percent": 62.0,
        "tier": "also_like",
        "bridging_mechanism": "Cultural Omnivore Bridge",
        "matched_node_pairs": [...]
      }
    ]
  }
  ```

### 3. Legacy Backward-Compatible Endpoints (`POST /v2/persona/extract` & `POST /v2/matches`)
- Retained for backward-compatibility with earlier integration tests and benchmark harnesses.
        "components": [
          {
            "layer": "Layer 4: Cultural Capital",
            "direction": "you_to_them",
            "attribute": "social_beverage",
            "desired": "Natural Wine",
            "actual": "Craft Beer IPA",
            "status": "related",
            "score": 0.82,
            "evidence": "Love visiting quiet craft taprooms on weekends"
          }
        ]
      }
    ],
    "also_like": [
      {
        "id": "UUID",
        "match_percent": 64.2,
        "forward_percent": 68.0,
        "reverse_percent": 61.0,
        "tier": "also_like",
        "bridging_mechanism": "Cultural Omnivore Bridge",
        "reason": "คุณอาจชอบคนนี้ด้วย: เปิดพื้นที่ให้ความต่างเชิงวัฒนธรรม...",
        "components": [...]
      }
    ]
  }
  ```

## Code Layout
- `backend/src/domain/`: Pure domain types (`persona.rs`, `rag_chunks.rs`, `entities.rs`, `error.rs`).
- `backend/src/application/`: Ports and orchestration services (`persona.rs`, `query_planner.rs`, `service.rs`).
- `backend/src/infrastructure/`: Concrete adapters (`hybrid_rag.rs`, `persona.rs`, `store.rs`, `adapters.rs`).
- `backend/src/presentation/`: Presentation and routing (`http.rs`).
- `mobile/src/`: React Native / Expo application screens (`screens/PersonaScreen.tsx`, `screens/PersonaMatchesScreen.tsx`).
- `backend/tests/`: Integration tests and benchmarks (`two_prompt_flow.rs`, `rag_recall_benchmark.rs`, `reciprocal_matching_benchmark.rs`).
- `e2e/`: Playwright end-to-end browser tests (`two-prompt.spec.ts`).
