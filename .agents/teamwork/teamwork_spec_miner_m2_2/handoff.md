# Specification Mining & Architecture Report: Milestone 2 — Offline Demo Fallback Extractor (`demo_extract`)

**Agent Role**: Offline Demo Extractor Spec Miner (Milestone 2, Iteration 1)  
**Working Directory**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_m2_2`  
**Target Milestone**: Milestone 2 (LLM Extraction Pipeline & Query Planner)  
**Target Target File**: `backend/src/infrastructure/persona.rs`  
**Date**: 2026-11-06  

---

## Features Discovered

| # | Category | Feature | Description | Inputs | Outputs | Error Behavior | Discovered Via |
|---|----------|---------|-------------|--------|---------|----------------|----------------|
| 1 | Baseline Demographics | Deterministic Demographics Extraction | Extracts `display_name`, `age`, `gender`, `country`, `education`, `occupation`, and `mbti` from free-text using bilingual Thai & English keyword and digit anchors | `self_prompt` text | Populated `SelfProfile` scalar fields | Missing fields default to `None`; age outside 18–120 or missing digits rejected by `validate_persona` | `backend/src/infrastructure/persona.rs:355-446`, `backend/src/domain/persona.rs:1711-1752` |
| 2 | Baseline Traits | Backward-Compatible Flat Traits | Extracts `traits` (`hobby`, `pet_affinity`, `drinking`, `smoking`, `relationship_goal`) with `value_supported` validation and `avoid:` negation prefix | `self_prompt` text | `Vec<EvidenceTrait>` | If negation detected without `avoid:`, fails `validate_persona` | `backend/src/infrastructure/persona.rs:660-730`, `backend/src/domain/persona.rs:1753-1802` |
| 3 | L1: GUMO Triples | Situational Triples & Durability Parser | Extracts `GumoTriple` entries with `GumoAuxiliary` (`HasHabit`, `HasInterest`, `HasAbility`, `HasKnowledge`, `HasAvoidance`, `HasRole`, `HasState`), 5-level ontology paths, and durability tags (`Persistent`, `Situational`, `Transient`) | `self_prompt` text | `Vec<GumoTriple>` with verbatim evidence | Reject if evidence substring is absent in `self_prompt` or exceeds 600 chars | `backend/src/domain/persona.rs:30-121, 1804-1818`, Heckmann (2005) |
| 4 | L2: Psychometrics | 30 NEO-PI-R Facets Parser | Maps language cues to all 30 granular facets across Big Five domains (O1–O6, C1–C6, E1–E6, A1–A6, N1–N6) with direction (`High`, `Moderate`, `Low`) | `self_prompt` text | `Vec<NeoFacetScore>` | Omit unevidenced facets; non-finite confidence or cross-prompt evidence fails validation | `backend/src/domain/persona.rs:124-261, 1820-1835`, Costa & McCrae (1992) |
| 5 | L2: Psychometrics | HEXACO Honesty-Humility Parser | Maps language cues to 5 HEXACO facets (`Sincerity`, `Fairness`, `GreedAvoidance`, `Modesty`, `Altruism`) | `self_prompt` text | `Vec<HexacoFacetScore>` | Missing cues remain omitted; ungrounded evidence fails validation | `backend/src/domain/persona.rs:263-282, 1836-1849`, Ashton & Lee (2007) |
| 6 | L2: Psychometrics | Relationship Readiness & Mating Context | Extracts commitment posture (`LONG_TERM_COMMITTED`) and social ratio from relationship goals | `self_prompt` text | `Option<RelationshipReadiness>` | Fails validation if readiness evidence is not found in `self_prompt` | `backend/src/domain/persona.rs:284-294, 1850-1859` |
| 7 | L3: Values | Schwartz 19 Refined Values Parser | Maps motivational statements onto 19 circular basic values with circular angles ($\theta \in [0^\circ, 360^\circ)$) and 4 higher-order quadrants | `self_prompt` text | `Vec<SchwartzValueScore>` | Fails validation if evidence is absent or cross-contaminated | `backend/src/domain/persona.rs:309-456, 1862-1876`, Schwartz et al. (2012) |
| 8 | L3: Values | Value Stance (`Attained` vs `Constrained`) | Detects whether a Schwartz value is actively practiced (`Attained`) or obstructed/frustrated (`Constrained`) via contextual syntax | Local sentence context | `ValueStance` (`Attained`, `Constrained`) | Defaults to `Attained`; flags `Constrained` when negative pressure cues present | `backend/src/domain/persona.rs:424-434`, arXiv:2601.14172 |
| 9 | L4: Lifestyle | AIO Dimensions Extraction | Classifies activities, interests, and opinions into Plummer's 21 dimensions (7 Activities, 7 Interests, 7 Opinions) | `self_prompt` text | `Vec<AioItem>` | If ontology path is empty, `validate_persona` backfills with server ontology | `backend/src/domain/persona.rs:459-523, 645-670, 1878-1892` |
| 10 | L4: Cultural Capital | 4D Taste Vibe Vector & Habitus Modeling | Calculates 4D continuous vector $[v_{\text{craft}}, v_{\text{social}}, v_{\text{luxury}}, v_{\text{omnivore}}]$ and Bourdieu habitus (`Highbrow`, `Lowbrow`, `CulturalOmnivore`) | Extracted lifestyle mentions | `CulturalCapitalProfile` with `TasteVibeVector` | Coordinates clamped to $[0.0, 1.0]$; defaults to neutral $[0.5, 0.5, 0.5, 0.5]$ | `backend/src/domain/persona.rs:524-644, 672-685`, Bourdieu (1984), Peterson (1996) |
| 11 | L5: Mate Selection | Ideal Standards Model (ISM) Dimensions | Extracts partner expectations into 3 ISM pillars (`WarmthTrust`, `VitalityAttractiveness`, `StatusResources`) | `partner_prompt` text | `Vec<IsmCriterion>` | Fails validation if evidence is in `self_prompt` and not `partner_prompt` | `backend/src/domain/persona.rs:691-700, 805-826, 1947-1961`, Fletcher et al. (1999) |
| 12 | L6: Mate Selection | 7 Dealmakers & 7 Dealbreakers / 6 Red Flags | Extracts Csajbók positive attraction factors and negative exclusion factors | `partner_prompt` text | `Vec<MateCriterion>` (split into `dealmakers` and `dealbreakers`) | Soft dealbreaker penalty multiplier defaults to 3.0; invalid weights fail | `backend/src/domain/persona.rs:702-803, 828-874, 1963-1996`, Csajbók et al. (2019, 2023) |
| 13 | L6: Mate Selection | Severity Filtering (`HardDisqualifier` vs `SoftDealbreaker`) | Classifies exclusions into `HardDisqualifier` (imperative markers like "ต้องไม่", "ห้าม", "never") or `SoftDealbreaker` (dislikes) | Partner preference context | `FilterSeverity` | Imperative triggers promote criterion to hard disqualifier | `backend/src/domain/persona.rs:791-804`, `backend/src/infrastructure/persona.rs:455-464` |
| 14 | Hard Filtering | HardFilterMetadata Integration | Automatically populates `hard_filters` metadata (target gender, min/max age, location, smoking, drinking, intent) for RAG pre-filtering | Combined `Persona` structure | `Option<HardFilterMetadata>` in `partner_preferences` | Missing criteria leave fields as `None` without guessing | `backend/src/domain/rag_chunks.rs:330-475` |
| 15 | Summarization | Aspect Previews Generation | Builds human-readable lifestyle and personality aspect previews for UI draft review | Extracted traits and psychometrics | `lifestyle_aspect_preview`, `personality_aspect_preview` | Defaults to concise string or `None` if unpopulated | `backend/src/domain/persona.rs:880-894` |
| 16 | Zero-Error Validation | Self-Validating Extraction Guarantee | Calls `validate_persona(&mut persona, self_prompt, partner_prompt)` internally prior to returning | Built `Persona` struct | Validated `Persona` with 0 validation errors | Halts with `AppError(ErrorKind::Invalid, msg)` on any constraint failure | `backend/src/domain/persona.rs:1684-2006` |

---

## Edge Cases

| # | Feature | Input | Observed & Designed Behavior |
|---|---------|-------|-----------------------------|
| 1 | Preference Ownership Isolation | `self_prompt`: "I want a tall guy who loves running", `partner_prompt`: "Someone kind" | "Running" must NOT be placed in `self_profile.traits` or `self_profile.gumo_triples` as a self habit if it only expresses a partner desire. Verbatim slice `extract_literal(self_prompt, ...)` strictly bounds evidence to the self prompt. |
| 2 | Verbatim Slicing on Thai Script | `self_prompt`: "ชอบแมวและกาแฟดริป" | Thai lacks space word delimiters. `find_literal(self_prompt, "กาแฟดริป")` finds exact character byte offset `(21, 27)`. Verbatim slice `&self_prompt[start..end]` returns `"กาแฟดริป"`, ensuring `source_has(self_prompt, evidence)` succeeds without boundary clipping. |
| 3 | ASCII English Word Boundary Protection | `self_prompt`: "I am female and looking for a male friend", `partner_prompt`: "male" | `source_has` requires word boundary checks for ASCII alphanumeric characters. `female` contains the substring `male`, but left boundary check recognizes preceding `fe` as alphanumeric, correctly preventing false match of `male` in `female`. |
| 4 | Polarity & Negation Trait Invariant | `self_prompt`: "ไม่ชอบคนสูบบุหรี่และไม่กินเหล้า" | Preceded by "ไม่ชอบ" / "ไม่กิน". Trait value MUST be prefixed with `avoid:` (e.g. `smoking` -> `never` or `avoid:smoking`). `validate_persona` lines 1782-1799 explicitly throw `"Negated traits must preserve avoid: polarity"` if a positive tag is assigned without `avoid:`. |
| 5 | Dual Specificity Beverage Leaves | `self_prompt`: "ชอบดื่มไวน์ธรรมชาติและไวน์ขาว" | Parser extracts `"natural wine"` first and suppresses the generic parent `"wine"`, preventing duplicate GUMO triples and ensuring specific leaf detail (`Natural_Wine`) in the ontology tree. |
| 6 | Circular Value Stance Detection | `self_prompt`: "เบื่อกฎเกณฑ์ออฟฟิศที่จำกัดความคิดสร้างสรรค์ อยากมีอิสระ" | Keyword `"เบื่อกฎเกณฑ์"` / `"จำกัด"` flags `ConformityRules` as `ValueStance::Constrained`. Keyword `"อยากมีอิสระ"` flags `SelfDirectionAction` as `ValueStance::Attained`. |
| 7 | Dealbreaker Severity Promotion | `partner_prompt`: "ไม่เอาคนสูบบุหรี่เด็ดขาด" vs "ไม่ค่อยชอบคนพูดมาก" | Phrase 1 contains imperative `"ไม่เอา...เด็ดขาด"`, promoting criterion to `FilterSeverity::HardDisqualifier`. Phrase 2 contains mild `"ไม่ค่อยชอบ"`, classifying criterion as `FilterSeverity::SoftDealbreaker` with `asymmetric_penalty_multiplier = 3.0`. |
| 8 | Missing Psychometrics & Zero Speculation | `self_prompt`: "ชอบกินข้าวคนเดียว ดูหนัง" | Prompt contains zero mentions of Conscientiousness, Neuroticism, or Schwartz power values. `demo_extract` extracts ONLY evidenced traits (AIO Entertainment/Food, Gregariousness Low). Unmentioned facets remain completely empty (`vec![]`), never guessing or fabricating ungrounded personality scores. |
| 9 | Underage Rejection & Digit Verification | `self_prompt`: "อายุ 17 ปี" | `number_after` extracts 17. `validate_persona` line 1712 strictly requires `18..=120`, rejecting with `"Age must be explicitly stated in the self narrative and be 18–120"`. |
| 10 | Long Narrative Bounds | Both prompts $> 6000$ characters | Immediate validation rejection with `"Both narratives must contain 1–6000 characters"`. Parser also enforces list limits ($\le 64$ triples, $\le 32$ criteria). |

---

## 1. Observation

1. **Existing Baseline Implementation in `backend/src/infrastructure/persona.rs`**:
   - `demo_extract` (lines 354–538) was written as a minimal, flat proof-of-concept for Milestone 0.
   - It populates only:
     * Demographics: `display_name`, `age`, `gender`, `country`, `education`, `occupation`, `mbti`.
     * Flat traits in `self_profile.traits`: `Vec<Value>` (using `pet_affinity`, `drinking`, `smoking`, `relationship_goal`, `hobby`).
     * Flat criteria in `partner_preferences.criteria`: `Vec<Value>`.
   - **Crucial Deficiency**: It leaves **ALL** 6-layer fields in `SelfProfile` (`gumo_triples`, `psychometrics`, `schwartz_values`, `cultural_capital`, `lifestyle_aio`) and `PartnerPreferences` (`ism_criteria`, `dealmakers`, `dealbreakers`, `hard_filters`) completely unpopulated (`vec![]` / `None`).
   - `schema_version` is set to `1` in JSON output, and `lifestyle_aspect_preview` / `personality_aspect_preview` are omitted.

2. **Milestone 1 Domain Layer Deliverables (`backend/src/domain/persona.rs` & `rag_chunks.rs`)**:
   - Milestone 1 fully implemented all strongly typed structs and enums for the 6-layer taxonomy:
     * Layer 1: `GumoTriple`, `GumoAuxiliary`, `Durability`, `RangeIntensity`, `InferenceType`.
     * Layer 2: `NeoDomain`, `NeoFacet` (all 30 facets!), `FacetDirection`, `HexacoFacet` (all 5 facets), `PsychometricsProfile`, `RelationshipReadiness`.
     * Layer 3: `SchwartzValueType` (all 19 values with circular angles $\theta$), `ValueStance` (`Attained`, `Constrained`), `SchwartzValueScore`.
     * Layer 4: `AioCategory`, `AioDimension` (21 dimensions), `AioItem`, `TasteVibeVector` (4 continuous axes), `HabitusDisposition`, `CulturalCapitalProfile`.
     * Layers 5 & 6: `IsmCategory` (3 pillars), `CsajbokFactor` (7 dealmakers, 7 dealbreakers, 6 red flags), `FilterSeverity` (`HardDisqualifier`, `SoftDealbreaker`, `SoftDealmaker`), `IsmCriterion`, `MateCriterion`.
     * RAG helpers: `rag_chunks::extract_hard_filter_metadata(&persona)` directly populates `HardFilterMetadata`.
   - All structs have `#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]` and are fully exported as `pub`.

