# Handoff Report: Dynamic Dealbreaker Enforcement in HybridRagEngine

**Agent**: `teamwork_explorer_m2_it3_2` (Explorer 2)  
**Milestone**: Milestone 2 Iteration 3  
**Working Directory**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_it3_2`  
**Date**: 2026-11-06  

---

## 1. Observation

### 1.1 Verbatim Challenger Failure
Running `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate --nocapture`:

```text
running 1 test
test test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate ... FAILED

failures:

---- test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate stdout ----

thread 'test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate' panicked at tests/challenger_dyn_backend_tests.rs:606:5:
VULNERABILITY: Dynamic dealbreaker 'แมว' was completely ignored by matches_hard_filters!
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
```

### 1.2 Exact Test Structure in `backend/tests/challenger_dyn_backend_tests.rs` (lines 574–610)
```rust
#[test]
fn test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate() {
    let mut seeker_meta = HardFilterMetadata::default();
    seeker_meta.dynamic_dealbreakers.push(DynamicDealbreaker {
        dimension: "lifestyle".into(),
        label: "สัตว์เลี้ยง".into(),
        forbidden_value: "แมว".into(),
        ontology_path: Some("lifestyle/pets/cats".into()),
        tolerance: 0.0,
    });

    let mut candidate_meta = HardFilterMetadata::default();
    // Candidate explicitly has a dynamic dealbreaker or trait with "แมว"
    candidate_meta.dynamic_dealbreakers.push(DynamicDealbreaker {
        dimension: "lifestyle".into(),
        label: "สัตว์เลี้ยง".into(),
        forbidden_value: "สุนัข".into(),
        ontology_path: Some("lifestyle/pets/cats".into()),
        tolerance: 0.0,
    });

    let candidate_age = 25;
    let candidate_gender = Gender::Female;
    let candidate_loc = "Bangkok";

    let match_result = HybridRagEngine::matches_hard_filters(
        &candidate_meta,
        candidate_age,
        candidate_gender,
        candidate_loc,
        &seeker_meta,
    );

    assert!(
        !match_result,
        "VULNERABILITY: Dynamic dealbreaker 'แมว' was completely ignored by matches_hard_filters!"
    );
}
```

### 1.3 `matches_hard_filters` in `backend/src/infrastructure/hybrid_rag.rs` (lines 54–108)
```rust
    pub fn matches_hard_filters(
        candidate_meta: &HardFilterMetadata,
        candidate_age: u8,
        candidate_gender: Gender,
        candidate_location: &str,
        filter: &HardFilterMetadata,
    ) -> bool {
        // Gender check
        if let Some(target_gender) = filter.target_gender {
            if !candidate_gender.matches(&target_gender) {
                return false;
            }
        }

        // Age check
        if let Some(min_age) = filter.min_age {
            if candidate_age < min_age {
                return false;
            }
        }
        if let Some(max_age) = filter.max_age {
            if candidate_age > max_age {
                return false;
            }
        }

        // Location check (case-insensitive substring)
        if let Some(ref loc) = filter.location {
            let filter_loc = loc.to_lowercase();
            let cand_loc = candidate_location.to_lowercase();
            if !cand_loc.contains(&filter_loc) && !filter_loc.contains(&cand_loc) {
                return false;
            }
        }

        // Smoking habit check
        if let Some(pref_smoke) = filter.smoking {
            if let Some(cand_smoke) = candidate_meta.smoking {
                if !cand_smoke.is_compatible_with(&pref_smoke) {
                    return false;
                }
            }
        }

        // Drinking habit check
        if let Some(pref_drink) = filter.drinking {
            if let Some(cand_drink) = candidate_meta.drinking {
                if !cand_drink.is_compatible_with(&pref_drink) {
                    return false;
                }
            }
        }

        true
    }
