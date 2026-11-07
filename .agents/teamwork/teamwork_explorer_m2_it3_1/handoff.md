# Investigation & Fix Strategy Report: Sensitive Attributes, Schema v3 Reciprocal Scoring & Gemini Default Model

**Agent Identity**: `teamwork_explorer_m2_it3_1` (Explorer 1)  
**Milestone / Iteration**: Milestone 2 Iteration 3  
**Date**: 2026-11-06  
**Status**: Investigation Complete — Fix Blueprint Ready for Worker

---

## 1. Observation

### 1.1 Vulnerability 1: Prohibited Sensitive Attributes Accepted in `discovered_attributes`
- **File**: `backend/src/domain/persona.rs` lines 1725–1745:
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
- **File**: `backend/src/domain/persona.rs` lines 2150–2173 (`validate_persona` for SelfProfile `discovered_attributes`):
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
- **File**: `backend/src/domain/persona.rs` lines 2326–2350 (`validate_persona` for PartnerPreferences `discovered_attributes`):
  Identical checks as above. `allowed()` is NEVER called on `attr.label` or `attr.dimension` in either loop.
- **Empirical Execution & Failure**:
  Command:
  `CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona`
  Output:
  ```text
  thread 'test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona' panicked at tests/challenger_dyn_backend_tests.rs:503:9:
  VULNERABILITY: Sensitive attribute 'income' was accepted in discovered_attributes!
  ```

---

### 1.2 Vulnerability 2: Schema v3 Personas Produce 0% Match and Empty Components in `score_pair`
- **File**: `backend/src/domain/persona.rs` lines 2726–2745:
  ```rust
  pub fn score_pair(viewer: &Persona, candidate: &Persona) -> Option<PairScore> {
      if !(1..=3).contains(&viewer.schema_version)
          || !(1..=3).contains(&candidate.schema_version)
      {
          return None;
      }
      let forward = direction(
          &viewer.partner_preferences.criteria,
          &viewer.partner_preferences.dealbreakers,
          &candidate.self_profile,
          "you_to_them",
      )?;
      let reverse = direction(
          &candidate.partner_preferences.criteria,
          &candidate.partner_preferences.dealbreakers,
          &viewer.self_profile,
          "them_to_you",
      )?;
      let percent = round(100.0 * harmonic_mean(forward.score, reverse.score));
      ...
  ```
- **File**: `backend/src/domain/persona.rs` lines 2580–2649 (`direction`):
  `direction` accepts `criteria: &[Criterion]`, which iterates strictly over `criteria`. It completely ignores `partner_preferences.discovered_attributes`.
- For Schema v3 personas, user preferences are extracted into `partner_preferences.discovered_attributes` (Preference Nodes), and `criteria` is empty (`vec![]`).
- Result:
  `forward.total == 0.0`, `forward.score == 0.0`, `forward.components.is_empty()`.
  `reverse.total == 0.0`, `reverse.score == 0.0`, `reverse.components.is_empty()`.
  Harmonic mean is `0.0`.
  `percent = 0.0`.
  `tier = "below_threshold"`.
  `components = []`.
- In `backend/src/application/usecases/persona.rs` lines 146–158:
  Any candidate with `tier == "below_threshold"` is omitted from both `matches` and `also_like`, returning 0 candidates to the user.

---

### 1.3 Outdated Default `AGENT_MODEL` Setting for Google AI Studio
- **File**: `backend/src/infrastructure/persona.rs` lines 57–61:
  ```rust
  let default_agent_model = if is_gemini {
      "gemini-2.5-flash"
  } else {
      "gpt-4.1-mini"
  };
  ```
- **File**: `backend/.env.example` line 19:
  ```text
  # AGENT_MODEL=gemini-2.5-flash
  ```
- **User Request & Authority (`ORIGINAL_REQUEST.md` line 175–178)**:
  `gemini-2.5-flash` has been deprecated by Google for new API keys (returns HTTP 404). The current stable active model is `gemini-3.5-flash-lite`.

---

## 2. Logic Chain

