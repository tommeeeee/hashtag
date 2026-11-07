# Adversarial Challenge Report: Backend Dynamic Persona Attributes, Dynamic Dealbreakers & Query Planner

**Agent Identity**: `teamwork_challenger_dyn_1`  
**Role**: Empirical Adversarial Challenger (Milestone 2 Iteration 2)  
**Date**: 2026-11-06  
**Final Verdict**: `REJECT`

---

## 1. Observation

### Exact Codebase Observations & Verbatim Code References

1. **Vulnerability 1: Prohibited Sensitive Attributes Bypass `validate_persona` via `discovered_attributes`**:
   - File: `backend/src/domain/persona.rs` lines 1725–1744:
     ```rust
     fn allowed(attribute: &str) -> bool {
         let a = attribute.trim();
         if a.is_empty() || a.chars().count() > 100 {
             return false;
         }
         let lower = a.to_lowercase();
         if lower.starts_with("inferred_")
             || lower.contains("income")
             || lower.contains("salary")
             || lower.contains("net_worth")
             || lower.contains("religion")
             || lower.contains("ethnicity")
             || lower.contains("caste")
             || lower.contains("medical")
             || lower.contains("disease")
             || lower.contains("sexual_orientation")
         {
             return false;
         }
         true
     }
     ```
   - In `backend/src/domain/persona.rs` lines 2150–2173 (Self Profile discovered attributes validation):
     ```rust
     // Open-ended discovered attributes validation (Self)
     for attr in &p.discovered_attributes {
         if source_has(partner_prompt, &attr.evidence) && !source_has(self_prompt, &attr.evidence) {
             return Err(
                 "Preference ownership violation: partner narrative evidence found in self profile"
                     .into(),
             );
         }
         if !attr.evidence.is_empty() && !source_has(self_prompt, &attr.evidence) {
             return Err(
                 "Trait requires bounded confidence and evidence owned by the self narrative".into(),
             );
         }
         if attr.evidence.chars().count() > 600 {
             return Err("Trait evidence is too long".into());
         }
         if !attr.confidence.is_finite() || !(0.0..=1.0).contains(&attr.confidence) {
             return Err(
                 "Trait requires bounded confidence and evidence owned by the self narrative".into(),
             );
         }
         if attr.value.trim().is_empty() || attr.label.trim().is_empty() {
             return Err("Discovered attribute requires non-empty label and value".into());
         }
     }
     ```
   - In `backend/src/domain/persona.rs` lines 2327–2350 (Partner Preferences discovered attributes validation):
     Identical logic as above — `allowed()` is NEVER invoked on `attr.label` or `attr.dimension`.
   - In contrast, `allowed()` is ONLY invoked on legacy fields:
     - Line 2177: `if !allowed(&t.attribute) { return Err("Unsupported trait attribute".into()); }`
     - Line 2356: `if !allowed(&c.attribute) ...`
   - **Empirical Execution Result**:
     Running `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_adversarial_sensitive_attributes_in_discovered_attributes --nocapture`:
     ```text
     >>> Result for label='income' in discovered_attributes: Ok(())
     >>> Result for label='religion' in discovered_attributes: Ok(())
     >>> Result for label='caste' in discovered_attributes: Ok(())
     >>> Result for label='sexual_orientation' in discovered_attributes: Ok(())
     >>> Result for dimension='income' in discovered_attributes: Ok(())
     >>> Result for label='inferred_income' in discovered_attributes: Ok(())
     ```
     Running oracle test `test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona`:
     ```text
     thread 'test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona' panicked at tests/challenger_dyn_backend_tests.rs:503:9:
     VULNERABILITY: Sensitive attribute 'income' was accepted in discovered_attributes!
     ```

