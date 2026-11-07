# Holistic End-to-End Integration & Worker Implementation Blueprint

**Agent**: `teamwork_explorer_m2_it3_3` (Explorer 3)  
**Milestone**: Milestone 2 Iteration 3  
**Status**: Completed Investigation & Architecture Blueprint  
**Date**: 2026-11-06  

---

## 1. Observation

### 1.1 Empirical Test Failures Observed

1. **`backend/tests/challenger_dyn_backend_tests.rs`**:
   - Command: `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests`
   - Output:
     ```text
     running 13 tests
     ...
     test test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate ... FAILED
     test test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona ... FAILED

     failures:
     ---- test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate stdout ----
     thread 'test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate' panicked at tests/challenger_dyn_backend_tests.rs:606:5:
     VULNERABILITY: Dynamic dealbreaker 'แมว' was completely ignored by matches_hard_filters!

     ---- test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona stdout ----
     thread 'test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona' panicked at tests/challenger_dyn_backend_tests.rs:503:9:
     VULNERABILITY: Sensitive attribute 'income' was accepted in discovered_attributes!

     test result: FAILED. 11 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     ```

2. **`backend/tests/challenger_m2_2_stress_tests.rs`** (Compilation Breakage):
   - Command: `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml`
   - Output: 23 compilation errors in `tests/challenger_m2_2_stress_tests.rs` due to missing `discovered_attributes` and modified struct fields:
     - `missing field discovered_attributes in initializer of SelfProfile` (lines 15, 46)
     - `missing field discovered_attributes in initializer of PartnerPreferences` (lines 30, 126)
     - `no Dealmaker in domain::persona` (line 3)
     - `struct GumoTriple has no field named subject, predicate, object` (lines 68, 69, 70)
     - `missing fields in initializer of Criterion` (lines 128, 137, 146, 434, 445)
   - This prevents whole-crate `cargo test` runs without targeting individual test binaries.

3. **`backend/tests/api_flow.rs`** (OTP Store Lookup Failure):
   - Command: `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test api_flow`
   - Output:
     ```text
     thread 'agent_to_agent_natal_chart_vision_discovery_ping_relogin_notification_and_bottleneck_profile' panicked at tests/api_flow.rs:93:10:
     OTP record must exist in store
     ```
   - In `backend/src/presentation/http/handlers/auth.rs` lines 48–69, when `service.otp` is configured, it processes OTP via `otp.request_otp()`, skipping `store.put("otp", ...)` which `api_flow.rs` checks directly via `store.get("otp", phone)`.

4. **Green Test Baseline**:
   - `two_prompt_flow.rs`: 4 passed (0 failed).
   - `rag_recall_benchmark.rs`: 1 passed (0 failed, recall > 90%).
   - `challenger_m1_2_stress_tests.rs`: 9 passed (0 failed).
   - `src/lib.rs` (89 unit tests across domain, app, infra): 89 passed (0 failed).

---

### 1.2 Target Codebase Structural Observations

1. **`backend/src/domain/persona.rs`**:
   - **Line 1725–1744**: `fn allowed(attribute: &str) -> bool` checks for prohibited strings:
     `starts_with("inferred_") || contains("income") || contains("salary") || contains("net_worth") || contains("religion") || contains("ethnicity") || contains("caste") || contains("medical") || contains("disease") || contains("sexual_orientation")`.
   - **Line 2150–2173** (`validate_persona` for SelfProfile):
     Checks `attr.evidence`, `attr.confidence`, `attr.value`, and `attr.label.trim().is_empty()`.
     **Missing**: Does NOT check `allowed(&attr.label)` or `allowed(&attr.dimension)`.
   - **Line 2327–2350** (`validate_persona` for PartnerPreferences):
     Checks `attr.evidence`, `attr.confidence`, `attr.value`, and `attr.label.trim().is_empty()`.
     **Missing**: Does NOT check `allowed(&attr.label)` or `allowed(&attr.dimension)`.
   - **Line 2580–2648** (`fn direction(...)`):
     Only loops through `criteria: &[Criterion]`. Completely ignores `partner_preferences.discovered_attributes`.
     In Schema v3, `criteria` is empty, leading to `forward.total == 0.0`, `reverse.total == 0.0`, `percent == 0.0`, and `tier == "below_threshold"`.
   - **Line 2744–2757** (`fn score_pair(...)`):
     `harmonic_mean(forward.score, reverse.score)` produces `0.0` whenever either side has `total == 0.0`. If a candidate has only onboarded (Prompt 1) and not searched (Prompt 2), candidate has no `partner_preferences`, causing mutual score to collapse to `0.0%` despite user instruction: *"Primary score is one-way satisfaction ... without hiding candidates who lack it"*.