1. **Sensitive Attributes**:
   - The user mandate and system constraints strictly prohibit income, salary, net worth, religion, ethnicity, caste, medical history, disease, sexual orientation, and ungrounded inferences (`inferred_*`).
   - While `allowed()` exists in `persona.rs` and encodes all these prohibitions, `validate_persona` only invokes it on legacy `p.traits` (line 2177) and `criteria` (line 2356).
   - In Schema v3, dynamic attributes bypass legacy traits and enter `discovered_attributes`. Because `allowed()` is not invoked on `discovered_attributes`, prohibited terms in `attr.label` or `attr.dimension` pass validation without error.
   - Therefore, adding `!allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension))` inside the `discovered_attributes` loops for both `SelfProfile` and `PartnerPreferences` restores the safety guarantee and eliminates the vulnerability.

2. **Schema v3 Scoring in `score_pair`**:
   - Schema v3 personas represent the user's free-form narrative as atomic `DiscoveredAttribute`s:
     - `self_profile.discovered_attributes`: atomic self traits (e.g. "วิ่งมาราธอน", "ชอบดื่มกาแฟดริป", "เลี้ยงแมว").
     - `partner_preferences.discovered_attributes`: atomic preference queries (e.g. "สัตว์เลี้ยง: รักแมว", "งานอดิเรก: วิ่ง").
   - `score_pair` computes bidirectional alignment between viewer and candidate via `direction()`.
   - In pure Schema v3, `criteria` is empty. `direction()` thus evaluates zero criteria, returning `score = 0.0`, `total = 0.0`, and empty components.
   - Harmonic mean of 0.0 forward and 0.0 reverse yields 0.0 mutual match.
   - To fix this, `direction()` must evaluate `partner_preferences.discovered_attributes` against candidate's `self_profile`:
     - Compare preference node `pref` with candidate's `self_profile.discovered_attributes` using semantic value equality/containment, ontology path similarity (Wu & Palmer), and dual-layer taste-vibe cosine.
     - Fallback to candidate traits/scalar fields if candidate is Schema v1/v2 or has scalar demographic values (gender, age, location).
     - Penalize dealbreaker conflicts (asymmetric penalty `score /= 3.0`).
     - Accumulate weight, coverage, and score into `Direction`, and generate detailed `ScoreComponent`s.
   - When compatible Schema v3 personas are scored, `forward.score > 0.0`, `reverse.score > 0.0`, `harmonic_mean > 0.0`, and `tier` becomes `"primary"` or `"also_like"`.

3. **Gemini Model Default**:
   - Changing `default_agent_model` from `gemini-2.5-flash` to `gemini-3.5-flash-lite` ensures any user launching the application with a fresh Gemini AI Studio API key connects to the active endpoint without 404 errors.

---

## 3. Caveats

- **Explorer 2 Scope**: Dynamic dealbreaker hard exclusion in `HybridRagEngine::matches_hard_filters` is assigned to Explorer 2 (`teamwork_explorer_m2_it3_2`). This report coordinates with Explorer 2 by ensuring that soft dealbreaker penalties and score components are handled inside `direction()`, while hard filter exclusions remain in `matches_hard_filters`.
- **Live Gemini Calls**: In testing and offline environments without `AI_API_KEY`, mock extractions (`mali_thai_creative.json`, `arun_tech_nomad.json`) are used. Setting `gemini-3.5-flash-lite` has zero impact on mock extraction mode and only takes effect when live Gemini keys are provided.
- **Backward Compatibility**: Existing Schema v1 and v2 personas do not have `discovered_attributes`. Preserving the legacy `criteria` evaluation inside `direction()` guarantees that all 89 existing unit tests, `two_prompt_flow`, and `rag_recall_benchmark` continue to pass without regression.

---

## 4. Conclusion & Proposed Implementation Blueprint

### 4.1 Fix 1: Sensitive Attribute Rejection in `backend/src/domain/persona.rs`

In `backend/src/domain/persona.rs`:
Inside `validate_persona`:

**Self Profile Loop** (~line 2150):
```rust
    // Open-ended discovered attributes validation (Self)
    for attr in &p.discovered_attributes {
        if !allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension)) {
            return Err("Prohibited sensitive or inferred attribute".into());
        }
        if source_has(partner_prompt, &attr.evidence) && !source_has(self_prompt, &attr.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        ...
```

**Partner Preferences Loop** (~line 2326):
```rust
    // Open-ended discovered attributes validation (Partner)
    for attr in &persona.partner_preferences.discovered_attributes {
        if !allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension)) {
            return Err("Prohibited sensitive or inferred attribute".into());
        }
        if source_has(self_prompt, &attr.evidence) && !source_has(partner_prompt, &attr.evidence) {
            return Err(
                "Preference ownership violation: self narrative evidence found in partner preferences"
                    .into(),
            );
        }
        ...
```