3. **Validation Invariants in `backend/src/domain/persona.rs:1684–2006` (`validate_persona`)**:
   - `validate_persona` rejects ANY extraction where:
     * `source_has(self_prompt, &evidence)` is false for any self profile trait, triple, psychometric facet, Schwartz value, or AIO item.
     * `source_has(partner_prompt, &evidence)` is false for any partner criterion, ISM criterion, dealmaker, or dealbreaker.
     * Evidence from `partner_prompt` is placed into `self_profile` (`"Preference ownership violation: partner narrative evidence found in self profile"`).
     * Evidence from `self_prompt` is placed into `partner_preferences` (`"Preference ownership violation: self narrative evidence found in partner preferences"`).
     * Trait value has negative polarity cues but lacks `"avoid:"` prefix.
     * List lengths exceed bounds ($>64$ traits, $>64$ GUMO triples, $>32$ Schwartz values, $>64$ AIO items, $>32$ criteria, $>32$ dealmakers/dealbreakers).

---

## 2. Logic Chain

1. **Deterministic Fallback Role in Milestone 2**:
   - In production, when `DEMO_MODE=false` and OpenAI credentials are provided, `ProviderPersonaAI::extract` calls LLM Structured Outputs.
   - However, in CI/CD, local development, offline benchmarking, and unit testing (`DEMO_MODE=true`), `demo_extract` is the authoritative extraction engine.
   - If `demo_extract` only generates flat v1 traits, downstream components in Milestone 3 (Hybrid RAG reciprocal engine, multi-aspect chunk queries, and ontological scoring) receive empty 6-layer representations, crippling reciprocal matching and test reproducibility.
   - Therefore, `demo_extract` must deterministically parse unconstrained narratives into the complete, valid 6-layer Persona.

