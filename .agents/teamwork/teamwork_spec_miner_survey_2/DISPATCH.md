## 2026-11-06T03:03:31Z
You are dispatched as teamwork_spec_miner (Role: Persona Taxonomy Spec Miner) for Survey Step 0.
Your working directory is: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_survey_2

MANDATORY INSTRUCTIONS:
1. Read the original request file FIRST: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md
2. Investigate any existing documentation in docs/, codebase, fixtures, scripts, or tests at /Users/nammon/Documents/ChatGPT/New project/hastag.
3. Formulate and extract exhaustive specifications and data models for R2 (Taxonomy-Guided Two-Sided Persona Extraction):
   - Layer 1: GUMO/UserML situational triples with durability tags (transient, situational, persistent)
   - Layer 2: Psychometrics: full 30 NEO-PI-R facets + HEXACO honesty-humility
   - Layer 3: Schwartz 19 Refined Values with attained vs constrained stance
   - Layer 4: AIO lifestyle & Bourdieu cultural capital (taste segmentation, habitus, cultural forms)
   - Layer 5 & 6: Mate selection criteria: ISM dimensions, dealmakers, dealbreakers
   - Two-sided prompt separation: strict separation of self-identity vectors from partner-preference vectors without preference ownership confusion
   - LLM extraction prompt templates, structured output JSON schemas, fallback/mock extraction for offline/testing modes.
4. Write your comprehensive specification report to: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_survey_2/handoff.md
5. When complete, send a message back to your orchestrator reporting that your handoff is ready.

## 2026-11-06T03:06:05Z
**Context**: Critical Architectural Clarification from User
**Content**: The user emphasized: "มันต้อง match กันด้วย RAG นะ ไม่ลืมใช่ไหมเพราะเรามี module ตัวนั้นแล้ว"
The codebase already has an existing RAG & Hybrid Matching module located at:
- `backend/src/infrastructure/hybrid_rag.rs` (HybridRagEngine with dense_weight, lexical_weight, hashtag_weight, RRF, aspect scores, TwoWayBreakdown)
- `backend/src/domain/rag_chunks.rs` (ProfileChunk, ChunkAspect, HardFilterMetadata)
- `backend/src/application/query_planner.rs` (QueryPlan, AspectSubQuery)
- `backend/migrations/003_rag_profile_chunks.sql`
- `backend/tests/rag_recall_benchmark.rs`

Make sure that your taxonomy extraction specifications define how the 6-layer persona attributes (GUMO triples, psychometrics, Schwartz values, AIO/Bourdieu cultural capital, ISM dealmakers/dealbreakers) map into RAG chunk aspects, search sub-queries, and embeddings within this architecture.
**Action**: Incorporate this into your analysis and handoff report.