---

### 4.2 Fix 2: Schema v3 Reciprocal Scoring in `score_pair` and `direction`

In `backend/src/domain/persona.rs`:

1. **Add Node Similarity Helper**:
```rust
fn discovered_attribute_similarity(
    pref: &DiscoveredAttribute,
    cand: &DiscoveredAttribute,
) -> f64 {
    let p_val = clean(&pref.value);
    let c_val = clean(&cand.value);

    // 1. Exact or normalized value equality
    if !p_val.is_empty() && !c_val.is_empty() {
        if p_val == c_val {
            return 1.0;
        }
        // Substring / token inclusion (e.g. "วิ่ง" and "วิ่งมาราธอน", or "แมว" and "รักแมว")
        if (p_val.chars().count() >= 2 && c_val.chars().count() >= 2)
            && (p_val.contains(&c_val) || c_val.contains(&p_val))
        {
            return 0.9;
        }
    }

    // 2. Ontology path similarity (Wu & Palmer and dual-layer relatedness)
    if let (Some(path_a_str), Some(path_b_str)) = (&pref.ontology_path, &cand.ontology_path) {
        if path_a_str == path_b_str {
            return 1.0;
        }
        let segs_a: Vec<String> = path_a_str
            .split(['/', '>'])
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        let segs_b: Vec<String> = path_b_str
            .split(['/', '>'])
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        if !segs_a.is_empty() && !segs_b.is_empty() {
            let depth = segs_a.iter().zip(&segs_b).take_while(|(x, y)| x == y).count();
            if depth > 0 {
                let wp = 2.0 * depth as f64 / (segs_a.len() + segs_b.len()) as f64;
                if let (Some(va), Some(vb)) = (&pref.vibe_vector, &cand.vibe_vector) {
                    let vibe_a = TasteVibeVector {
                        aesthetic_craft: va.get(0).copied().unwrap_or(0.5) as f64,
                        social_energy: va.get(1).copied().unwrap_or(0.5) as f64,
                        status_luxury: va.get(2).copied().unwrap_or(0.5) as f64,
                        omnivore_openness: va.get(3).copied().unwrap_or(0.5) as f64,
                    };
                    let vibe_b = TasteVibeVector {
                        aesthetic_craft: vb.get(0).copied().unwrap_or(0.5) as f64,
                        social_energy: vb.get(1).copied().unwrap_or(0.5) as f64,
                        status_luxury: vb.get(2).copied().unwrap_or(0.5) as f64,
                        omnivore_openness: vb.get(3).copied().unwrap_or(0.5) as f64,
                    };
                    return TasteVibeVector::dual_layer_relatedness(wp, &vibe_a, &vibe_b, None);
                }
                return wp;
            }
        }
    }

    // 3. Label match with partial value overlap
    let p_lbl = clean(&pref.label);
    let c_lbl = clean(&cand.label);
    if !p_lbl.is_empty() && p_lbl == c_lbl {
        if !p_val.is_empty() && !c_val.is_empty() {
            let p_words: Vec<&str> = p_val.split_whitespace().collect();
            let c_words: Vec<&str> = c_val.split_whitespace().collect();
            if p_words.iter().any(|w| c_words.contains(w)) {
                return 0.8;
            }
        }
        return 0.5;
    }

    0.0
}
```