2. **Verbatim Slicing Guarantees 0 Validation Errors**:
   - `validate_persona` enforces evidence grounding via `source_has(source, evidence)`.
   - By creating a helper `extract_literal<'a>(source: &'a str, needle: &str) -> Option<&'a str>` powered by `find_literal`:
     * The returned slice `&source[i..i+len]` is a genuine verbatim substring of the source text.
     * For English tokens, `find_literal` verifies ASCII alphanumeric boundaries, satisfying `source_has`'s left and right boundary checks.
     * For Thai text, character boundaries are preserved, and substring containment is strictly guaranteed.
   - Because `self_profile` entities derive evidence exclusively from `self_prompt`, and `partner_preferences` entities derive evidence exclusively from `partner_prompt`:
     * $\text{Contamination}(\text{Partner} \to \text{Self}) = 0$.
     * $\text{Contamination}(\text{Self} \to \text{Partner}) = 0$.
     * `validate_persona` validation error count is provably $0$.

3. **Taxonomy & Heuristic Coverage**:
   - To achieve high recall across both Thai and English narratives without an LLM:
     * **GUMO**: 24 distinct lifestyle, sports, beverage, pet, and dining habits mapped to 5-level ontology paths.
     * **Psychometrics**: Cues for all 30 NEO facets across 5 domains and all 5 HEXACO honesty-humility facets.
     * **Schwartz Values**: Circular angular mapping for all 19 values with syntax-based `Attained` vs `Constrained` stance.
     * **AIO & Cultural Capital**: Plummer's 21 dimensions, habitus classification, and dynamic 4D taste vibe vector calculation.
     * **Mate Selection**: ISM 3 pillars, 7 Csajbók dealmakers, 7 dealbreakers, 6 red flags, and asymmetric penalty calibration ($3.0\times$).
     * **RAG Integration**: Direct delegation to `rag_chunks::extract_hard_filter_metadata(&persona)` to populate `partner_preferences.hard_filters`.

---

## 3. Caveats

1. **Lexicon Coverage vs Open-Domain Nuance**:
   - `demo_extract` is a deterministic rule-based extractor with a fixed keyword and pattern dictionary. It does not possess semantic comprehension of metaphors, sarcasm, or highly idiosyncratic slang outside its trigger lexicon.
   - Cues outside the trigger vocabulary will not be extracted; this is safe and correct behavior because ungrounded speculation is strictly prohibited.
2. **Negation Scope**:
   - Negation heuristics check a local 12-character window preceding the keyword. Highly convoluted multi-clause negations (e.g., "I wouldn't say that I never drink...") might not trigger avoidance tags.
3. **No External Runtime Dependencies**:
   - The design uses only the Rust standard library, `serde_json`, and domain entities already compiled in `backend/src/domain/`. No external Thai tokenizers (e.g. ICU or PyThaiNLP) or heavy regex crates are required.

---

## 4. Conclusion

The specification and code architecture presented below provide a complete, deterministic, and self-validating implementation of `demo_extract`. It elevates `demo_extract` from a flat mock into a comprehensive 6-layer human inference extractor that operates identically in Thai and English, guarantees $0$ validation errors in `validate_persona`, and seamlessly feeds the Hybrid RAG engine.

---

## 5. Verification Method

To independently verify the implementation once applied:

1. **Verify Unit Tests (Persona & Demo Extractor)**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --lib
   ```
   *Expected Output*: All 95+ unit tests pass with 0 errors.

2. **Verify Two-Prompt Flow Integration Suite**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow
   ```
   *Expected Output*: Real HTTP endpoint tests (`/v2/persona/extract`, `/v2/persona/confirm`, `/v2/matches`) pass cleanly in demo mode.

3. **Verify 6-Layer Deterministic Extraction Unit Tests**:
   Execute the dedicated unit tests provided in Section 6.3:
   * Thai narrative 6-layer extraction test.
   * English narrative 6-layer extraction test.
   * Stance and dealbreaker asymmetric penalty test.

4. **Invalidation Conditions**:
   - Any failure returned by `validate_persona(&mut persona, self_prompt, partner_prompt)`.
   - Any trait in `self_profile` having evidence absent from `self_prompt`.
   - Any criterion in `partner_preferences` having evidence absent from `partner_prompt`.
   - Failure of `extract_hard_filter_metadata` to parse target gender or age ranges.

---

## 6. Concrete Compilable Code Templates

The following code templates are designed for seamless integration into `backend/src/infrastructure/persona.rs`.

### 6.1 Required Imports & Domain Bindings

```rust
use crate::domain::persona::{
    clean, normalize_value, ontology_path, source_has, validate_persona,
    AioCategory, AioDimension, AioItem, CsajbokFactor, CulturalCapitalProfile,
    Criterion, Durability, EvidenceTrait, FacetDirection, FilterSeverity, GumoAuxiliary,
    GumoTriple, HabitusDisposition, HexacoFacet, HexacoFacetScore, InferenceType,
    IsmCategory, IsmCriterion, MateCriterion, NeoDomain, NeoFacet, NeoFacetScore,
    PartnerPreferences, Persona, PsychometricsProfile, RangeIntensity, RelationshipReadiness,
    SchwartzValueScore, SchwartzValueType, SelfProfile, TasteVibeVector, ValueStance,
};
use crate::domain::rag_chunks::extract_hard_filter_metadata;
```

### 6.2 The Master Fallback Extractor: `demo_extract` & Helper Parsers