2. **`backend/src/infrastructure/hybrid_rag.rs`**:
   - **Line 54–108** (`matches_hard_filters`):
     Evaluates `target_gender`, `min_age`, `max_age`, `location`, `smoking`, and `drinking`.
     **Missing**: Completely ignores `filter.dynamic_dealbreakers` against `candidate_meta.dynamic_dealbreakers`.
   - **Line 251–260** (`execute_hybrid_search`):
     Pre-filters candidate chunks using `matches_hard_filters`. Because dynamic dealbreakers are not evaluated, candidates with conflicting dealbreakers are returned.

3. **`backend/src/domain/rag_chunks.rs`**:
   - **Line 88–95**: `pub struct DynamicDealbreaker` has `dimension`, `label`, `forbidden_value`, `ontology_path`, `tolerance`.
   - **Line 97–109**: `HardFilterMetadata` contains `pub dynamic_dealbreakers: Vec<DynamicDealbreaker>`.
   - **Line 432–445** (`extract_hard_filter_metadata`):
     Correctly extracts `DynamicDealbreaker` from `persona.partner_preferences.discovered_attributes` when `attr.filter_type == AttributeFilterType::Dealbreaker`.

4. **`backend/src/application/query_planner.rs`**:
   - **Line 123–178** (`plan_from_persona`):
     Correctly extracts `hard_filters` via `extract_hard_filter_metadata(persona)`, converts ontology paths to hashtags (`ontology_path_to_hashtags`), and dynamically weights the 4 aspects. No static hashtag cluster maps remain.

5. **`backend/src/infrastructure/persona.rs` & `.env.example`**:
   - Line 57–58 in `backend/src/infrastructure/persona.rs` and line 19 in `.env.example`:
     Default Gemini model is set to `gemini-2.5-flash`, which Google has deprecated for new keys (returning 404). Must default to `gemini-3.5-flash-lite` per user directive.

6. **`backend/src/application/usecases/persona.rs`**:
   - Line 201–207 (`embedding_texts`): Only serializes `profile.traits` and `criteria`. Must include `discovered_attributes`.
   - Line 208–211 (`public_profile`): Only includes `profile.traits`. Must include `discovered_attributes` so matched candidates display dynamic traits.

---

## 2. Logic Chain

1. **Safety Enforcement**:
   - User requirement and Challenger report require strict rejection of sensitive inferences (`income`, `salary`, `net_worth`, `religion`, `ethnicity`, `caste`, `medical`, `disease`, `sexual_orientation`, `inferred_*`).
   - Because `validate_persona` only checked legacy `traits` and `criteria`, callers using Schema v3 could inject sensitive fields into `discovered_attributes`.
   - Adding `if !allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension))` in both SelfProfile and PartnerPreferences validation blocks immediately closes this gap and fixes `test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona`.

2. **Hard Filtering Enforcement**:
   - The user mandates that dealbreakers must strictly disqualify incompatible candidates.
   - `extract_hard_filter_metadata` already populates `filter.dynamic_dealbreakers`.
   - In `matches_hard_filters`, evaluating `filter.dynamic_dealbreakers` against `candidate_meta.dynamic_dealbreakers` (matching on `ontology_path` prefix/equality, `forbidden_value`, and `label`) ensures conflicting candidates are excluded during hybrid search. This immediately fixes `test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate`.

3. **Candidate Reciprocal Scoring (Schema v3 & One-Way Fallback)**:
   - When users submit Schema v3 profiles, preferences are in `partner_preferences.discovered_attributes` and self traits are in `self_profile.discovered_attributes`.
   - `direction()` must compute alignment by matching preference nodes against candidate self nodes using:
     1. Exact value/substring match.
     2. `wu_palmer` similarity on ontology paths + `vibe_vector` cosine (`dual_layer_relatedness`).
     3. Dealbreaker asymmetric penalty / disqualification.
   - If a candidate has only completed Prompt 1 (identity onboarding) and has not executed Prompt 2 (conversational search), their `partner_preferences` are empty (`reverse.total == 0.0`). The system must score one-way satisfaction (`match_percent = forward.score * 100.0`) rather than forcing a 0% harmonic mean, fulfilling the decoupled user flow without hiding candidates.

4. **Zero-Regression Compilation & Verification**:
   - Updating `tests/challenger_m2_2_stress_tests.rs` with `..Default::default()` repairs outdated test initializers so whole-crate `cargo test` builds cleanly.
   - Mirroring mock OTP codes to SQLite repository when in mock/demo mode ensures `api_flow.rs` passes without breaking the Redis OTP port.