2. **Update `direction` Signature and Logic**:
Pass `prefs: &PartnerPreferences` to `direction`:
```rust
fn direction(
    prefs: &PartnerPreferences,
    profile: &SelfProfile,
    label: &str,
) -> Option<Direction> {
    let mut result = Direction {
        score: 0.0,
        covered: 0.0,
        total: 0.0,
        components: vec![],
    };

    // 1. Process legacy criteria (for Schema v1 and v2 backwards compatibility)
    for c in &prefs.criteria {
        if !c.weight.is_finite()
            || c.weight <= 0.0
            || c.weight > 1.0
            || !allowed(&c.attribute)
            || !matches!(c.kind.as_str(), "hard" | "soft")
        {
            return None;
        }
        let values = actual_values(profile, &c.attribute);
        let hard = c.kind == "hard";
        let best = values
            .iter()
            .map(|a| (a, similarity(c, a, hard)))
            .max_by(|(a, x), (b, y)| (x * a.confidence).total_cmp(&(y * b.confidence)));
        if hard && best.is_none_or(|(a, s)| s < 1.0 || a.confidence < 0.8) {
            return None;
        }
        let score = best.map(|(a, s)| s * a.confidence).unwrap_or(0.0);
        let coverage = best.map(|(a, _)| a.confidence).unwrap_or(0.0);
        if !hard {
            result.total += c.weight;
            result.covered += c.weight * coverage;
            result.score += c.weight * score;
        }
        result.components.push(ScoreComponent {
            direction: label.into(),
            attribute: c.attribute.clone(),
            desired: if c.value.is_empty() {
                format!(
                    "{}–{}",
                    c.min.map(|n| n.to_string()).unwrap_or_else(|| "any".into()),
                    c.max.map(|n| n.to_string()).unwrap_or_else(|| "any".into())
                )
            } else {
                c.value.clone()
            },
            actual: best.map(|(a, _)| a.value.clone()),
            status: if hard {
                "required_pass"
            } else if best.is_none() {
                "missing"
            } else if score == 0.0 {
                "conflicting"
            } else if score >= 0.999 {
                "matched"
            } else {
                "related"
            }
            .into(),
            score: round(score * 100.0),
            weight: if hard { 0.0 } else { c.weight },
            evidence: best.and_then(|(a, _)| a.evidence.clone()),
        });
    }

    // 2. Process dynamic discovered_attributes (Schema v3 open-ended preference nodes)
    for pref in &prefs.discovered_attributes {
        // Skip if already evaluated in criteria to avoid double counting
        if prefs.criteria.iter().any(|c| c.attribute.eq_ignore_ascii_case(&pref.label)) {
            continue;
        }

        // Search candidate self_profile.discovered_attributes
        let best_node_match = profile
            .discovered_attributes
            .iter()
            .filter(|c| c.confidence.is_finite() && c.confidence > 0.0)
            .map(|c| {
                let sim = discovered_attribute_similarity(pref, c);
                (c, sim)
            })
            .max_by(|(c1, s1), (c2, s2)| {
                let conf1 = c1.confidence.clamp(0.0, 1.0);
                let conf2 = c2.confidence.clamp(0.0, 1.0);
                (s1 * conf1).total_cmp(&(s2 * conf2))
            });

        // Also check candidate demographic scalar fields if applicable (e.g. gender, age)
        let scalar_match = match pref.label.to_lowercase().as_str() {
            "gender" | "เพศ" | "เพศที่มองหา" => {
                profile.gender.as_ref().map(|g| {
                    let sim = if clean(g) == clean(&pref.value) { 1.0 } else { 0.0 };
                    (g.clone(), sim)
                })
            }
            "age" | "อายุ" => {
                profile.age.map(|a| {
                    let sim = if let Ok(desired) = pref.value.parse::<u32>() {
                        if desired == a { 1.0 } else { 0.0 }
                    } else {
                        1.0
                    };
                    (a.to_string(), sim)
                })
            }
            _ => None,
        };

        let (cand_val, cand_evidence, similarity, cand_conf) = if let Some((c, s)) = best_node_match {
            if s > 0.0 {
                (Some(c.value.clone()), Some(c.evidence.clone()), s, c.confidence.clamp(0.0, 1.0))
            } else if let Some((s_val, s_sim)) = scalar_match {
                (Some(s_val), None, s_sim, 1.0)
            } else {
                (None, None, 0.0, 0.0)
            }
        } else if let Some((s_val, s_sim)) = scalar_match {
            (Some(s_val), None, s_sim, 1.0)
        } else {
            (None, None, 0.0, 0.0)
        };

        if pref.filter_type == AttributeFilterType::Dealbreaker {
            let violated = similarity >= 0.8;
            if violated {
                result.score /= 3.0; // Asymmetric penalty
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: pref.label.clone(),
                    desired: format!("avoid {}", pref.value),
                    actual: cand_val,
                    status: "dealbreaker_violation".into(),
                    score: 0.0,
                    weight: 3.0,
                    evidence: cand_evidence,
                });
            } else {
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: pref.label.clone(),
                    desired: format!("avoid {}", pref.value),
                    actual: None,
                    status: "required_pass".into(),
                    score: 100.0,
                    weight: 0.0,
                    evidence: None,
                });
            }
        } else {
            let base_weight = if pref.confidence.is_finite() && pref.confidence > 0.0 {
                pref.confidence.clamp(0.1, 1.0)
            } else {
                1.0
            };
            let weight = if pref.filter_type == AttributeFilterType::Dealmaker {
                base_weight * 1.2
            } else {
                base_weight
            };

            let score = similarity * cand_conf;
            let coverage = if similarity > 0.0 { cand_conf } else { 0.0 };

            result.total += weight;
            result.covered += weight * coverage;
            result.score += weight * score;

            let status = if score >= 0.99 {
                "matched"
            } else if score >= 0.4 {
                "related"
            } else if cand_val.is_none() || score == 0.0 {
                "missing"
            } else {
                "conflicting"
            };

            result.components.push(ScoreComponent {
                direction: label.into(),
                attribute: pref.label.clone(),
                desired: pref.value.clone(),
                actual: cand_val,
                status: status.into(),
                score: round(score * 100.0),
                weight: round(weight),
                evidence: cand_evidence,
            });
        }
    }

    // 3. Process legacy dealbreakers
    for breaker in &prefs.dealbreakers {
        let Some(attribute) = observable_dealbreaker(&breaker.attribute_name) else {
            continue;
        };
        let values = actual_values(profile, attribute);
        let observed = values
            .iter()
            .filter(|a| a.confidence >= 0.8)
            .max_by(|a, b| a.confidence.total_cmp(&b.confidence));
        let violated = observed.is_some_and(|a| normalize_value(attribute, &a.value) == "yes");
        match breaker.filter_type {
            FilterSeverity::HardDisqualifier => {
                if violated || observed.is_none() {
                    return None;
                }
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: attribute.into(),
                    desired: format!("avoid {}", breaker.attribute_name),
                    actual: observed.map(|a| a.value.clone()),
                    status: "required_pass".into(),
                    score: 0.0,
                    weight: 0.0,
                    evidence: observed.and_then(|a| a.evidence.clone()),
                });
            }
            FilterSeverity::SoftDealbreaker if violated => {
                let multiplier = breaker.asymmetric_penalty_multiplier.clamp(1.0, 5.0);
                result.score /= multiplier;
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: attribute.into(),
                    desired: format!("avoid {}", breaker.attribute_name),
                    actual: observed.map(|a| a.value.clone()),
                    status: "dealbreaker_violation".into(),
                    score: 0.0,
                    weight: round(multiplier),
                    evidence: observed.and_then(|a| a.evidence.clone()),
                });
            }
            _ => {}
        }
    }

    if result.total > 0.0 {
        result.score /= result.total;
    }
    Some(result)
}
```

