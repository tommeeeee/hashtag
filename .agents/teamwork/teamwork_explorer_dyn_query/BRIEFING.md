# BRIEFING — 2026-11-06T07:53:00Z

## Mission
Investigate and formulate the architecture for replacing hardcoded hashtag clusters and rigid filters in QueryPlanner with dynamic LLM-extracted attributes, ontology paths, and dynamic dealbreakers, fully compatible with HybridRagEngine.

## 🔒 My Identity
- Archetype: explorer
- Roles: Dynamic Ontology & RAG Query Planner Explorer
- Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_dyn_query
- Original parent: 76efe3e1-c312-4c06-8fe0-9630ff31bab6
- Milestone: dynamic_rag_query_planner

## 🔒 Key Constraints
- Read-only investigation — do NOT implement directly in production code
- Eliminate hardcoded static hashtag clusters and dictionary-based keyword expansion
- Matching / query planner / RAG filtering must be driven by LLM-extracted attributes (embeddings + ontology path)
- Formulate dynamic 4-aspect subquery generation and dynamic dealbreaker construction
- 100% compatibility with HybridRagEngine
- Output complete architectural proposal and compilable code snippets in handoff.md

## Current Parent
- Conversation ID: 76efe3e1-c312-4c06-8fe0-9630ff31bab6
- Updated: not yet

## Investigation State
- **Explored paths**:
  - `backend/src/application/query_planner.rs` (lines 1-938)
  - `backend/src/infrastructure/hybrid_rag.rs` (lines 1-538)
  - `backend/src/domain/rag_chunks.rs` (lines 1-735)
  - `backend/src/domain/persona.rs` (lines 1210-1540)
  - `backend/src/infrastructure/matching.rs` (lines 770-800, 865-910, 1420-1460)
  - `backend/tests/rag_recall_benchmark.rs` & `backend/tests/challenger_m2_2_stress_tests.rs`
- **Key findings**:
  1. `QueryPlanner` lines 36-376 contain a static `synonym_map` of 20 categories of 50+ keywords mapping to predetermined hashtags, and lines 380-503 contain regex filter heuristics.
  2. In `plan_from_persona`, `partner_summary` was serialized to string and passed to `expand_hashtags`, deriving tags from static dictionary rather than LLM-extracted ontology paths.
  3. `HardFilterMetadata` lacked representation for open-ended dealbreakers (pets, career, nightlife, etc.), only holding 8 fixed fields.
  4. Dynamic attributes (`DiscoveredAttribute` with `dimension`, `label`, `value`, `evidence`, `confidence`, `filter_type`, `ontology_path`, `vibe_vector`) allow complete elimination of `synonym_map`.
  5. 4 aspect subqueries map cleanly to:
     - LifestyleHobbies: partner discovered attributes with lifestyle/hobby/habit/social dimensions + ontology paths + vibe vector.
     - PersonalityValues: partner discovered attributes with personality/values/mindset dimensions + psychometrics + Schwartz values.
     - IdealPartnerCriteria: reverse reciprocal probe synthesized from seeker's dynamic self attributes (education, job, habits, pets, values).
     - SynthesizedPersonaTags: synthesized directly from ontology path tokens and attribute values without static dictionaries.
  6. `DynamicDealbreaker` integrated into `HardFilterMetadata` and evaluated in `HybridRagEngine::matches_hard_filters` guarantees hard disqualification for any LLM-discovered dealbreaker.
- **Unexplored areas**: None.

## Key Decisions Made
- Completely eliminate `synonym_map` from `QueryPlanner`.
- Introduce `DynamicDealbreaker` in `HardFilterMetadata`.
- Drive hashtag synthesis directly from `ontology_path` and discovered attribute values.
- Formulate reciprocal probe from seeker's self discovered attributes to ensure bidirectional RECON compatibility.

## Artifact Index
- handoff.md — Complete architectural proposal & compilable code snippets
- progress.md — Liveness heartbeat and milestone progress
- DISPATCH.md — Parent dispatch instructions