---

## 3. Caveats

1. **No Source Code Edits during Investigation**: In accordance with the Teamwork Explorer contract, no production code has been modified in this turn. All changes are specified as concrete blueprints for the Worker.
2. **Network Mode in CI/Test**: Live Gemini API calls require `AI_API_KEY` / `GEMINI_API_KEY`. Tests run offline with mock fixtures (`DEMO_MODE=true` / recorded LLM fixtures).
3. **Ontology Path Vocabulary**: As mandated by the user, ontology paths are generated dynamically by the LLM (open vocabulary), not constrained to a fixed enum tree in Rust. `wu_palmer` operates dynamically over slash-separated path segments.

---

## 4. Conclusion & Worker Implementation Blueprint

### 4.1 End-to-End Data Flow Architecture

```
[Prompt 1: Self Narrative] ──> LLM ──> SelfProfile.discovered_attributes (Self Nodes)
                                          │
                                          ├──> validate_persona (allowed() sensitive filter)
                                          │
                                          └──> to_profile_chunks_with_id (4 aspects: Lifestyle,
                                               Personality, PartnerCriteria, Tags)
                                               └──> Hybrid RAG Store (ProfileChunk)
                                                    with HardFilterMetadata

[Prompt 2: Search Query]  ──> LLM ──> PartnerPreferences.discovered_attributes (Preference Nodes)
                                          │
                                          ├──> extract_hard_filter_metadata (DynamicDealbreakers)
                                          │
                                          ├──> QueryPlanner::plan_from_persona
                                          │     ├── 4 AspectSubQueries + dynamic weights
                                          │     └── ontology_path_to_hashtags
                                          │
                                          └──> HybridRagEngine::execute_hybrid_search
                                                └──> matches_hard_filters
                                                     (DynamicDealbreakers evaluated!)
                                                └──> Pre-filtered Candidate Chunks

[Candidate Scoring]       ──> score_pair(viewer, candidate)
                                  ├── forward direction: viewer preferences vs candidate self nodes
                                  │   (exact match + wu_palmer + dual_layer_relatedness)
                                  ├── reverse direction: candidate preferences vs viewer self nodes
                                  │   (if candidate has preferences; else one-way fallback)
                                  └── harmonic_mean (RECON)
                                      └── Tier: primary (>=70%), also_like (>=40%), below_threshold
                                          └── HTTP Response: matches, also_like, ScoreComponents
```

---

### 4.2 Step-by-Step Code Changes for Worker

#### Step 1: Fix Sensitive Attribute Leak in `backend/src/domain/persona.rs`

**Target File**: `backend/src/domain/persona.rs`  
**Locations**:
1. Around line 2170 (SelfProfile validation):
   ```rust
   // Open-ended discovered attributes validation (Self)
   for attr in &p.discovered_attributes {
       if !allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension)) {
           return Err("Trait requires allowed attributes, finite weights and evidence owned by the self narrative".into());
       }
       if source_has(partner_prompt, &attr.evidence) && !source_has(self_prompt, &attr.evidence) {
   ```
2. Around line 2347 (PartnerPreferences validation):
   ```rust
   // Open-ended discovered attributes validation (Partner)
   for attr in &persona.partner_preferences.discovered_attributes {
       if !allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension)) {
           return Err("Criteria require allowed attributes, finite weights and evidence owned by the partner narrative".into());
       }
       if source_has(self_prompt, &attr.evidence) && !source_has(partner_prompt, &attr.evidence) {
   ```

#### Step 2: Implement Dynamic Dealbreaker Enforcement in `backend/src/infrastructure/hybrid_rag.rs`

**Target File**: `backend/src/infrastructure/hybrid_rag.rs`  
**Location**: In `matches_hard_filters` (around lines 105–107):
```rust
        // Dynamic dealbreakers check
        for filter_db in &filter.dynamic_dealbreakers {
            for cand_db in &candidate_meta.dynamic_dealbreakers {
                // Check ontology path conflict
                if let (Some(filter_path), Some(cand_path)) = (&filter_db.ontology_path, &cand_db.ontology_path) {
                    let fp = filter_path.trim().trim_matches('/').to_lowercase();
                    let cp = cand_path.trim().trim_matches('/').to_lowercase();
                    if !fp.is_empty() && (fp == cp || fp.starts_with(&cp) || cp.starts_with(&fp)) {
                        return false;
                    }
                }
                // Check forbidden value conflict
                let filter_val = filter_db.forbidden_value.trim().to_lowercase();
                let cand_val = cand_db.forbidden_value.trim().to_lowercase();
                if !filter_val.is_empty() && !cand_val.is_empty() && (filter_val == cand_val || filter_val.contains(&cand_val) || cand_val.contains(&filter_val)) {
                    return false;
                }
                // Check label conflict
                let cand_label = cand_db.label.trim().to_lowercase();
                if !cand_label.is_empty() && !filter_val.is_empty() && (cand_label.contains(&filter_val) || filter_val.contains(&cand_label)) {
                    return false;
                }
            }
        }
```