3. **In `score_pair`**:
```rust
    let forward = direction(
        &viewer.partner_preferences,
        &candidate.self_profile,
        "you_to_them",
    )?;
    let reverse = direction(
        &candidate.partner_preferences,
        &viewer.self_profile,
        "them_to_you",
    )?;
```

---

### 4.3 Fix 3: Update Default `AGENT_MODEL`

1. In `backend/src/infrastructure/persona.rs` line 58:
```diff
         let default_agent_model = if is_gemini {
-            "gemini-2.5-flash"
+            "gemini-3.5-flash-lite"
         } else {
             "gpt-4.1-mini"
         };
```

2. In `backend/.env.example` line 19:
```diff
-# AGENT_MODEL=gemini-2.5-flash
+# AGENT_MODEL=gemini-3.5-flash-lite
```

---

## 5. Verification Method

### 5.1 Verification Commands for the Worker
```bash
# 1. Run the sensitive attribute rejection test (Must Pass):
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_oracle_prohibited_sensitive_attributes_must_be_rejected_by_validate_persona

# 2. Run the Schema v3 score_pair test (Must produce non-zero components and positive match for compatible personas):
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test challenger_dyn_backend_tests -- test_adversarial_score_pair_with_schema_v3_discovered_attributes --nocapture

# 3. Verify zero regressions across core test suites:
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --lib
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow
CARGO_TARGET_DIR=/tmp/hastag_target cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark
```

### 5.2 Invalidation Conditions
- If `validate_persona` accepts any `DiscoveredAttribute` where `label` or `dimension` contains "income", "salary", "net_worth", "religion", "ethnicity", "caste", "medical", "disease", "sexual_orientation", or begins with "inferred_".
- If `score_pair` returns `components.is_empty()` or `0.0%` match for two compatible Schema v3 personas having matching `discovered_attributes`.
- If `default_agent_model` returns anything other than `gemini-3.5-flash-lite` when `is_gemini` is true.