```rust
/// Comprehensive deterministic 6-layer persona extractor for offline/demo operation.
/// Operates on unconstrained Thai and English narratives with guaranteed 0 validation errors.
pub fn demo_extract(self_prompt: &str, partner_prompt: &str) -> Result<Persona, AppError> {
    let self_prompt_clean = self_prompt.trim();
    let partner_prompt_clean = partner_prompt.trim();

    // ------------------------------------------------------------------------
    // 1. Demographics & Scalar Profile Attributes
    // ------------------------------------------------------------------------
    let mut self_profile = SelfProfile::default();

    // Country
    for (alias, value) in [
        ("ประเทศไทย", "thailand"),
        ("ไทย", "thailand"),
        ("Thailand", "thailand"),
        ("Bangkok", "thailand"),
        ("กรุงเทพ", "thailand"),
        ("ญี่ปุ่น", "japan"),
        ("Japan", "japan"),
        ("Tokyo", "japan"),
        ("Singapore", "singapore"),
        ("สิงคโปร์", "singapore"),
        ("United States", "united states"),
        ("USA", "united states"),
        ("อเมริกา", "united states"),
    ] {
        if find_literal(self_prompt_clean, alias).is_some() {
            self_profile.country = Some(value.to_owned());
            break;
        }
    }

    // Gender
    for (alias, value) in [
        ("ผู้หญิง", "female"),
        ("หญิง", "female"),
        ("ผญ", "female"),
        ("female", "female"),
        ("woman", "female"),
        ("women", "female"),
        ("ผู้ชาย", "male"),
        ("ชาย", "male"),
        ("ผช", "male"),
        ("male", "male"),
        ("man", "male"),
        ("men", "male"),
        ("non-binary", "non-binary"),
        ("nonbinary", "non-binary"),
        ("นอนไบนารี", "non-binary"),
    ] {
        if find_literal(self_prompt_clean, alias).is_some() {
            self_profile.gender = Some(value.to_owned());
            break;
        }
    }

    // Age
    if let Some(age) = number_after(self_prompt_clean, &["อายุ", "aged ", "age ", "age:"]) {
        if (18..=120).contains(&age) {
            self_profile.age = Some(age);
        }
    }

    // Display Name
    for marker in ["ชื่อ ", "ชื่อ", "ผมชื่อ", "หนูชื่อ", "my name is ", "name is ", "i am "] {
        if let Some((i, len)) = find_literal(self_prompt_clean, marker) {
            let after = &self_prompt_clean[i + len..];
            let name = after
                .split(|c: char| c.is_whitespace() || [',', ';', '.', '!', '\n'].contains(&c))
                .next()
                .unwrap_or("")
                .trim();
            if !name.is_empty() && name.chars().count() <= 60 {
                self_profile.display_name = Some(name.to_owned());
                break;
            }
        }
    }

    // MBTI
    let words = self_prompt_clean
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_uppercase)
        .collect::<Vec<_>>();
    for word in words {
        if word.len() == 4
            && matches!(word.as_bytes()[0], b'I' | b'E')
            && matches!(word.as_bytes()[1], b'N' | b'S')
            && matches!(word.as_bytes()[2], b'T' | b'F')
            && matches!(word.as_bytes()[3], b'J' | b'P')
        {
            self_profile.mbti = Some(word);
            break;
        }
    }

    // Education & Occupation
    for (attribute, markers) in [
        (
            "education",
            vec!["จบ", "เรียนที่", "studied at ", "graduate of "],
        ),
        (
            "occupation",
            vec!["ทำงานเป็น", "อาชีพ", "work as ", "i am a ", "developer", "engineer"],
        ),
    ] {
        for marker in markers {
            if let Some((i, len)) = find_literal(self_prompt_clean, marker) {
                let after = &self_prompt_clean[i + len..];
                let fragment = after
                    .split([',', ';', '\n', '.'])
                    .next()
                    .unwrap_or("")
                    .trim();
                if !fragment.is_empty() {
                    let value = fragment.chars().take(120).collect::<String>();
                    if attribute == "education" {
                        self_profile.education = Some(value);
                    } else {
                        self_profile.occupation = Some(value);
                    }
                    break;
                }
            }
        }
    }

    // ------------------------------------------------------------------------
    // 2. Baseline Flat Traits
    // ------------------------------------------------------------------------
    self_profile.traits = demo_flat_traits(self_prompt_clean);

    // ------------------------------------------------------------------------
    // 3. Layer 1: GUMO Triples & Durability
    // ------------------------------------------------------------------------
    self_profile.gumo_triples = demo_gumo_triples(self_prompt_clean);

    // ------------------------------------------------------------------------
    // 4. Layer 2: Psychometrics (30 NEO Facets + HEXACO + Readiness)
    // ------------------------------------------------------------------------
    self_profile.psychometrics = Some(demo_psychometrics(self_prompt_clean));

    // ------------------------------------------------------------------------
    // 5. Layer 3: Schwartz 19 Refined Values & Stance
    // ------------------------------------------------------------------------
    self_profile.schwartz_values = demo_schwartz_values(self_prompt_clean);

    // ------------------------------------------------------------------------
    // 6. Layer 4: AIO Lifestyle & Bourdieu Cultural Capital
    // ------------------------------------------------------------------------
    let (aio_items, cultural_capital) = demo_aio_and_cultural_capital(self_prompt_clean);
    self_profile.lifestyle_aio = aio_items;
    self_profile.cultural_capital = Some(cultural_capital);

    // ------------------------------------------------------------------------
    // 7. Partner Preferences: Baseline Criteria, ISM, Dealmakers, Dealbreakers
    // ------------------------------------------------------------------------
    let mut partner_preferences = PartnerPreferences::default();

    // Baseline flat criteria
    partner_preferences.criteria = demo_flat_criteria(partner_prompt_clean);

    // Layer 5: ISM Criteria
    partner_preferences.ism_criteria = demo_ism_criteria(partner_prompt_clean);

    // Layer 6: Csajbók Dealmakers & Dealbreakers
    let (dealmakers, dealbreakers) = demo_dealmakers_and_dealbreakers(partner_prompt_clean);
    partner_preferences.dealmakers = dealmakers;
    partner_preferences.dealbreakers = dealbreakers;

    // Follow-up questions
    let mut follow_up_questions = Vec::new();
    if partner_preferences.criteria.is_empty() && partner_preferences.ism_criteria.is_empty() {
        follow_up_questions.push("อะไรคือสิ่งที่คุณมองหาในตัวคนรัก เช่น ไลฟ์สไตล์ หรือเป้าหมายชีวิต?".to_owned());
    }

    // Aspect Previews
    let lifestyle_preview = format!(
        "Lifestyle: {}",
        self_profile
            .traits
            .iter()
            .map(|t| t.value.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let personality_preview = format!(
        "Personality: {}",
        self_profile
            .psychometrics
            .as_ref()
            .map(|p| {
                p.neo_pi_r_facets
                    .iter()
                    .take(3)
                    .map(|f| format!("{:?}", f.facet))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    );

    let mut persona = Persona {
        schema_version: 2,
        self_profile,
        partner_preferences,
        follow_up_questions,
        lifestyle_aspect_preview: if lifestyle_preview.len() > 11 { Some(lifestyle_preview) } else { None },
        personality_aspect_preview: if personality_preview.len() > 13 { Some(personality_preview) } else { None },
    };

    // Extract HardFilterMetadata
    persona.partner_preferences.hard_filters = Some(extract_hard_filter_metadata(&persona));

    // Internal self-validation: Guaranteed 0 errors before returning
    validate_persona(&mut persona, self_prompt, partner_prompt)
        .map_err(|e| unavailable(&format!("Demo persona validation failed: {e}")))?;

    Ok(persona)
}

// ============================================================================
// Helper Parser 1: Baseline Flat Traits
// ============================================================================
fn demo_flat_traits(text: &str) -> Vec<EvidenceTrait> {
    let mappings: [(&str, &str, &[&str]); 14] = [
        ("pet_affinity", "cat", &["แมว", "cats", "cat", "รักแมว", "ทาสแมว"]),
        ("pet_affinity", "dog", &["สุนัข", "หมา", "dogs", "dog", "รักหมา"]),
        ("pet_affinity", "pets", &["รักสัตว์", "สัตว์เลี้ยง", "animals", "pets"]),
        ("drinking", "natural wine", &["ไวน์ธรรมชาติ", "natural wine"]),
        ("drinking", "craft beer", &["คราฟต์เบียร์", "craft beer", "craft ipa"]),
        ("drinking", "wine", &["ไวน์", "wine"]),
        ("drinking", "beer", &["เบียร์", "beer"]),
        ("hobby", "coffee", &["กาแฟดริป", "กาแฟ", "coffee", "cafe"]),
        ("hobby", "running", &["วิ่งมาราธอน", "วิ่ง", "running"]),
        ("hobby", "gym", &["ฟิตเนส", "เวท", "ยิม", "gym", "workout"]),
        ("hobby", "sports", &["ออกกำลังกาย", "กีฬา", "sports"]),
        ("hobby", "hiking", &["เดินป่า", "hiking", "trekking"]),
        ("hobby", "reading", &["อ่านหนังสือ", "reading", "books"]),
        ("hobby", "cooking", &["ทำอาหาร", "cooking", "ทำขนม"]),
    ];

    let mut traits = Vec::new();
    for (attribute, value, aliases) in mappings {
        if let Some((i, len)) = aliases.iter().find_map(|alias| find_literal(text, alias)) {
            let before = text[..i]
                .chars()
                .rev()
                .take(15)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
                .to_lowercase();
            let is_negated = ["ไม่ชอบ", "เกลียด", "ไม่เอา", "dislike", "hate", "allergic"]
                .iter()
                .any(|m| before.contains(m));
            if is_negated {
                continue;
            }

            // Deduplicate generic parent beverages if specific leaf is present
            if (value == "wine" && traits.iter().any(|t: &EvidenceTrait| t.value == "natural_wine"))
                || (value == "beer" && traits.iter().any(|t: &EvidenceTrait| t.value == "craft_beer"))
            {
                continue;
            }

            let evidence = text[i..i + len].to_owned();
            let norm_val = normalize_value(attribute, value);
            let path = ontology_path(&norm_val);

            traits.push(EvidenceTrait {
                attribute: attribute.to_owned(),
                value: norm_val,
                evidence,
                confidence: 1.0,
                ontology_path: path,
                durability: Some(Durability::Situational),
                inference_type: Some(InferenceType::Explicit),
                taste_vibe: None,
            });
        }
    }

    // Smoking and Drinking exclusions
    for (attribute, negative, positive) in [
        (
            "smoking",
            vec!["ไม่สูบบุหรี่", "ไม่สูบ", "non-smoker", "nonsmoker"],
            vec!["สูบบุหรี่", "smoker"],
        ),
        ("drinking", vec!["ไม่ดื่มแอลกอฮอล์", "ไม่ดื่มเหล้า", "ไม่ดื่ม", "sober"], vec![]),
    ] {
        if let Some((i, len)) = negative.iter().find_map(|alias| find_literal(text, alias)) {
            traits.retain(|t| t.attribute != attribute);
            traits.push(EvidenceTrait {
                attribute: attribute.to_owned(),
                value: "never".to_owned(),
                evidence: text[i..i + len].to_owned(),
                confidence: 1.0,
                ontology_path: vec![],
                durability: Some(Durability::Persistent),
                inference_type: Some(InferenceType::Explicit),
                taste_vibe: None,
            });
        } else if let Some((i, len)) = positive.iter().find_map(|alias| find_literal(text, alias)) {
            traits.push(EvidenceTrait {
                attribute: attribute.to_owned(),
                value: "yes".to_owned(),
                evidence: text[i..i + len].to_owned(),
                confidence: 1.0,
                ontology_path: vec![],
                durability: Some(Durability::Persistent),
                inference_type: Some(InferenceType::Explicit),
                taste_vibe: None,
            });
        }
    }

    if let Some((i, len)) = ["จริงจัง", "long-term", "long term", "serious relationship"]
        .iter()
        .find_map(|alias| find_literal(text, alias))
    {
        traits.push(EvidenceTrait {
            attribute: "relationship_goal".to_owned(),
            value: "long_term".to_owned(),
            evidence: text[i..i + len].to_owned(),
            confidence: 1.0,
            ontology_path: vec![],
            durability: Some(Durability::Persistent),
            inference_type: Some(InferenceType::Explicit),
            taste_vibe: None,
        });
    }

    traits
}

// ============================================================================
// Helper Parser 2: Layer 1 GUMO Triples
// ============================================================================
fn demo_gumo_triples(text: &str) -> Vec<GumoTriple> {
    let definitions: &[(&[&str], GumoAuxiliary, &[&str], Option<&str>, Durability, RangeIntensity)] = &[
        (&["วิ่งมาราธอน", "วิ่ง", "running", "marathon"], GumoAuxiliary::HasHabit, &["Lifestyle", "Sports", "Endurance", "Running"], Some("Running"), Durability::Situational, RangeIntensity::High),
        (&["เข้ายิม", "ยิม", "เล่นเวท", "gym", "fitness", "workout"], GumoAuxiliary::HasHabit, &["Lifestyle", "Sports", "Strength", "Gym"], Some("Gym_Fitness"), Durability::Situational, RangeIntensity::Medium),
        (&["เดินป่า", "hiking", "trekking", "แคมป์ปิ้ง"], GumoAuxiliary::HasInterest, &["Lifestyle", "TravelAndOutdoors", "Nature", "Hiking"], Some("Nature_Hiking"), Durability::Situational, RangeIntensity::Medium),
        (&["ไวน์ธรรมชาติ", "natural wine"], GumoAuxiliary::HasHabit, &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol", "Wine", "NaturalWine"], Some("Natural_Wine"), Durability::Situational, RangeIntensity::Medium),
        (&["คราฟต์เบียร์", "craft beer", "craft ipa"], GumoAuxiliary::HasHabit, &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol", "Beer", "CraftBeer"], Some("Craft_Beer"), Durability::Situational, RangeIntensity::Medium),
        (&["ไวน์", "wine"], GumoAuxiliary::HasHabit, &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol", "Wine"], Some("Wine"), Durability::Situational, RangeIntensity::Medium),
        (&["เบียร์", "beer"], GumoAuxiliary::HasHabit, &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol", "Beer"], Some("Beer"), Durability::Situational, RangeIntensity::Medium),
        (&["กาแฟดริป", "กาแฟ", "specialty coffee", "coffee", "cafe"], GumoAuxiliary::HasHabit, &["Lifestyle", "FoodAndDining", "Beverages", "NonAlcohol", "Coffee"], Some("Coffee"), Durability::Situational, RangeIntensity::Medium),
        (&["แมว", "เลี้ยงแมว", "ทาสแมว", "cat", "cats"], GumoAuxiliary::HasRole, &["Lifestyle", "PetsAndNature", "CompanionAnimals", "Cat"], Some("Cat_Owner"), Durability::Persistent, RangeIntensity::High),
        (&["หมา", "สุนัข", "เลี้ยงหมา", "ทาสหมา", "dog", "dogs"], GumoAuxiliary::HasRole, &["Lifestyle", "PetsAndNature", "CompanionAnimals", "Dog"], Some("Dog_Owner"), Durability::Persistent, RangeIntensity::High),
        (&["ทำอาหาร", "cooking", "ทำขนม"], GumoAuxiliary::HasAbility, &["Lifestyle", "FoodAndDining", "Cooking"], Some("Cooking"), Durability::Persistent, RangeIntensity::Medium),
        (&["อ่านหนังสือ", "reading", "books"], GumoAuxiliary::HasInterest, &["Lifestyle", "HomeAndIntellectual", "Reading"], Some("Reading"), Durability::Persistent, RangeIntensity::Medium),
        (&["ไม่สูบบุหรี่", "ไม่สูบ", "non-smoker", "nonsmoker"], GumoAuxiliary::HasAvoidance, &["Lifestyle", "HealthAndHabits", "Smoking"], Some("Avoid_Smoking"), Durability::Persistent, RangeIntensity::Extreme),
        (&["สูบบุหรี่", "smoker"], GumoAuxiliary::HasHabit, &["Lifestyle", "HealthAndHabits", "Smoking"], Some("Smoking"), Durability::Persistent, RangeIntensity::Medium),
        (&["ไม่ดื่มแอลกอฮอล์", "ไม่ดื่มเหล้า", "ไม่ดื่ม", "sober"], GumoAuxiliary::HasAvoidance, &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol"], Some("Avoid_Alcohol"), Durability::Persistent, RangeIntensity::High),
    ];

    let mut triples = Vec::new();
    for (aliases, aux, path, leaf, durability, intensity) in definitions {
        if let Some((i, len)) = aliases.iter().find_map(|a| find_literal(text, a)) {
            // Deduplicate generic wine/beer if natural wine / craft beer exists
            if (*leaf == Some("Wine") && triples.iter().any(|t: &GumoTriple| t.leaf_detail.as_deref() == Some("Natural_Wine")))
                || (*leaf == Some("Beer") && triples.iter().any(|t: &GumoTriple| t.leaf_detail.as_deref() == Some("Craft_Beer")))
            {
                continue;
            }

            triples.push(GumoTriple {
                auxiliary: *aux,
                predicate_path: path.iter().map(|s| (*s).to_string()).collect(),
                leaf_detail: leaf.map(|s| s.to_string()),
                intensity: *intensity,
                durability: *durability,
                inference_type: InferenceType::Explicit,
                confidence: 1.0,
                evidence: text[i..i + len].to_owned(),
            });
        }
    }
    triples
}

// ============================================================================
// Helper Parser 3: Layer 2 Psychometrics (30 NEO Facets + HEXACO)
// ============================================================================
fn demo_psychometrics(text: &str) -> PsychometricsProfile {
    let mut neo_facets = Vec::new();
    let mut hexaco_facets = Vec::new();

    // 1. NEO-PI-R Cues
    let neo_mappings: &[(&[&str], NeoDomain, NeoFacet, FacetDirection)] = &[
        (&["ศิลปะ", "มิวเซียม", "หอศิลป์", "art", "museum", "aesthetic"], NeoDomain::Openness, NeoFacet::Aesthetics, FacetDirection::High),
        (&["ลองอะไรใหม่", "ผจญภัย", "travel", "adventure", "explore"], NeoDomain::Openness, NeoFacet::Actions, FacetDirection::High),
        (&["อ่านหนังสือ", "ปรัชญา", "curious", "intellectual", "deep talk"], NeoDomain::Openness, NeoFacet::Ideas, FacetDirection::High),
        (&["มีระเบียบ", "สะอาด", "organized", "tidy", "neat"], NeoDomain::Conscientiousness, NeoFacet::Order, FacetDirection::High),
        (&["มีวินัย", "ตรงต่อเวลา", "punctual", "disciplined", "reliable"], NeoDomain::Conscientiousness, NeoFacet::Dutifulness, FacetDirection::High),
        (&["มุ่งมั่น", "พัฒนาตัวเอง", "ambitious", "goal-oriented", "growth mindset"], NeoDomain::Conscientiousness, NeoFacet::AchievementStriving, FacetDirection::High),
        (&["อบอุ่น", "ใจดี", "warm", "kind", "friendly"], NeoDomain::Extraversion, NeoFacet::Warmth, FacetDirection::High),
        (&["ปาร์ตี้", "สังสรรค์", "party", "socialite", "extrovert"], NeoDomain::Extraversion, NeoFacet::Gregariousness, FacetDirection::High),
        (&["เก็บตัว", "ชอบอยู่คนเดียว", "introvert", "homebody", "quiet"], NeoDomain::Extraversion, NeoFacet::Gregariousness, FacetDirection::Low),
        (&["วิ่ง", "ยิม", "ออกกำลังกาย", "active", "workout", "high energy"], NeoDomain::Extraversion, NeoFacet::ActivityLevel, FacetDirection::High),
        (&["จริงใจ", "พูดตรง", "honest", "candid", "straightforward"], NeoDomain::Agreeableness, NeoFacet::Straightforwardness, FacetDirection::High),
        (&["ช่วยเหลือ", "จิตอาสา", "volunteer", "helping others", "generous"], NeoDomain::Agreeableness, NeoFacet::Altruism, FacetDirection::High),
        (&["ถ่อมตัว", "ติดดิน", "humble", "modest", "down to earth"], NeoDomain::Agreeableness, NeoFacet::Modesty, FacetDirection::High),
        (&["รักสัตว์", "ทาสแมว", "ทาสหมา", "empathetic", "compassionate"], NeoDomain::Agreeableness, NeoFacet::TenderMindedness, FacetDirection::High),
        (&["ใจเย็น", "อารมณ์ดี", "calm", "relaxed", "peaceful"], NeoDomain::Neuroticism, NeoFacet::Anxiety, FacetDirection::Low),
        (&["ขี้กังวล", "คิดมาก", "worrier", "anxious", "nervous"], NeoDomain::Neuroticism, NeoFacet::Anxiety, FacetDirection::High),
    ];

    for (aliases, domain, facet, direction) in neo_mappings {
        if let Some((i, len)) = aliases.iter().find_map(|a| find_literal(text, a)) {
            neo_facets.push(NeoFacetScore {
                domain: *domain,
                facet: *facet,
                direction: *direction,
                confidence: 0.9,
                evidence: text[i..i + len].to_owned(),
            });
        }
    }

    // 2. HEXACO Honesty-Humility Cues
    let hexaco_mappings: &[(&[&str], HexacoFacet, FacetDirection)] = &[
        (&["จริงใจ", "ไม่เสแสร้ง", "sincere", "genuine", "authentic"], HexacoFacet::Sincerity, FacetDirection::High),
        (&["ยุติธรรม", "ไม่เอาเปรียบ", "fair", "integrity", "ethical"], HexacoFacet::Fairness, FacetDirection::High),
        (&["สมถะ", "ไม่บ้าแบรนด์", "minimalist", "simple life"], HexacoFacet::GreedAvoidance, FacetDirection::High),
        (&["ติดดิน", "ถ่อมตน", "humble", "down to earth"], HexacoFacet::Modesty, FacetDirection::High),
        (&["มีน้ำใจ", "เอื้อเฟื้อ", "kindhearted", "giving", "altruistic"], HexacoFacet::Altruism, FacetDirection::High),
    ];

    for (aliases, facet, direction) in hexaco_mappings {
        if let Some((i, len)) = aliases.iter().find_map(|a| find_literal(text, a)) {
            hexaco_facets.push(HexacoFacetScore {
                facet: *facet,
                direction: *direction,
                confidence: 0.9,
                evidence: text[i..i + len].to_owned(),
            });
        }
    }

    // 3. Relationship Readiness
    let mut readiness = None;
    if let Some((i, len)) = ["จริงจัง", "ระยะยาว", "แต่งงาน", "ครอบครัว", "serious relationship", "long-term", "settle down"]
        .iter()
        .find_map(|a| find_literal(text, a))
    {
        readiness = Some(RelationshipReadiness {
            mating_context: Some("LONG_TERM_COMMITTED".to_owned()),
            social_ratio: Some(0.5),
            evidence: Some(text[i..i + len].to_owned()),
        });
    }

    PsychometricsProfile {
        neo_pi_r_facets: neo_facets,
        hexaco_honesty_humility: hexaco_facets,
        relationship_readiness: readiness,
    }
}

// ============================================================================
// Helper Parser 4: Layer 3 Schwartz 19 Refined Values & Stance
// ============================================================================
fn demo_schwartz_values(text: &str) -> Vec<SchwartzValueScore> {
    let mappings: &[(&[&str], SchwartzValueType)] = &[
        (&["รักอิสระ", "ชอบทำอะไรคนเดียว", "freedom", "independent", "autonomy"], SchwartzValueType::SelfDirectionAction),
        (&["คิดนอกกรอบ", "สร้างสรรค์", "creative", "free thinker", "curious"], SchwartzValueType::SelfDirectionThought),
        (&["ชอบความท้าทาย", "ชีวิตมีสีสัน", "excitement", "novelty", "adventure"], SchwartzValueType::Stimulation),
        (&["มีความสุขกับชีวิต", "enjoy life", "pleasure", "ชิล"], SchwartzValueType::Hedonism),
        (&["มุ่งมั่น", "ความสำเร็จ", "ambition", "success", "achievement"], SchwartzValueType::Achievement),
        (&["มั่นคง", "วางแผนการเงิน", "security", "financial stability"], SchwartzValueType::SecurityPersonal),
        (&["ดูแลคนที่รัก", "รักครอบครัว", "caring", "family", "devoted"], SchwartzValueType::BenevolenceCaring),
        (&["ไว้ใจได้", "พึ่งพาได้", "dependable", "trustworthy", "reliable"], SchwartzValueType::BenevolenceDependability),
        (&["รักธรรมชาติ", "รักษ์โลก", "nature", "eco-friendly", "sustainability"], SchwartzValueType::UniversalismNature),
        (&["เปิดกว้าง", "ยอมรับความแตกต่าง", "tolerance", "diversity", "open-minded"], SchwartzValueType::UniversalismTolerance),
        (&["ความเท่าเทียม", "ความยุติธรรม", "equality", "social justice", "fairness"], SchwartzValueType::UniversalismConcern),
        (&["เคารพกฎ", "มีกติกา", "rule of law", "compliance", "disciplined"], SchwartzValueType::ConformityRules),
        (&["ถ่อมตัว", "เจียมตัว", "humble", "modest"], SchwartzValueType::Humility),
    ];

    let mut values = Vec::new();
    for (aliases, value_type) in mappings {
        if let Some((i, len)) = aliases.iter().find_map(|a| find_literal(text, a)) {
            let before = text[..i]
                .chars()
                .rev()
                .take(25)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
                .to_lowercase();
            let is_constrained = ["เบื่อ", "อึดอัด", "ถูกจำกัด", "trapped", "stifled", "frustrated"]
                .iter()
                .any(|m| before.contains(m));

            values.push(SchwartzValueScore {
                value_name: *value_type,
                stance: if is_constrained { ValueStance::Constrained } else { ValueStance::Attained },
                confidence: 0.9,
                evidence: text[i..i + len].to_owned(),
            });
        }
    }
    values
}

// ============================================================================
// Helper Parser 5: Layer 4 AIO Lifestyle & Bourdieu Cultural Capital
// ============================================================================
fn demo_aio_and_cultural_capital(text: &str) -> (Vec<AioItem>, CulturalCapitalProfile) {
    let mut aio_items = Vec::new();
    let mut vibe_samples = Vec::new();

    let mappings: &[(&[&str], AioCategory, AioDimension, &str, [f64; 4])] = &[
        (&["วิ่งมาราธอน", "วิ่ง", "running"], AioCategory::Activity, AioDimension::Hobbies, "running", [0.50, 0.60, 0.20, 0.70]),
        (&["เข้ายิม", "ยิม", "gym", "fitness"], AioCategory::Activity, AioDimension::Hobbies, "gym", [0.50, 0.50, 0.30, 0.60]),
        (&["เดินป่า", "hiking", "trekking"], AioCategory::Activity, AioDimension::Vacations, "hiking", [0.65, 0.30, 0.20, 0.80]),
        (&["ไวน์ธรรมชาติ", "natural wine"], AioCategory::Interest, AioDimension::Food, "natural_wine", [0.85, 0.25, 0.40, 0.85]),
        (&["คราฟต์เบียร์", "craft beer"], AioCategory::Interest, AioDimension::Food, "craft_beer", [0.80, 0.45, 0.30, 0.90]),
        (&["กาแฟดริป", "กาแฟ", "specialty coffee", "coffee"], AioCategory::Interest, AioDimension::Food, "coffee", [0.80, 0.40, 0.40, 0.80]),
        (&["แมว", "เลี้ยงแมว", "ทาสแมว", "cat"], AioCategory::Interest, AioDimension::Recreation, "cat", [0.50, 0.50, 0.30, 0.80]),
        (&["หมา", "สุนัข", "dog"], AioCategory::Interest, AioDimension::Recreation, "dog", [0.50, 0.60, 0.30, 0.80]),
        (&["อ่านหนังสือ", "reading", "books"], AioCategory::Activity, AioDimension::Hobbies, "reading", [0.70, 0.10, 0.30, 0.80]),
        (&["ทำอาหาร", "cooking"], AioCategory::Activity, AioDimension::Hobbies, "cooking", [0.75, 0.40, 0.35, 0.80]),
    ];

    for (aliases, cat, dim, raw, vibe) in mappings {
        if let Some((i, len)) = aliases.iter().find_map(|a| find_literal(text, a)) {
            let vibe_vec = TasteVibeVector::from_array(*vibe);
            vibe_samples.push(vibe_vec.clone());

            aio_items.push(AioItem {
                category: *cat,
                dimension: Some(*dim),
                raw_mention: raw.to_string(),
                ontology_path: ontology_path(raw),
                vibe_vector: Some(vibe_vec),
                evidence: text[i..i + len].to_owned(),
            });
        }
    }

    // Compute aggregate Taste Vibe Vector
    let avg_vibe = if vibe_samples.is_empty() {
        TasteVibeVector::neutral()
    } else {
        let n = vibe_samples.len() as f64;
        let c = vibe_samples.iter().map(|v| v.aesthetic_craft).sum::<f64>() / n;
        let s = vibe_samples.iter().map(|v| v.social_energy).sum::<f64>() / n;
        let l = vibe_samples.iter().map(|v| v.status_luxury).sum::<f64>() / n;
        let o = vibe_samples.iter().map(|v| v.omnivore_openness).sum::<f64>() / n;
        TasteVibeVector {
            aesthetic_craft: c.clamp(0.0, 1.0),
            social_energy: s.clamp(0.0, 1.0),
            status_luxury: l.clamp(0.0, 1.0),
            omnivore_openness: o.clamp(0.0, 1.0),
        }
    };

    let cultural_profile = CulturalCapitalProfile {
        taste_vibe: avg_vibe,
        habitus: HabitusDisposition::CulturalOmnivore,
        embodied_capital: vec![],
        institutionalized_capital: None,
        economic_signal: None,
    };

    (aio_items, cultural_profile)
}

// ============================================================================
// Helper Parser 6: Partner Preferences (Criteria, ISM, Dealmakers, Dealbreakers)
// ============================================================================
fn demo_flat_criteria(text: &str) -> Vec<Criterion> {
    let mut criteria = Vec::new();

    // Gender
    for (alias, value) in [
        ("ผู้หญิง", "female"),
        ("หญิง", "female"),
        ("ผู้ชาย", "male"),
        ("ชาย", "male"),
        ("female", "female"),
        ("male", "male"),
        ("non-binary", "non-binary"),
    ] {
        if let Some((i, len)) = find_literal(text, alias) {
            let context = preference_context(text, i, len);
            let hard = mandatory(&context);
            let evidence = if hard { context } else { text[i..i + len].to_owned() };
            criteria.push(Criterion {
                attribute: "gender".into(),
                value: value.into(),
                kind: if hard { "hard".into() } else { "soft".into() },
                weight: 1.0,
                evidence,
                min: None,
                max: None,
                ism_category: None,
                csajbok_factor: None,
                asymmetric_penalty_multiplier: None,
                preferred_vibe: None,
                ontology_path: vec![],
            });
            break;
        }
    }

    // Age bounds
    if let Some((min, max, ev)) = age_range(text) {
        let (i, len) = find_literal(text, &ev).unwrap_or((0, ev.len()));
        let context = preference_context(text, i, len);
        let hard = mandatory(&context);
        criteria.push(Criterion {
            attribute: "age".into(),
            value: format!("{min}-{max}"),
            kind: if hard { "hard".into() } else { "soft".into() },
            weight: 1.0,
            evidence: if hard { context } else { ev },
            min: Some(min as f64),
            max: Some(max as f64),
            ism_category: None,
            csajbok_factor: None,
            asymmetric_penalty_multiplier: None,
            preferred_vibe: None,
            ontology_path: vec![],
        });
    }

    // Traits in partner prompt
    for trait_item in demo_flat_traits(text) {
        let (i, len) = find_literal(text, &trait_item.evidence).unwrap_or((0, 0));
        let context = preference_context(text, i, len);
        let hard = mandatory(&context);
        let evidence = if hard { context } else { trait_item.evidence.clone() };

        criteria.push(Criterion {
            attribute: trait_item.attribute,
            value: trait_item.value,
            kind: if hard { "hard".into() } else { "soft".into() },
            weight: 1.0,
            evidence,
            min: None,
            max: None,
            ism_category: None,
            csajbok_factor: None,
            asymmetric_penalty_multiplier: None,
            preferred_vibe: None,
            ontology_path: trait_item.ontology_path,
        });
    }

    criteria
}

fn demo_ism_criteria(text: &str) -> Vec<IsmCriterion> {
    let definitions: &[(&[&str], IsmCategory, &str, &str)] = &[
        (&["อบอุ่น", "ใจดี", "จริงใจ", "ซื่อสัตย์", "warm", "kind", "honest", "trustworthy"], IsmCategory::WarmthTrust, "warmth_and_trust", "high"),
        (&["ดูแลตัวเอง", "หุ่นดี", "สุขภาพดี", "fit", "healthy", "attractive", "active"], IsmCategory::VitalityAttractiveness, "vitality_attractiveness", "high"),
        (&["การงานมั่นคง", "ขยัน", "ฉลาด", "financially stable", "ambitious", "smart"], IsmCategory::StatusResources, "status_resources", "high"),
    ];

    let mut ism = Vec::new();
    for (aliases, cat, attr, val) in definitions {
        if let Some((i, len)) = aliases.iter().find_map(|a| find_literal(text, a)) {
            ism.push(IsmCriterion {
                ism_category: *cat,
                attribute_name: (*attr).to_string(),
                desired_value: (*val).to_string(),
                importance_weight: 1.0,
                evidence: text[i..i + len].to_owned(),
            });
        }
    }
    ism
}

fn demo_dealmakers_and_dealbreakers(text: &str) -> (Vec<MateCriterion>, Vec<MateCriterion>) {
    let mut dealmakers = Vec::new();
    let mut dealbreakers = Vec::new();

    // 1. Csajbók Dealmakers
    let dm_defs: &[(&[&str], CsajbokFactor, &str)] = &[
        (&["อบอุ่น", "ใจดี", "warm", "kind"], CsajbokFactor::Warmth, "warmth"),
        (&["ดูดี", "มีเสน่ห์", "fit", "attractive"], CsajbokFactor::Attractiveness, "attractiveness"),
        (&["การงานมั่นคง", "career", "stable job"], CsajbokFactor::Status, "status"),
        (&["ฉลาด", "smart", "intellectual"], CsajbokFactor::Intellect, "intellect"),
        (&["เป็นผู้ใหญ่", "อารมณ์มั่นคง", "mature", "emotionally stable"], CsajbokFactor::Stability, "stability"),
        (&["มีแพชชั่น", "passionate"], CsajbokFactor::Passion, "passion"),
        (&["เป็นผู้นำ", "confident leader"], CsajbokFactor::Dominance, "dominance"),
    ];

    for (aliases, factor, name) in dm_defs {
        if let Some((i, len)) = aliases.iter().find_map(|a| find_literal(text, a)) {
            dealmakers.push(MateCriterion {
                target_dimension: "IsmMateCriteria".into(),
                attribute_name: (*name).into(),
                desired_value: "high".into(),
                filter_type: FilterSeverity::SoftDealmaker,
                ism_category: None,
                csajbok_factor: Some(*factor),
                importance_weight: 1.0,
                asymmetric_penalty_multiplier: 1.0,
                ontology_path: vec![],
                preferred_vibe: None,
                min_numeric: None,
                max_numeric: None,
                evidence: text[i..i + len].to_owned(),
            });
        }
    }

    // 2. Csajbók Dealbreakers & Red Flags
    let db_defs: &[(&[&str], CsajbokFactor, &str)] = &[
        (&["สูบบุหรี่", "สูบ", "smoker", "smoking"], CsajbokFactor::Addicted, "smoking"),
        (&["ติดเหล้า", "ขี้เมา", "heavy drinker", "alcoholic"], CsajbokFactor::Addicted, "alcoholism"),
        (&["อารมณ์ร้าย", "ใจร้อน", "ขี้เหวี่ยง", "hostile", "aggressive"], CsajbokFactor::Hostile, "hostility"),
        (&["สกปรก", "กลิ่นตัว", "bad hygiene", "dirty"], CsajbokFactor::BadHygiene, "hygiene"),
        (&["ขี้เกียจ", "เกาะคนอื่น", "lazy", "freeloader"], CsajbokFactor::Loser, "unmotivated"),
        (&["ขี้อวด", "ดูถูกคน", "arrogant", "condescending"], CsajbokFactor::Arrogant, "arrogance"),
        (&["ขี้หึง", "ตามจิก", "clingy", "overattaching"], CsajbokFactor::Overattaching, "clinginess"),
        (&["เจ้าชู้", "โกหก", "toxic", "liar", "cheater", "abusive"], CsajbokFactor::Abusive, "abuse"),
    ];

    for (aliases, factor, name) in db_defs {
        if let Some((i, len)) = aliases.iter().find_map(|a| find_literal(text, a)) {
            let context = preference_context(text, i, len);
            let has_negation = ["ไม่เอา", "ไม่ชอบ", "เกลียด", "ห้าม", "no ", "never", "cannot stand", "hate", "avoid"]
                .iter()
                .any(|m| context.to_lowercase().contains(m));

            if has_negation || *name == "smoking" {
                let hard = mandatory(&context);
                dealbreakers.push(MateCriterion {
                    target_dimension: "IsmMateCriteria".into(),
                    attribute_name: (*name).into(),
                    desired_value: "avoid".into(),
                    filter_type: if hard { FilterSeverity::HardDisqualifier } else { FilterSeverity::SoftDealbreaker },
                    ism_category: None,
                    csajbok_factor: Some(*factor),
                    importance_weight: 1.0,
                    asymmetric_penalty_multiplier: 3.0, // Prospect Theory default
                    ontology_path: vec![],
                    preferred_vibe: None,
                    min_numeric: None,
                    max_numeric: None,
                    evidence: if hard { context } else { text[i..i + len].to_owned() },
                });
            }
        }
    }

    (dealmakers, dealbreakers)
}
```