#### Step 3: Implement Schema v3 & One-Way Candidate Scoring in `backend/src/domain/persona.rs`

**Target File**: `backend/src/domain/persona.rs`  
**Locations**:
1. In `fn direction(...)` (lines 2580–2670):
   Evaluate `partner_preferences.discovered_attributes` alongside `criteria`.
   Helper logic for each preference node `pref`:
   ```rust
   // Match pref against candidate profile.discovered_attributes
   for cand in &profile.discovered_attributes {
       let val_match = if pref.value.eq_ignore_ascii_case(&cand.value)
           || pref.value.to_lowercase().contains(&cand.value.to_lowercase())
           || cand.value.to_lowercase().contains(&pref.value.to_lowercase()) {
           1.0
       } else {
           0.0
       };
       let ont_match = match (&pref.ontology_path, &cand.ontology_path) {
           (Some(pa), Some(pb)) => {
               let path_a: Vec<String> = pa.split('/').map(String::from).collect();
               let path_b: Vec<String> = pb.split('/').map(String::from).collect();
               wu_palmer(&path_a, &path_b)
           }
           _ => 0.0,
       };
       let sim = val_match.max(ont_match);
       // Score component accumulation, weight handling, and status assignment
       ...
   }
   ```
2. In `score_pair(...)` (lines 2744–2770):
   ```rust
   let percent = if forward.total > 0.0 && reverse.total > 0.0 {
       round(100.0 * harmonic_mean(forward.score, reverse.score))
   } else if forward.total > 0.0 {
       round(100.0 * forward.score)
   } else if reverse.total > 0.0 {
       round(100.0 * reverse.score)
   } else {
       0.0
   };
   ```

#### Step 4: Update Gemini Model Deprecation in `persona.rs` & `.env.example`

**Target Files**:
- `backend/src/infrastructure/persona.rs` line 58: change `"gemini-2.5-flash"` to `"gemini-3.5-flash-lite"`.
- `backend/.env.example` line 19: change `gemini-2.5-flash` to `gemini-3.5-flash-lite`.

#### Step 5: Update `embedding_texts` & `public_profile` in `usecases/persona.rs`

**Target File**: `backend/src/application/usecases/persona.rs`  
- Lines 201–207: Include `profile.discovered_attributes` in `self_facts` and `persona.partner_preferences.discovered_attributes` in `wanted`.
- Lines 208–211: Include candidate's `discovered_attributes` in candidate public profile JSON.

#### Step 6: Fix Regressions in Test Targets

**Target Files**:
- `backend/tests/challenger_m2_2_stress_tests.rs`: Add missing `discovered_attributes: vec![]` and `..Default::default()` to all `SelfProfile`, `PartnerPreferences`, and `Criterion` initializers.
- `backend/src/presentation/http/handlers/auth.rs`: When `service.otp` generates a mock/demo code, mirror it to `service.repository` via `store.put("otp", ...)` so `api_flow.rs` passes synchronously.

---

## 5. Verification Method

To independently verify the implementation and ensure zero regressions:

```bash
# 1. Verify Challenger Dyn Backend Tests (Must be 13 passed, 0 failed):
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests

# 2. Specifically confirm oracle sensitive attribute rejection:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona

# 3. Specifically confirm oracle dynamic dealbreaker exclusion:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate

# 4. Verify Two-Prompt Flow End-to-End:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow

# 5. Verify RAG Recall Benchmark (> 90% recall):
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark

# 6. Verify Full Test Suite Across All Targets:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test api_flow
```

### Invalidation Conditions
- Any test in `challenger_dyn_backend_tests.rs`, `two_prompt_flow.rs`, or `rag_recall_benchmark.rs` fails.
- `validate_persona` accepts attributes with labels or dimensions containing "income", "salary", "religion", "caste", "sexual_orientation", or starting with "inferred_".
- `matches_hard_filters` returns `true` when a candidate violates a seeker's `DynamicDealbreaker`.
- `score_pair` returns 0% match percent for compatible Schema v3 personas.
