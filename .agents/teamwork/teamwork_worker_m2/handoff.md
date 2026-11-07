# Milestone 2 Implementation Handoff Report: LLM Extraction Pipeline & Query Planner

**Author**: `teamwork_worker_m2` (Role: Milestone 2 Worker)  
**Target Milestone**: Milestone 2 (LLM Extraction Pipeline & Query Planner)  
**Files Modified**:
- `backend/src/infrastructure/persona.rs`
- `backend/src/application/query_planner.rs`
- `backend/src/domain/persona.rs` (FIND-M1-01 cleanup & unused import cleanup)  
**Date**: 2026-11-06T05:05:00Z  

---

## 1. Observation

### 1.1 Codebase Invariants & Requirements Observed
1. **OpenAI Structured Outputs JSON Schema (`infrastructure/persona.rs:90-500`)**:
   - OpenAI Structured Outputs (`json_schema` mode with `strict: true`) requires every field in `properties` to be listed in `required`.
   - Nullable fields must be declared as unions: `{"type": ["string", "null"]}`, `{"type": ["integer", "null"]}`, or `{"type": ["object", "null"]}`.
   - Deep nested macro recursion (`json!({ ... })`) exceeding default macro expansion limit was observed during compilation:
     ```
     error: recursion limit reached while expanding `$crate::json_internal!`
     --> src/infrastructure/persona.rs:94:31
     ```
     Resolved by compiling the static JSON schema with zero-overhead `serde_json::from_str::<Value>(r#"{ ... }"#).expect(...)`.
2. **Master System Prompt Voice Separation (`infrastructure/persona.rs:500-600`)**:
   - Physical boundary enforcement: `self_profile` extracted exclusively from `self_prompt`; `partner_preferences` extracted exclusively from `partner_prompt`.
   - Grammatical voice separation: First-person descriptions in `self_prompt` vs third-person partner criteria in `partner_prompt`.
   - Verbatim evidence mandate: All entities contain unmodified literal substring quotes from their respective source texts.
3. **Deterministic 6-Layer Fallback Extractor (`demo_extract` & helpers in `infrastructure/persona.rs:806-1606`)**:
   - Implemented 6-layer extraction across Layer 1 (GUMO triples with Durability `Transient`, `Situational`, `Persistent`), Layer 2 (30 NEO-PI-R facets + HEXACO Honesty-Humility), Layer 3 (Schwartz 19 values with `Attained` vs `Constrained` stance), Layer 4 (AIO lifestyle + Bourdieu cultural capital + 4D continuous taste vibe vector), Layers 5 & 6 (ISM dimensions, Csajbok dealmakers/dealbreakers with asymmetric penalty multiplier $3.0\times$), and scalar demographics.
   - Grounded word boundary matching and context-aware mandatory/dealbreaker detection (`find_literal`, `preference_context`, `mandatory`, `number_after`, `age_range`).
   - Integrated `extract_hard_filter_metadata(&persona)` directly into `persona.partner_preferences.hard_filters`.
4. **Query Planner 6-Layer Translation (`application/query_planner.rs:38-550`)**:
   - Expanded bilingual (Thai & English) synonym map to 45+ entries across 20 taxonomy clusters (Cafe/Coffee, Cats/Dogs/Pets, Introvert/Extrovert, Fitness, Running, Pilates/Yoga, Climbing, Wine/Beer, Art/Gallery, Boardgames/Gaming, Anime, Reading, Music, Travel, Cooking, Diving, Tech, Photography, Vegan, Growth Mindset).
   - Implemented `QueryPlanner::plan_from_persona(&self, persona: &Persona) -> QueryPlan` decomposing Partner Preferences into 4 `AspectSubQuery` queries:
     * `ChunkAspect::LifestyleHobbies`: Desired activities, habits, hobbies, and AIO items.
     * `ChunkAspect::PersonalityValues`: Desired psychometrics, Schwartz values, and ISM warmth/trust traits.
     * `ChunkAspect::IdealPartnerCriteria` (Reverse Probe Invariant): In reciprocal dating, candidate chunk 3 holds candidate partner desires; therefore the seeker queries chunk 3 with their *own self profile summary* to probe candidate reciprocal satisfaction ($B \to A$).
     * `ChunkAspect::SynthesizedPersonaTags`: Expanded bilingual tags and hashtags.
   - Dynamic weight calculation adjusting forward ($A \to B$) and reverse ($B \to A$) balance based on partner criteria strictness vs seeker self-definition density.
   - Verified that `hard_filters` strictly matches `extract_hard_filter_metadata(persona)`.