```
**Observation**: `filter.dynamic_dealbreakers` is completely unreferenced and ignored.

### 1.4 Call Site in `backend/src/infrastructure/hybrid_rag.rs` (lines 249–260)
```rust
        for chunk in all_chunks {
            if let Some((age, gender, loc)) = candidate_demographics.get(&chunk.user_id) {
                if !Self::matches_hard_filters(
                    &chunk.metadata,
                    *age,
                    *gender,
                    loc,
                    &plan.hard_filters,
                ) {
                    continue; // Skip chunks from candidates violating hard filters
                }
            }
```
`matches_hard_filters` is invoked with 5 arguments: `(&chunk.metadata, *age, *gender, loc, &plan.hard_filters)`.

### 1.5 Current Definition of `HardFilterMetadata` in `backend/src/domain/rag_chunks.rs` (lines 97–109)
```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct HardFilterMetadata {
    pub target_gender: Option<Gender>,
    pub min_age: Option<u8>,
    pub max_age: Option<u8>,
    pub location: Option<String>,
    pub max_distance_km: Option<f64>,
    pub intent: Option<Intent>,
    pub smoking: Option<HabitStatus>,
    pub drinking: Option<HabitStatus>,
    #[serde(default)]
    pub dynamic_dealbreakers: Vec<DynamicDealbreaker>,
}
```

---

## 2. Logic Chain

1. **Root Cause of Test Failure**:
   - `seeker_meta.dynamic_dealbreakers` contains a dealbreaker with `forbidden_value: "แมว"` and `ontology_path: Some("lifestyle/pets/cats".into())`.
   - `candidate_meta.dynamic_dealbreakers` contains an entry with `ontology_path: Some("lifestyle/pets/cats".into())`.
   - In `matches_hard_filters`, only gender, age, location, smoking, and drinking are evaluated.
   - Because `filter.dynamic_dealbreakers` is never iterated, `matches_hard_filters` returns `true`. The test asserts `!match_result` and panics with `VULNERABILITY: Dynamic dealbreaker 'แมว' was completely ignored by matches_hard_filters!`.

2. **Analysis of Challenger 1's Adversarial Setup**:
   - In Challenger 1's test, `seeker.forbidden_value = "แมว"` and `candidate.forbidden_value = "สุนัข"`.
   - The values differ, but both share `ontology_path: Some("lifestyle/pets/cats".into())`.
   - Challenger 1 explicitly comment: `// Candidate explicitly has a dynamic dealbreaker or trait with "แมว"`.
   - This intentionally tests that dealbreaker enforcement does **NOT** rely solely on exact string equality between `forbidden_value`s, but evaluates semantic taxonomy alignment through **`ontology_path` matching**.

3. **Candidate Attribute Representation in Hybrid RAG**:
   - Candidates possess self attributes from Prompt 1 (`self_profile.discovered_attributes`), hashtags (`chunk.hashtags`), and traits (`self_profile.traits`).
   - However, in `retrieve_and_rerank`, `matches_hard_filters` only receives `candidate_meta: &HardFilterMetadata`.
   - If `HardFilterMetadata` only contained `smoking` and `drinking`, candidate traits would be invisible during pre-filtering unless either:
     a. `HardFilterMetadata` carries candidate traits, ontology paths, and tags with `#[serde(default)]`, OR
     b. `candidate_meta.dynamic_dealbreakers` is checked alongside candidate tags/traits.
   - Preserving the 5-parameter public function signature of `matches_hard_filters` is mandatory because external tests (`challenger_dyn_backend_tests.rs`) call `HybridRagEngine::matches_hard_filters(&candidate_meta, age, gender, loc, &seeker_meta)` directly.

4. **Multi-Tier Dealbreaker Enforcement Strategy**:
   A dealbreaker `db` in `filter.dynamic_dealbreakers` must reject a candidate (`return false`) when:
   - **Tier 1 (Habit Status Cross-Check)**: `db` refers to smoking or drinking (e.g. `dim`, `label`, or `forbidden_value` contains "smok", "บุหรี่", "drink", "สุรา") and candidate's `smoking` or `drinking` habit status is `Regularly` (or `Socially` for smoking).
   - **Tier 2 (Candidate Dynamic Dealbreakers & Traits)**: Any entry in `candidate_meta.dynamic_dealbreakers` has a matching `ontology_path` (exact match or hierarchical parent/child e.g. `db_path == cand_path || cand_path.starts_with(db_path) || db_path.starts_with(cand_path)`), or a substring match on `forbidden_value` / `label` / `dimension` (length >= 2).
   - **Tier 3 (Candidate Ontology Paths)**: Candidate's self ontology paths (`candidate_ontology_paths`) match `db.ontology_path` or contain `db.forbidden_value`.
   - **Tier 4 (Candidate Tags)**: Any tag in `candidate_meta.candidate_tags` matches `db.forbidden_value` or any segment of `db.ontology_path` (e.g. tag `#cats` matches `lifestyle/pets/cats`).
   - **Tier 5 (Candidate Free-form Traits)**: Any trait in `candidate_meta.candidate_traits` contains `db.forbidden_value`.
   - **Tolerance Filter**: Only strict dealbreakers (`db.tolerance < 0.5`) trigger hard disqualification in `matches_hard_filters`. Flexible dealbreakers (`tolerance >= 0.5`) are soft constraints reserved for scoring penalties.

---

## 3. Caveats

1. **Read-Only Explorer Scope**: In adherence to explorer archetype rules, this report provides the full architectural design, concrete logic, and patch plan without modifying source code files.
2. **Subagent Division**: Sensitive attribute validation in `validate_persona` (`test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona`) belongs to Explorer 1 / Worker 1. This report focuses specifically on `matches_hard_filters` and candidate dealbreaker enforcement.

---

## 4. Conclusion & Precise Fix Specification

### 4.1 Target File 1: `backend/src/domain/rag_chunks.rs`

#### Change A: Add candidate self-metadata fields to `HardFilterMetadata` (lines 97–109)
```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct HardFilterMetadata {
    pub target_gender: Option<Gender>,
    pub min_age: Option<u8>,
    pub max_age: Option<u8>,
    pub location: Option<String>,
    pub max_distance_km: Option<f64>,
    pub intent: Option<Intent>,
    pub smoking: Option<HabitStatus>,
    pub drinking: Option<HabitStatus>,
    #[serde(default)]
    pub dynamic_dealbreakers: Vec<DynamicDealbreaker>,
    #[serde(default)]
    pub candidate_tags: Vec<String>,
    #[serde(default)]
    pub candidate_ontology_paths: Vec<String>,
    #[serde(default)]
    pub candidate_traits: Vec<String>,
}
```

#### Change B: Populate Candidate Metadata in `extract_hard_filter_metadata` (lines 424–440)
In `backend/src/domain/rag_chunks.rs`, append candidate self attributes into `meta`:
```rust
    // Extract candidate self ontology paths and traits for dealbreaker checking
    for attr in &persona.self_profile.discovered_attributes {
        if let Some(ref path) = attr.ontology_path {
            let p_clean = path.trim().to_lowercase();
            if !p_clean.is_empty() && !meta.candidate_ontology_paths.contains(&p_clean) {
                meta.candidate_ontology_paths.push(p_clean);
            }
        }
        let val = attr.value.trim().to_lowercase();
        if !val.is_empty() && !meta.candidate_traits.contains(&val) {
            meta.candidate_traits.push(val);
        }
        let label = attr.label.trim().to_lowercase();
        if !label.is_empty() && !meta.candidate_traits.contains(&label) {
            meta.candidate_traits.push(label);
        }
    }

    for aio in &persona.self_profile.lifestyle_aio {
        for path in &aio.ontology_path {
            let p_clean = path.trim().to_lowercase();
            if !p_clean.is_empty() && !meta.candidate_ontology_paths.contains(&p_clean) {
                meta.candidate_ontology_paths.push(p_clean);
            }
        }
    }

    for t in &persona.self_profile.traits {
        let val = t.value.trim().to_lowercase();
        if !val.is_empty() && !meta.candidate_traits.contains(&val) {
            meta.candidate_traits.push(val);
        }
    }
```

#### Change C: Synchronize tags in `decompose_user_profile` (lines 281–285)
```rust
pub fn decompose_user_profile(input: &UserProfileInput) -> Vec<ProfileChunk> {
    let mut meta = input.metadata.clone();
    for tag in &input.tags {
        let clean = tag.trim().to_lowercase();
        if !clean.is_empty() && !meta.candidate_tags.contains(&clean) {
            meta.candidate_tags.push(clean);
        }
    }
    // use meta for each chunk...
```

---

### 4.2 Target File 2: `backend/src/infrastructure/hybrid_rag.rs`

#### Exact Replacement for `matches_hard_filters` (lines 53–108)
```rust
    /// Checks if a candidate satisfies all strict hard-filter criteria
    pub fn matches_hard_filters(
        candidate_meta: &HardFilterMetadata,
        candidate_age: u8,
        candidate_gender: Gender,
        candidate_location: &str,
        filter: &HardFilterMetadata,
    ) -> bool {
        // Gender check
        if let Some(target_gender) = filter.target_gender {
            if !candidate_gender.matches(&target_gender) {
                return false;
            }
        }

        // Age check
        if let Some(min_age) = filter.min_age {
            if candidate_age < min_age {
                return false;
            }
        }
        if let Some(max_age) = filter.max_age {
            if candidate_age > max_age {
                return false;
            }
        }

        // Location check (case-insensitive substring)
        if let Some(ref loc) = filter.location {
            let filter_loc = loc.to_lowercase();
            let cand_loc = candidate_location.to_lowercase();
            if !cand_loc.contains(&filter_loc) && !filter_loc.contains(&cand_loc) {
                return false;
            }
        }

        // Smoking habit check
        if let Some(pref_smoke) = filter.smoking {
            if let Some(cand_smoke) = candidate_meta.smoking {
                if !cand_smoke.is_compatible_with(&pref_smoke) {
                    return false;
                }
            }
        }

        // Drinking habit check
        if let Some(pref_drink) = filter.drinking {
            if let Some(cand_drink) = candidate_meta.drinking {
                if !cand_drink.is_compatible_with(&pref_drink) {
                    return false;
                }
            }
        }

        // Dynamic dealbreakers check
        for db in &filter.dynamic_dealbreakers {
            // Strict rejection only applies when tolerance is low (< 0.5)
            if db.tolerance >= 0.5 {
                continue;
            }

            let db_forbidden = db.forbidden_value.trim().to_lowercase();
            let db_dim = db.dimension.trim().to_lowercase();
            let db_label = db.label.trim().to_lowercase();
            let db_path_norm = db.ontology_path.as_ref().map(|p| p.trim_matches('/').to_lowercase());

            // 1. Cross-check smoking/drinking habit status
            if (db_dim.contains("smok") || db_label.contains("บุหรี่") || db_forbidden.contains("สูบ"))
                && matches!(candidate_meta.smoking, Some(HabitStatus::Regularly | HabitStatus::Socially))
            {
                return false;
            }
            if (db_dim.contains("drink") || db_dim.contains("alcohol") || db_label.contains("ดื่ม") || db_label.contains("เหล้า") || db_forbidden.contains("ดื่ม"))
                && matches!(candidate_meta.drinking, Some(HabitStatus::Regularly))
            {
                return false;
            }

            // 2. Evaluate against candidate's dynamic dealbreakers
            for cand_db in &candidate_meta.dynamic_dealbreakers {
                // Ontology path matching
                if let (Some(ref db_path), Some(ref cand_path)) = (&db_path_norm, &cand_db.ontology_path) {
                    let cand_path_norm = cand_path.trim_matches('/').to_lowercase();
                    if !db_path.is_empty() && !cand_path_norm.is_empty() {
                        if db_path == &cand_path_norm
                            || db_path.starts_with(&format!("{}/", cand_path_norm))
                            || cand_path_norm.starts_with(&format!("{}/", db_path))
                        {
                            return false;
                        }
                    }
                }

                // Forbidden value / label matching
                if db_forbidden.chars().count() >= 2 {
                    let c_val = cand_db.forbidden_value.trim().to_lowercase();
                    let c_label = cand_db.label.trim().to_lowercase();
                    let c_dim = cand_db.dimension.trim().to_lowercase();

                    if (!c_val.is_empty() && (c_val.contains(&db_forbidden) || db_forbidden.contains(&c_val)))
                        || (!c_label.is_empty() && (c_label.contains(&db_forbidden) || db_forbidden.contains(&c_label)))
                    {
                        return false;
                    }
                }
            }

            // 3. Evaluate against candidate ontology paths
            for cand_path in &candidate_meta.candidate_ontology_paths {
                if let Some(ref db_path) = db_path_norm {
                    let cand_path_norm = cand_path.trim_matches('/').to_lowercase();
                    if !db_path.is_empty() && !cand_path_norm.is_empty() {
                        if db_path == &cand_path_norm
                            || db_path.starts_with(&format!("{}/", cand_path_norm))
                            || cand_path_norm.starts_with(&format!("{}/", db_path))
                        {
                            return false;
                        }
                    }
                }
                if db_forbidden.chars().count() >= 2 {
                    let cand_path_norm = cand_path.trim_matches('/').to_lowercase();
                    if cand_path_norm.contains(&db_forbidden) {
                        return false;
                    }
                }
            }

            // 4. Evaluate against candidate tags
            for tag in &candidate_meta.candidate_tags {
                let clean_tag = tag.trim_start_matches('#').trim().to_lowercase();
                if db_forbidden.chars().count() >= 2 {
                    let clean_forbidden = db_forbidden.trim_start_matches('#');
                    if clean_tag == clean_forbidden || clean_tag.contains(clean_forbidden) || clean_forbidden.contains(&clean_tag) {
                        return false;
                    }
                }
                if let Some(ref db_path) = db_path_norm {
                    for segment in db_path.split('/') {
                        let clean_seg = segment.trim();
                        if !clean_seg.is_empty() && clean_seg.chars().count() >= 2 && clean_tag == clean_seg {
                            return false;
                        }
                    }
                }
            }

            // 5. Evaluate against candidate traits
            for trait_val in &candidate_meta.candidate_traits {
                let t_norm = trait_val.trim().to_lowercase();
                if db_forbidden.chars().count() >= 2 && (t_norm.contains(&db_forbidden) || db_forbidden.contains(&t_norm)) {
                    return false;
                }
            }
        }

        true
    }
```

---

## 5. Verification Method

### 5.1 Test Execution Command
```bash
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate --nocapture
```

### 5.2 Dependents & Regression Verification Commands
```bash
# Verify hybrid_rag unit tests:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib hybrid_rag

# Verify two_prompt_flow integration tests:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow

# Verify RAG recall benchmark suite:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark
```

### 5.3 Invalidation Conditions
- If `test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate` fails or panics with `VULNERABILITY: Dynamic dealbreaker 'แมว' was completely ignored by matches_hard_filters!`.
- If candidates matching clean criteria without dealbreaker conflicts are falsely rejected by `matches_hard_filters`.
- If `rag_recall_benchmark` recall drops below 90%.