2. **Vulnerability 2: `DynamicDealbreaker` in `HardFilterMetadata` Is Dead Data and Unenforced in Candidate Filtering**:
   - File: `backend/src/domain/rag_chunks.rs` lines 88–95:
     ```rust
     #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
     pub struct DynamicDealbreaker {
         pub dimension: String,
         pub label: String,
         pub forbidden_value: String,
         pub ontology_path: Option<String>,
         pub tolerance: f32,
     }
     ```
   - File: `backend/src/domain/rag_chunks.rs` lines 437–445:
     ```rust
     if attr.filter_type == AttributeFilterType::Dealbreaker {
         meta.dynamic_dealbreakers.push(DynamicDealbreaker {
             dimension: attr.dimension.clone(),
             label: attr.label.clone(),
             forbidden_value: attr.value.clone(),
             ontology_path: attr.ontology_path.clone(),
             tolerance: 0.0,
         });
     }
     ```
   - File: `backend/src/infrastructure/hybrid_rag.rs` lines 54–108:
     ```rust
     pub fn matches_hard_filters(
         candidate_meta: &HardFilterMetadata,
         candidate_age: u8,
         candidate_gender: Gender,
         candidate_location: &str,
         filter: &HardFilterMetadata,
     ) -> bool {
         // Gender check
         ...
         // Age check
         ...
         // Location check
         ...
         // Smoking habit check
         ...
         // Drinking habit check
         ...
         true
     }
     ```
     `matches_hard_filters` completely ignores `filter.dynamic_dealbreakers`.
   - **Empirical Execution Result**:
     Running oracle test `test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate`:
     ```text
     thread 'test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate' panicked at tests/challenger_dyn_backend_tests.rs:606:5:
     VULNERABILITY: Dynamic dealbreaker 'แมว' was completely ignored by matches_hard_filters!
     ```

3. **Vulnerability 3: Schema v3 Personas with Pure `discovered_attributes` Produce 0% Match and Empty Components in `score_pair`**:
   - File: `backend/src/domain/persona.rs` lines 2732–2744:
     ```rust
     let forward = direction(
         &viewer.partner_preferences.criteria,
         &viewer.partner_preferences.dealbreakers,
         &candidate.self_profile,
         "you_to_them",
     )?;
     ...
     ```
     `direction()` only iterates over `viewer.partner_preferences.criteria`. It never inspects `partner_preferences.discovered_attributes`.
   - In `backend/src/application/usecases/persona.rs` lines 146–158:
     ```rust
     let Some(score) = score_pair(&viewer, &candidate) else {
         continue;
     };
     let tier = score.tier.clone();
     ...
     if tier == "primary" {
         primary.push(value);
     } else if tier == "also_like" {
         also.push(value);
     }
     ```
   - **Empirical Execution Result**:
     When two users have pure Schema v3 personas, `score_pair` returns:
     ```text
     >>> score_pair result for schema v3 personas: Some(PairScore { match_percent: 0.0, forward_percent: 0.0, reverse_percent: 0.0, coverage: 0.0, reason: "More preference evidence is needed to assess both directions; no reciprocal preference was assumed.", components: [], thresholds: ScoreThresholds { primary: 70.0, also_like: 40.0 }, tier: "below_threshold" })
     ```
     Tier is `"below_threshold"`, causing all candidates to be dropped and leaving candidate match pools empty.

4. **Robust Implementations Verified**:
   - `ontology_path_to_hashtags`: Correctly decomposes hierarchical paths (`lifestyle/sports/outdoor/climbing` -> `["#climbing", "#outdoor", "#sports", "#lifestyle"]`), handles Thai Unicode diacritics (`#กาแฟดริป`, `#อาหารและเครื่องดื่ม`), empty segments, and leading `#`.
   - `QueryPlanner::plan_from_persona`: Generates all 4 aspect sub-queries dynamically with dynamic weights and expanded tags from ontology paths without hardcoded synonym maps.
   - Schema v3 JSON round-trip: Serde serialization and deserialization cleanly round-trips open-ended attributes.
   - Non-finite confidence checks: `validate_persona` correctly rejects `NaN`, negative confidence, and confidence > 1.0.

---

## 2. Logic Chain

1. **Mandate on Sensitive Inferences**:
   - The user and parent explicitly mandated: *"ensure sensitive inferences (income, religion, caste, sexual orientation) are strictly rejected"* and *"Verify that prohibited sensitive attributes (income, salary, religion, caste, sexual orientation, etc.) are strictly rejected by validate_persona"*.
   - In Observation 1, the worker modified `allowed()` to check these prohibited strings. However, `validate_persona` only invokes `allowed()` on legacy `traits: Vec<EvidenceTrait>` and `criteria: Vec<Criterion>`.
   - When extracting or deserializing into Schema v3 `discovered_attributes`, `validate_persona` allows attributes with `label: "income"`, `label: "salary"`, `label: "religion"`, `label: "caste"`, `label: "sexual_orientation"`, and `label: "inferred_income"` without error (`Ok(())`).
   - Therefore, the safety constraint is empirically broken in the primary dynamic attribute pathway.