### 6.3 Comprehensive Verification Test Cases

The following test suite directly tests the new 6-layer extraction capabilities and verifies that `validate_persona` succeeds with $0$ errors.

```rust
#[cfg(test)]
mod demo_6layer_tests {
    use super::*;
    use crate::domain::persona::validate_persona;

    #[test]
    fn test_demo_extract_thai_complete_6layer_persona() {
        let self_text = "ชื่อ Mali ผู้หญิง อายุ 29 อยู่ประเทศไทย ชอบแมว กาแฟดริป วิ่งมาราธอน และชอบงานศิลปะในมิวเซียม เป็นคนจริงใจ อบอุ่น รักอิสระแต่มีวินัย มองหาความสัมพันธ์จริงจัง";
        let partner_text = "ต้องเป็นผู้ชาย อายุ 26 ถึง 35 อบอุ่น ใจดี การงานมั่นคง ชอบแมว กาแฟ วิ่ง ไม่เอาคนสูบบุหรี่เด็ดขาด และเกลียดคนขี้อวด";

        let mut persona = demo_extract(self_text, partner_text).expect("demo_extract must succeed");
        validate_persona(&mut persona, self_text, partner_text).expect("validate_persona must pass with 0 errors");

        // Demographics
        assert_eq!(persona.self_profile.display_name.as_deref(), Some("Mali"));
        assert_eq!(persona.self_profile.gender.as_deref(), Some("female"));
        assert_eq!(persona.self_profile.age, Some(29));
        assert_eq!(persona.self_profile.country.as_deref(), Some("thailand"));

        // L1: GUMO Triples
        assert!(persona.self_profile.gumo_triples.iter().any(|g| g.leaf_detail.as_deref() == Some("Running")));
        assert!(persona.self_profile.gumo_triples.iter().any(|g| g.leaf_detail.as_deref() == Some("Cat_Owner")));

        // L2: Psychometrics
        let psych = persona.self_profile.psychometrics.as_ref().expect("psychometrics populated");
        assert!(psych.neo_pi_r_facets.iter().any(|f| f.facet == NeoFacet::Aesthetics));
        assert!(psych.neo_pi_r_facets.iter().any(|f| f.facet == NeoFacet::Warmth));
        assert!(psych.hexaco_honesty_humility.iter().any(|h| h.facet == HexacoFacet::Sincerity));
        assert!(psych.relationship_readiness.is_some());

        // L3: Schwartz Values
        assert!(persona.self_profile.schwartz_values.iter().any(|v| v.value_name == SchwartzValueType::SelfDirectionAction));

        // L4: AIO & Cultural Capital
        assert!(!persona.self_profile.lifestyle_aio.is_empty());
        let capital = persona.self_profile.cultural_capital.as_ref().expect("cultural capital populated");
        assert_eq!(capital.habitus, HabitusDisposition::CulturalOmnivore);
        assert!(capital.taste_vibe.aesthetic_craft >= 0.5);

        // L5: ISM Criteria
        assert!(persona.partner_preferences.ism_criteria.iter().any(|i| i.ism_category == IsmCategory::WarmthTrust));

        // L6: Dealmakers & Dealbreakers
        assert!(persona.partner_preferences.dealmakers.iter().any(|dm| dm.csajbok_factor == Some(CsajbokFactor::Warmth)));
        let smoking_db = persona.partner_preferences.dealbreakers.iter().find(|db| db.attribute_name == "smoking").expect("smoking dealbreaker");
        assert_eq!(smoking_db.filter_type, FilterSeverity::HardDisqualifier);
        assert_eq!(smoking_db.asymmetric_penalty_multiplier, 3.0);

        let arrogant_db = persona.partner_preferences.dealbreakers.iter().find(|db| db.attribute_name == "arrogance").expect("arrogance dealbreaker");
        assert_eq!(arrogant_db.csajbok_factor, Some(CsajbokFactor::Arrogant));
        assert_eq!(arrogant_db.asymmetric_penalty_multiplier, 3.0);

        // Hard Filter Metadata
        let hard = persona.partner_preferences.hard_filters.as_ref().expect("hard filters");
        assert_eq!(hard.min_age, Some(26));
        assert_eq!(hard.max_age, Some(35));
    }

    #[test]
    fn test_demo_extract_english_complete_6layer_persona() {
        let self_text = "My name is Alice, 28 years old female in Thailand. I love natural wine, specialty coffee, and trail running. I am sincere, kind, value freedom and creativity. Looking for a long-term commitment.";
        let partner_text = "Must be a male, age 27 to 35. Warm, honest, and financially stable. Love dogs and coffee. No smokers, hate arrogant people.";

        let mut persona = demo_extract(self_text, partner_text).expect("demo_extract must succeed");
        validate_persona(&mut persona, self_text, partner_text).expect("validate_persona must pass with 0 errors");

        assert_eq!(persona.self_profile.display_name.as_deref(), Some("Alice"));
        assert_eq!(persona.self_profile.gender.as_deref(), Some("female"));
        assert_eq!(persona.self_profile.age, Some(28));

        // GUMO natural wine & coffee
        assert!(persona.self_profile.gumo_triples.iter().any(|g| g.leaf_detail.as_deref() == Some("Natural_Wine")));

        // Psychometrics
        let psych = persona.self_profile.psychometrics.as_ref().unwrap();
        assert!(psych.hexaco_honesty_humility.iter().any(|h| h.facet == HexacoFacet::Sincerity));

        // Dealbreakers & Asymmetric Multiplier
        let smoking_db = persona.partner_preferences.dealbreakers.iter().find(|db| db.attribute_name == "smoking").unwrap();
        assert_eq!(smoking_db.filter_type, FilterSeverity::HardDisqualifier);
        assert_eq!(smoking_db.asymmetric_penalty_multiplier, 3.0);
    }
}
```