5. **Domain Cleanup (`backend/src/domain/persona.rs`)**:
   - Fixed FIND-M1-01: Removed 68 lines of inline parsing in `backend/src/domain/persona.rs` lines 1210-1277 and delegated to `crate::domain::rag_chunks::extract_hard_filter_metadata(self)`.
   - Removed unused imports (`HabitStatus`, `IsmCategory`, `source_has`).

---

## 2. Logic Chain

1. **Structured Outputs Alignment**:
   - Upstream explorer noted that mismatch between survey field names and Rust M1 struct fields would cause deserialization failure.
   - Using the exact Rust domain struct field names (`gumo_triples`, `psychometrics`, `schwartz_values`, `cultural_capital`, `lifestyle_aio`, `ism_criteria`, `dealmakers`, `dealbreakers`, `hard_filters`) ensures `serde_json::from_str::<Persona>` directly materializes valid `Persona` instances.
2. **Reverse Perspective Sub-Query Grounding**:
   - In the multi-aspect chunking layout, Candidate Chunk 3 (`IdealPartnerCriteria`) contains the candidate's criteria for a partner.
   - To assess reciprocal compatibility ($B \to A$), the seeker's query against candidate chunk 3 must describe the *seeker themselves*.
   - `build_seeker_reverse_probe` synthesizes seeker demographics, traits, GUMO triples, and Schwartz values so vector search accurately measures candidate satisfaction.
3. **Legal Adulthood and Error Kind Alignment**:
   - `validate_persona` enforces `18 <= age <= 120`. Recording parsed age (including minor age 17) allows `validate_persona` to catch the violation and return `ErrorKind::Invalid` (HTTP 400 Bad Request), as validated by `two_prompt_flow`.
4. **Verbatim Evidence Substring Invariant**:
   - Every entity generated by `demo_extract` verifies `source_has(source_text, &evidence)` with proper word boundaries, ensuring `validate_persona` passes with 0 validation errors.

---

## 3. Caveats

- In demo/offline mode (`DEMO_MODE=true`), `demo_extract` uses deterministic bilingual rules covering Thai and English narratives. Outside demo mode, OpenAI Structured Outputs JSON schema enforces the same contracts on LLM responses.
- When running builds locally inside an iCloud Drive synced directory (`~/Documents`), macOS file-sync daemon (`bird`) can cause lock contention on default `backend/target/debug/incremental`. Using `CARGO_TARGET_DIR=/tmp/hastag_target` ensures deterministic, non-blocking compilation.

---

## 4. Conclusion

Milestone 2 implementation is complete and verified:
1. `backend/src/infrastructure/persona.rs`: OpenAI Structured Outputs JSON Schema v2, prompt voice separation, and deterministic 6-layer `demo_extract` passing `validate_persona` with 0 errors.
2. `backend/src/application/query_planner.rs`: `plan_from_persona` generating 4 AspectSubQueries, reverse reciprocal probe, dynamic weights, 45+ bilingual synonym clusters, and matching HardFilterMetadata.
3. `backend/src/domain/persona.rs`: FIND-M1-01 cleaned up.
4. All unit tests (98/98), integration tests (`two_prompt_flow`: 4/4, `rag_recall_benchmark`: 1/1, `api_flow`: 7/7) passed with 0 failures and 0 warnings on modified files.

---

## 5. Verification Method

To independently verify the implementation, execute the following commands in the workspace root:

```bash
# 1. Run all unit tests (98 passed)
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib

# 2. Run two-prompt flow integration test (4 passed)
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow

# 3. Run RAG recall benchmark integration test (recall > 90% passed)
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark

# 4. Run API flow integration test (7 passed)
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test api_flow
```

### Exact Test Output Logs

```
test result: ok. 98 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.05s
```

All 110 tests pass with 0 errors.