2. **Mandate on Dynamic Dealbreakers**:
   - The user mandated: *"Dealbreakers must be enforced dynamically"* and *"Verify that dynamic dealbreakers in HardFilterMetadata correctly flag conflicts when matched against candidate profile values."*
   - In Observation 2, `extract_hard_filter_metadata` populates `meta.dynamic_dealbreakers`.
   - However, `HybridRagEngine::matches_hard_filters` contains no code checking `filter.dynamic_dealbreakers`.
   - In Observation 2's empirical test, a seeker with a dynamic dealbreaker against `แมว` (cats) evaluates a candidate who has `แมว` as an explicit dealbreaker/trait; `matches_hard_filters` returns `true`, allowing the candidate through as a match.
   - Therefore, dynamic dealbreakers are dead metadata and fail to enforce exclusion.

3. **Mandate on Reciprocal Candidate Matching for Schema v3**:
   - In Observation 3, `score_pair` in `domain/persona.rs` only computes forward and reverse alignment from `partner_preferences.criteria`.
   - If a user has only dynamic `discovered_attributes`, `criteria` is empty, leading to `forward.total == 0.0`, `match_percent: 0.0`, and `tier: "below_threshold"`.
   - Because `application/usecases/persona.rs` drops candidates with `below_threshold`, end-to-end matching returns 0 candidates for pure Schema v3 profiles.

---

## 3. Caveats

1. **Live Gemini Network Execution**:
   - Live network calls against Google AI Studio (`https://generativelanguage.googleapis.com/v1beta/openai`) were not tested because no live API key was provided in the development environment. Mock provider fixtures (`mali_thai_creative.json`, `arun_tech_nomad.json`) were verified instead.
2. **Review-Only Constraint**:
   - Under Teamwork and Challenger constraints, Challengers must NOT modify implementation code to patch bugs. These vulnerabilities are documented with exact file and line references for the backend worker to resolve.

---

## 4. Conclusion & Verdict

**Final Verdict**: `REJECT`

**Reasoning**:
While the query planner and ontology hashtag extraction are well implemented and free of static synonym maps, the backend has two critical flaws:
1. **Security & Privacy Violation**: Prohibited sensitive inferences (income, salary, religion, caste, sexual orientation, inferred_*) are admitted without rejection by `validate_persona` when placed in `discovered_attributes`.
2. **Feature Non-Enforcement**: Dynamic dealbreakers in `HardFilterMetadata` are completely ignored during hybrid RAG hard filtering in `matches_hard_filters`.
3. **Scoring Incompatibility**: Schema v3 personas using `discovered_attributes` result in 0% match percent in `score_pair`.

### Recommended Mitigations for Backend Worker:
1. In `backend/src/domain/persona.rs` (`validate_persona`), add sensitivity validation in the `discovered_attributes` loops for both SelfProfile and PartnerPreferences:
   ```rust
   for attr in &p.discovered_attributes {
       if !allowed(&attr.label) || !allowed(&attr.dimension) {
           return Err("Prohibited sensitive or inferred attribute".into());
       }
       ...
   }
   ```
2. In `backend/src/infrastructure/hybrid_rag.rs` (`matches_hard_filters`) and/or `HardFilterMetadata`:
   Implement dynamic dealbreaker evaluation against candidate chunks/metadata. For example, reject candidates if candidate tags, raw text, or candidate discovered attributes match any `forbidden_value` in `filter.dynamic_dealbreakers`.
3. In `backend/src/domain/persona.rs` (`score_pair` / `direction`):
   Synthesize or iterate `discovered_attributes` in `direction()` when evaluating candidate compatibility so that Schema v3 preferences score reciprocal compatibility without relying solely on legacy `criteria`.

---

## 5. Verification Method

To independently verify all findings and reproduce the failures:

```bash
# 1. Run empirical challenger adversarial test suite:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests

# 2. Specifically reproduce sensitive attribute leak:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona --nocapture

# 3. Specifically reproduce dynamic dealbreaker non-enforcement:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_oracle_dynamic_dealbreaker_must_exclude_conflicting_candidate --nocapture

# 4. Specifically reproduce 0% score_pair in schema v3:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_adversarial_score_pair_with_schema_v3_discovered_attributes --nocapture
```

### Invalidation Conditions
- `validate_persona` rejects `DiscoveredAttribute` where `label` or `dimension` contains "income", "salary", "religion", "caste", "sexual_orientation", or starts with "inferred_".
- `matches_hard_filters` evaluates `dynamic_dealbreakers` and rejects candidates matching forbidden dealbreaker values.
- `score_pair` calculates positive non-zero compatibility from `discovered_attributes` between compatible Schema v3 personas.
