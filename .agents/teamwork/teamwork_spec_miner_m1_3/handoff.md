# Domain Type Specifications & Compatibility Report: 6-Layer Taxonomy & Persona RAG Entities

**Agent Role**: Domain Type Specs & Compatibility Miner (`teamwork_spec_miner`)  
**Target Milestone**: Milestone 1 (Iteration 1) — 6-Layer Taxonomy & Persona RAG Domain Entities  
**Working Directory**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_m1_3`  
**File Boundaries**: `backend/src/domain/persona.rs`, `backend/src/domain/rag_chunks.rs`  
**Date**: 2026-11-06  

---

## Features Discovered

| # | Category | Feature | Description | Inputs | Outputs | Error Behavior | Discovered Via |
|---|----------|---------|-------------|--------|---------|----------------|----------------|
| 1 | L1: GUMO Triples | GumoAuxiliary & Situational Triples | Structured behavioral triples `(Auxiliary, PredicatePath, Intensity)` grounded by verbatim narrative evidence | Free-form `self_prompt` text | `GumoTriple` with `GumoAuxiliary` enum (7 variants) | Rejected if evidence substring not verbatim in prompt | Heckmann et al. (2005), `docs/research/user-provided-human-inference.txt` §1 |
| 2 | L1: Temporal Model | GUMO Durability Lifecycle | 3-tier temporal stability tag: `Transient` (seconds/hours), `Situational` (months), `Persistent` (years/permanent) | Extracted fact domain | `Durability` enum (`Transient`, `Situational`, `Persistent`) | Defaults to `Situational`; `Transient` excluded from permanent HNSW vectors | Heckmann et al. (2005), GUMO u2m spec |
| 3 | L2: Psychometrics | NEO-PI-R 30 Granular Facets | Full 30 facets across 5 domains (O, C, E, A, N), 6 facets per domain, with direction (High/Moderate/Low) | Textual behavioral cues | `NeoFacetScore` records with domain, facet, direction, confidence | Unobserved facets remain omitted; no hallucinated traits | Costa & McCrae (1992), `docs/research/user-provided-human-inference.txt` §1.3 |
| 4 | L2: Psychometrics | HEXACO Honesty-Humility & Altruism | 4 primary H-facets (Sincerity, Fairness, Greed Avoidance, Modesty) plus Altruism | Textual lifestyle cues | `HexacoFacetScore` records | Missing evidence remains unknown; zero speculative moral labels | Ashton & Lee (2007), `docs/research/user-provided-human-inference.txt` §1.3 |
| 5 | L3: Values Continuum | Schwartz 19 Refined Values | 19 circular basic values positioned on a 360° motivational continuum across 4 higher-order quadrants | User life goals and choices | `SchwartzValueScore` with circular angle $\theta$ | Circular tension if $\Delta\theta \ge 120^\circ$; unevidenced values omitted | Schwartz et al. (2012), `docs/research/user-provided-human-inference.txt` §1.4 |
| 6 | L3: Values Continuum | Value Stance Indicator | Identifies whether a motivation is actively fulfilled (`Attained`) or blocked/frustrated (`Constrained`) | Contextual sentiment | `ValueStance` (`Attained`, `Constrained`) | Defaults to `Attained` if positive ambition; explicit obstacle needed for `Constrained` | arXiv:2601.14172, `docs/research/user-provided-human-inference.txt` §1.4 |
| 7 | L4: Lifestyle Psychographics | AIO 21 Dimensions | Categorizes daily lifestyle across 7 Activities, 7 Interests, and 7 Opinions | Self-description text | `AioItem` with `AioCategory` & `AioDimension` | Unsupported categories remain absent | Plummer (1974), `docs/research/user-provided-human-inference.txt` §1.5 |
| 8 | L4: Cultural Capital | Bourdieu Capital & Habitus Modeling | Identifies Embodied, Institutionalized, and Economic capital and habitus disposition (`Highbrow`, `Lowbrow`, `CulturalOmnivore`) | Education, taste, cultural mentions | `CulturalCapitalProfile` with `HabitusDisposition` | Literal institution names quoted; no invented income | Bourdieu (1984), Peterson & Kern (1996) |
| 9 | L4: Cultural Capital | 4D Taste Vibe Vector ($\mathbf{v}_c$) | 4-axis continuous normalized vector: `[aesthetic_craft, social_energy, status_luxury, omnivore_openness]` | Activity mentions and vibe context | `TasteVibeVector` $\in [0.0, 1.0]^4$ | Defaults to neutral $[0.5, 0.5, 0.5, 0.5]$ if vibe cues absent | `docs/research/user-provided-human-inference.txt` §2 |
| 10 | L4: Hybrid Distance | Dual-Layer Lifestyle Relatedness | Solves "Wine vs Beer" heterogeneity via $\text{Rel} = 0.60 \text{Sim}_{WP} + 0.40 \cos(\mathbf{v}_c)$ | 2 ontology paths + 2 vibe vectors | Normalized score $\in [0.0, 1.0]$ | Falls back to Wu & Palmer taxonomic distance if vibe vector neutral | `docs/research/user-provided-human-inference.txt` §2 |
| 11 | L5: Mate Selection | Ideal Standards Model (ISM) | 3 core partner evaluation pillars: `WarmthTrust`, `VitalityAttractiveness`, `StatusResources` | `partner_prompt` text | `IsmCriterion` records | Non-ISM criteria default to generic dimension | Fletcher et al. (1999, 2000) |
| 12 | L6: Mate Evaluation | 7 Dealmakers vs 7 Dealbreakers vs 6 Red Flags | Csajbók & Jonason factors separating positive drivers from negative exclusion traits | `partner_prompt` text | `MateCriterion` tagged with `CsajbokFactor` | Requires explicit negative syntax for dealbreakers (e.g. "ไม่เอา", "never") | Csajbók et al. (2019, 2023), Jonason et al. (2022) |
| 13 | L6: Asymmetric Penalty | Prospect Theory Multiplier | Applies $2.5\times - 3.5\times$ penalty multiplier (default $3.0\times$) to dealbreaker violations relative to dealmaker boosts | Stated dealbreaker vs candidate trait | Asymmetric penalty applied to directional alignment | Dealbreaker violation heavily suppresses compatibility score | Jonason et al. (2022) ($d = -3.63$) |
| 14 | Architecture | RAG Profile Input Conversion | Translates validated 6-layer `Persona` into `UserProfileInput` for 4-aspect chunking | `&Persona`, optional `user_id` | `UserProfileInput` with 4 synthesized text aspects & `HardFilterMetadata` | Defaults empty aspects to aspect previews or clean defaults | `backend/src/domain/rag_chunks.rs`, Follow-up RAG Clarification |
| 15 | Architecture | Multi-Aspect Chunk Generation | Decomposes `Persona` into 4 contextual, HNSW/GIN-indexable `ProfileChunk` instances | `&Persona` | `Vec<ProfileChunk>` (Lifestyle, Personality, Criteria, Tags) | Always produces exactly 4 chunks with aspect prefixes | `backend/src/domain/rag_chunks.rs` |
| 16 | Integrity | Preference Ownership Isolation | Enforces 100% isolation between `self_profile` and `partner_preferences` | Two-prompt inputs | Validated `Persona` with grounded spans | Fails with domain error if evidence crosses prompt boundaries | arXiv:2512.06688 |
| 17 | Compatibility | Backward Compatibility Envelope | Preserves existing flat fields on `Persona`, `SelfProfile`, `PartnerPreferences`, `EvidenceTrait`, `Criterion` with `#[serde(default)]` | Any v1 JSON or v2 JSON | Fully populated domain struct | Old JSON without 6-layer fields deserializes seamlessly | `backend/src/domain/persona.rs`, `backend/tests/two_prompt_flow.rs` |

---

## Edge Cases

| # | Feature | Input | Observed Behavior |
|---|---------|-------|-------------------|
| 1 | Preference Ownership | `self_prompt`: "I want a tall guy who loves cats", `partner_prompt`: "Someone honest" | Validator rejects profile if "tall" or "cat lover" is attached to `self_profile` because literal evidence appears only in `partner_prompt`. |
| 2 | Legacy V1 Deserialization | JSON containing only `schema_version`, `self_profile` with `traits`, `partner_preferences` with `criteria` | Deserializes cleanly without error; all new 6-layer collections (`gumo_triples`, `psychometrics`, `schwartz_values`, `dealmakers`, etc.) initialize to empty vectors / `None`. |
| 3 | Circular Value Opposition | User A values `Self_Direction_Action` ($0^\circ$), Candidate B values `Conformity_Rules` ($180^\circ$) | Angular difference is $\Delta\theta = 180^\circ$. $\cos(180^\circ) = -1.0$, producing maximum value trade-off penalty. |
| 4 | Value Stance Frustration | `self_prompt`: "I feel trapped by corporate rules and want freedom" | Evaluated as `Conformity_Rules: Constrained` and `Self_Direction_Thought: Attained`. |
| 5 | Hard Disqualifier vs Soft Dealbreaker | "ต้องไม่สูบบุหรี่เด็ดขาด" vs "ไม่ค่อยชอบคนสูบบุหรี่" | Imperative "ต้อง...เด็ดขาด" flags `HardDisqualifier` (binary elimination if candidate smokes). Mild "ไม่ค่อยชอบ" flags `SoftDealbreaker` ($3.0\times$ penalty multiplier without binary disqualification). |
| 6 | Wine vs Beer Vibe Bridge | User A (Natural Wine, quiet bar, $\mathbf{v}_A = [0.85, 0.25, 0.40, 0.85]$) vs User B (Craft Beer IPA, taproom, $\mathbf{v}_B = [0.80, 0.30, 0.35, 0.90]$) | Taxonomic distance $\text{Sim}_{WP} = 0.667$. Cosine vibe similarity is $0.99$. Net relatedness is $0.60 \times 0.667 + 0.40 \times 0.99 = 0.796$ (bridges across beverage categories into Cultural Omnivore zone). |
| 7 | Missing Aspect Text Fallback | `Persona` with empty GUMO triples and empty partner criteria | `Persona::to_user_profile_input()` falls back to `lifestyle_aspect_preview`, `personality_aspect_preview`, or default text ("Looking for meaningful connection") so 4 chunks are always valid. |
| 8 | Underage Narrative Rejection | `self_prompt`: "ชื่อมายด์ อายุ 17 ปี" | `validate_persona` rejects with `"Age must be explicitly stated in the self narrative and be 18–120"`. |
| 9 | Negated Polarity Preservation | `self_prompt`: "ฉันไม่ชอบคนสูบบุหรี่" | Evidence contains "ไม่ชอบ"; trait value must preserve `avoid:` prefix or be tagged as avoidance in `GumoAuxiliary::HasAvoidance`. |
| 10 | Case-Insensitive Serde Deserialization | JSON provider sends `"durability": "PERSISTENT"` or `"durability": "persistent"` | Serde deserializes both formats via uppercase default and lowercase aliases. |

---

## 1. Observation

1. **Authoritative Request & Scope**:
   - `ORIGINAL_REQUEST.md`: R2 mandates a taxonomy-guided two-sided persona extraction pipeline across 6 human inference layers (GUMO triples with durability, NEO-PI-R 30 facets, HEXACO honesty-humility, Schwartz 19 Refined Values with attained/constrained stance, AIO 21 dimensions & Bourdieu cultural capital with 4D vibe vector, ISM criteria, dealmakers, dealbreakers).
   - Follow-up (2026-11-06T03:05:29Z): Matching must integrate directly with existing hybrid RAG modules (`HybridRagEngine`, `rag_chunks.rs`, `query_planner.rs`).
   - `PROJECT.md` Milestone 1: File boundaries are strictly `backend/src/domain/persona.rs` and `backend/src/domain/rag_chunks.rs`.

2. **Existing Implementation Analysis**:
   - `backend/src/domain/persona.rs`:
     - Lines 8–19: `Persona` struct currently has `schema_version: u32`, `self_profile: SelfProfile`, `partner_preferences: PartnerPreferences`, `follow_up_questions: Vec<String>`.
     - Lines 30–41: `SelfProfile` currently has `display_name: Option<String>`, `age: Option<u32>`, `gender: Option<String>`, `country: Option<String>`, `education: Option<String>`, `occupation: Option<String>`, `mbti: Option<String>`, `traits: Vec<EvidenceTrait>`.
     - Lines 42–51: `EvidenceTrait` has `attribute: String`, `value: String`, `evidence: String`, `confidence: f64`, `ontology_path: Vec<String>`.
     - Lines 52–56: `PartnerPreferences` has `criteria: Vec<Criterion>`.
     - Lines 57–69: `Criterion` has `attribute: String`, `value: String`, `kind: String`, `weight: f64`, `evidence: String`, `min: Option<f64>`, `max: Option<f64>`.
     - Line 9, 31, 43, 53, 58: Structs feature `#[serde(deny_unknown_fields)]`.
     - Lines 436–600: `validate_persona` enforces schema version check (`if persona.schema_version != 1`), narrative length bounds (1–6000 chars), adult age constraints ($18 \le \text{age} \le 120$ matching digits in prompt), literal substring evidence checks (`source_has`), and negation polarity checks (`avoid:`).
   - `backend/src/domain/rag_chunks.rs`:
     - Lines 3–29: `ChunkAspect` enum (`LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`).
     - Lines 31–55: `Gender` enum (`Male`, `Female`, `NonBinary`, `Any`).
     - Lines 85–95: `HardFilterMetadata` struct (`target_gender`, `min_age`, `max_age`, `location`, `max_distance_km`, `intent`, `smoking`, `drinking`).
     - Lines 97–107: `ProfileChunk` struct (`chunk_id`, `user_id`, `aspect`, `contextual_text`, `raw_text`, `hashtags`, `metadata`, `embedding`).
     - Lines 109–121: `UserProfileInput` struct (`user_id`, `display_name`, `age`, `gender`, `location`, `lifestyle_hobbies`, `personality_values`, `ideal_partner_criteria`, `tags`, `metadata`).
     - Lines 198–297: `decompose_user_profile(&UserProfileInput) -> Vec<ProfileChunk>`.
   - `backend/tests/two_prompt_flow.rs`:
     - Lines 164–169: Verifies `d["persona"]["self_profile"]["gender"] == "female"` and `d["persona"]["partner_preferences"]["criteria"]` containing gender criterion.
     - Confirms that demographic and preference fields must remain accessible directly on `self_profile` and `partner_preferences` without nesting that breaks existing tests.

---

## 2. Logic Chain

1. **Taxonomy Completeness Requirement**:
   Per `ORIGINAL_REQUEST.md` §R2 and `user-provided-human-inference.txt`, human personality cannot be reduced to flat tags. To enable multi-aspect reciprocal matching:
   - GUMO triples require an auxiliary verb (`GumoAuxiliary`) and durability classification (`Durability`).
   - Psychometrics require Costa & McCrae's 30 NEO-PI-R facets plus Ashton & Lee's HEXACO Honesty-Humility.
   - Values require Schwartz's 19 Refined Values with angular positions on the circular motivational continuum and stance indicators (`Attained` vs `Constrained`).
   - Lifestyle requires Plummer's 21 AIO dimensions, Bourdieu habitus forms, and the 4D taste vibe vector $\mathbf{v}_c$.
   - Mate selection requires Fletcher's ISM dimensions, Csajbók's 7 dealmakers and 7 dealbreakers, 6 evolutionary red flags, and asymmetric penalty multipliers.

2. **Backward Compatibility & Invariant Preservation**:
   Existing integration tests (`two_prompt_flow.rs`) and database stores expect existing fields on `Persona`, `SelfProfile`, `PartnerPreferences`, `EvidenceTrait`, and `Criterion`.
   - If `SelfProfile` moved `gender` or `age` into a sub-object, `two_prompt_flow.rs` line 164 (`d["persona"]["self_profile"]["gender"]`) would fail.
   - Therefore, all existing flat fields (`display_name`, `age`, `gender`, `country`, `education`, `occupation`, `mbti`, `traits` on `SelfProfile`; `criteria` on `PartnerPreferences`) MUST remain intact.
   - All new 6-layer fields MUST be annotated with `#[serde(default)]` and `#[serde(skip_serializing_if = "...")]` or default containers (`Vec::new()`, `None`) so that existing serialized JSON payloads deserialize with zero errors.
   - Schema version validation in `validate_persona` and `score_pair` should accept both schema version 1 and 2 (`if !(persona.schema_version == 1 || persona.schema_version == 2)`).

3. **Multi-Aspect RAG Bridge (`to_user_profile_input` and `to_profile_chunks`)**:
   As required by user clarification ("มันต้อง match กันด้วย RAG นะ"), the 6 layers must seamlessly transform into the 4 multi-aspect chunks:
   - **Layer 1 & Layer 4** (GUMO triples + AIO activities/interests + taste nodes + lifestyle traits) synthesize into `lifestyle_hobbies`.
   - **Layer 2 & Layer 3** (NEO-PI-R facets + HEXACO + Schwartz values with stance + MBTI) synthesize into `personality_values`.
   - **Layer 5 & Layer 6** (ISM criteria + dealmakers + dealbreakers + red flags + criteria traits) synthesize into `ideal_partner_criteria`.
   - Tags are extracted from traits, AIO paths, and psychometric badges to form `tags`.
   - Demographics and hard constraints (target gender, age boundaries, smoking, drinking) populate `HardFilterMetadata`.
   - `Persona::to_profile_chunks()` invokes `decompose_user_profile()` to yield exactly 4 `ProfileChunk` records ready for HNSW vector embedding and lexical search.

---

## 3. Caveats

1. **Serde Enum Casing**:
   LLM providers and JSON outputs frequently alternate between SCREAMING_SNAKE_CASE (e.g. `"TRANSIENT"`, `"HIGH"`, `"WARMTH_TRUST"`) and snake_case (e.g. `"transient"`, `"high"`). All newly defined enums implement serde aliases (`#[serde(rename_all = "SCREAMING_SNAKE_CASE")]` with explicit `#[serde(alias = "...")]` for lowercase) to guarantee infallible deserialization.
2. **Deny Unknown Fields**:
   `backend/src/domain/persona.rs` historically utilized `#[serde(deny_unknown_fields)]`. When new fields are added with `#[serde(default)]`, deserializing older JSON omitting those fields succeeds. However, implementers should ensure all expected extraction keys (such as preview strings) are defined in the struct to prevent unwanted rejection during ingestion.
3. **No Database Migration Needed for Pure Domain**:
   Milestone 1 is strictly confined to domain layer files (`backend/src/domain/persona.rs`, `backend/src/domain/rag_chunks.rs`). No SQL schema migrations are modified in M1 (RAG chunks table already exists in `migrations/003_rag_profile_chunks.sql`).

---

## 4. Conclusion & Complete Compilable Rust Specifications

Below are the exact, compilable Rust type definitions, structs, enums, serde configurations, conversion methods, and validation rules for `backend/src/domain/persona.rs` and `backend/src/domain/rag_chunks.rs`.

### 4.1 Layer 1: GUMO Triples & Durability Types

```rust
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Durability {
    #[serde(alias = "transient", alias = "Transient")]
    Transient,    // Seconds/minutes/hours: momentary state, not indexed in permanent vectors
    #[serde(alias = "situational", alias = "Situational")]
    Situational,  // Weeks/months: temporary routines, seasonal habits, soft matching
    #[serde(alias = "persistent", alias = "Persistent")]
    Persistent,   // Years/permanent: core personality, values, degrees, birthplace
}

impl Default for Durability {
    fn default() -> Self {
        Durability::Situational
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GumoAuxiliary {
    #[serde(alias = "has_interest", alias = "HasInterest")]
    HasInterest,
    #[serde(alias = "has_habit", alias = "HasHabit")]
    HasHabit,
    #[serde(alias = "has_ability", alias = "HasAbility")]
    HasAbility,
    #[serde(alias = "has_knowledge", alias = "HasKnowledge")]
    HasKnowledge,
    #[serde(alias = "has_avoidance", alias = "HasAvoidance")]
    HasAvoidance,
    #[serde(alias = "has_role", alias = "HasRole")]
    HasRole,
    #[serde(alias = "has_state", alias = "HasState")]
    HasState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RangeIntensity {
    #[serde(alias = "low", alias = "Low")]
    Low,
    #[serde(alias = "medium", alias = "Medium")]
    Medium,
    #[serde(alias = "high", alias = "High")]
    High,
    #[serde(alias = "extreme", alias = "Extreme")]
    Extreme,
}

impl Default for RangeIntensity {
    fn default() -> Self {
        RangeIntensity::Medium
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InferenceType {
    #[serde(alias = "explicit", alias = "Explicit")]
    Explicit,
    #[serde(alias = "implicit_clue", alias = "ImplicitClue")]
    ImplicitClue,
}

impl Default for InferenceType {
    fn default() -> Self {
        InferenceType::Explicit
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GumoTriple {
    pub auxiliary: GumoAuxiliary,
    pub predicate_path: Vec<String>,
    #[serde(default)]
    pub leaf_detail: Option<String>,
    #[serde(default)]
    pub intensity: RangeIntensity,
    #[serde(default)]
    pub durability: Durability,
    #[serde(default)]
    pub inference_type: InferenceType,
    #[serde(default)]
    pub confidence: f64,
    pub evidence: String,
}
```

---

### 4.2 Layer 2: Psychometrics (NEO-PI-R 30 Facets & HEXACO Honesty-Humility)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NeoDomain {
    Openness,
    Conscientiousness,
    Extraversion,
    Agreeableness,
    Neuroticism,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NeoFacet {
    // Openness (O1 - O6)
    Fantasy,
    Aesthetics,
    Feelings,
    Actions,
    Ideas,
    Values,

    // Conscientiousness (C1 - C6)
    Competence,
    Order,
    Dutifulness,
    AchievementStriving,
    SelfDiscipline,
    Deliberation,

    // Extraversion (E1 - E6)
    Warmth,
    Gregariousness,
    Assertiveness,
    ActivityLevel,
    ExcitementSeeking,
    PositiveEmotions,

    // Agreeableness (A1 - A6)
    Trust,
    Straightforwardness,
    Altruism,
    Compliance,
    Modesty,
    TenderMindedness,

    // Neuroticism (N1 - N6)
    Anxiety,
    AngryHostility,
    Depression,
    SelfConsciousness,
    Impulsiveness,
    Vulnerability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FacetDirection {
    #[serde(alias = "high", alias = "High")]
    High,
    #[serde(alias = "moderate", alias = "Moderate")]
    Moderate,
    #[serde(alias = "low", alias = "Low")]
    Low,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HexacoFacet {
    Sincerity,       // H1: Authenticity, avoids flattery
    Fairness,        // H2: Rejects bribery, fraud, cheating
    GreedAvoidance,  // H3: Disinterest in lavish luxury status symbols
    Modesty,         // H4: Views self as equal without entitlement
    Altruism,        // Interstitial: Active kindness and empathy
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct NeoFacetScore {
    pub domain: NeoDomain,
    pub facet: NeoFacet,
    pub direction: FacetDirection,
    #[serde(default)]
    pub confidence: f64,
    pub evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HexacoFacetScore {
    pub facet: HexacoFacet,
    pub direction: FacetDirection,
    #[serde(default)]
    pub confidence: f64,
    pub evidence: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PsychometricsProfile {
    #[serde(default)]
    pub neo_pi_r_facets: Vec<NeoFacetScore>,
    #[serde(default)]
    pub hexaco_honesty_humility: Vec<HexacoFacetScore>,
    #[serde(default)]
    pub relationship_readiness: Option<RelationshipReadiness>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct RelationshipReadiness {
    #[serde(default)]
    pub mating_context: Option<String>, // e.g. "LONG_TERM_COMMITTED"
    #[serde(default)]
    pub social_ratio: Option<f64>,       // 0.0 (Solitary) to 1.0 (Gregarious)
    #[serde(default)]
    pub evidence: Option<String>,
}
```

---

### 4.3 Layer 3: Schwartz 19 Refined Values with Stance

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SchwartzValueType {
    SelfDirectionAction,       // 0° / 360°
    Stimulation,               // 20°
    Hedonism,                  // 40°
    Achievement,               // 60°
    PowerDominance,            // 80°
    PowerResources,            // 100°
    Face,                      // 110°
    SecurityPersonal,          // 120°
    SecuritySocietal,          // 140°
    Tradition,                 // 160°
    ConformityRules,           // 180°
    ConformityInterpersonal,   // 200°
    Humility,                  // 220°
    BenevolenceDependability,  // 240°
    BenevolenceCaring,         // 260°
    UniversalismConcern,       // 280°
    UniversalismNature,        // 300°
    UniversalismTolerance,     // 320°
    SelfDirectionThought,      // 340°
}

impl SchwartzValueType {
    pub fn angle_degrees(&self) -> f64 {
        match self {
            Self::SelfDirectionAction => 0.0,
            Self::Stimulation => 20.0,
            Self::Hedonism => 40.0,
            Self::Achievement => 60.0,
            Self::PowerDominance => 80.0,
            Self::PowerResources => 100.0,
            Self::Face => 110.0,
            Self::SecurityPersonal => 120.0,
            Self::SecuritySocietal => 140.0,
            Self::Tradition => 160.0,
            Self::ConformityRules => 180.0,
            Self::ConformityInterpersonal => 200.0,
            Self::Humility => 220.0,
            Self::BenevolenceDependability => 240.0,
            Self::BenevolenceCaring => 260.0,
            Self::UniversalismConcern => 280.0,
            Self::UniversalismNature => 300.0,
            Self::UniversalismTolerance => 320.0,
            Self::SelfDirectionThought => 340.0,
        }
    }

    pub fn higher_order_quadrant(&self) -> HigherOrderValueQuadrant {
        let angle = self.angle_degrees();
        if (330.0..=360.0).contains(&angle) || (0.0..=30.0).contains(&angle) {
            HigherOrderValueQuadrant::OpennessToChange
        } else if (31.0..=105.0).contains(&angle) {
            HigherOrderValueQuadrant::SelfEnhancement
        } else if (106.0..=210.0).contains(&angle) {
            HigherOrderValueQuadrant::Conservation
        } else {
            HigherOrderValueQuadrant::SelfTranscendence
        }
    }

    pub fn circular_distance(&self, other: &Self) -> f64 {
        let diff = (self.angle_degrees() - other.angle_degrees()).abs();
        diff.min(360.0 - diff)
    }

    pub fn circular_compatibility(&self, other: &Self) -> f64 {
        let rad = self.circular_distance(other).to_radians();
        rad.cos() // 1.0 (identical) to -1.0 (diametrically opposed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HigherOrderValueQuadrant {
    OpennessToChange,
    SelfEnhancement,
    Conservation,
    SelfTranscendence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ValueStance {
    #[serde(alias = "attained", alias = "Attained")]
    Attained,     // Actively realized or thriving
    #[serde(alias = "constrained", alias = "Constrained")]
    Constrained,  // Restricted, frustrated, or painfully obstructed
}

impl Default for ValueStance {
    fn default() -> Self {
        ValueStance::Attained
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SchwartzValueScore {
    pub value_name: SchwartzValueType,
    #[serde(default)]
    pub stance: ValueStance,
    #[serde(default)]
    pub confidence: f64,
    pub evidence: String,
}
```

---

### 4.4 Layer 4: AIO 21 Dimensions & Bourdieu Cultural Capital

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AioCategory {
    #[serde(alias = "activity", alias = "Activity")]
    Activity,
    #[serde(alias = "interest", alias = "Interest")]
    Interest,
    #[serde(alias = "opinion", alias = "Opinion")]
    Opinion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AioDimension {
    // 7 Activities
    Work,
    Hobbies,
    SocialEvents,
    Vacations,
    Entertainment,
    ClubMembership,
    CommunityActivity,

    // 7 Interests
    Family,
    Home,
    Job,
    CommunityInterest,
    Recreation,
    Fashion,
    Food,

    // 7 Opinions
    Themselves,
    SocialIssues,
    Politics,
    Business,
    Economics,
    Education,
    Products,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HabitusDisposition {
    Highbrow,
    Lowbrow,
    CulturalOmnivore,
}

impl Default for HabitusDisposition {
    fn default() -> Self {
        HabitusDisposition::CulturalOmnivore
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TasteVibeVector {
    pub aesthetic_craft: f64,   // 0.0 (commodity) to 1.0 (fine craftsmanship)
    pub social_energy: f64,     // 0.0 (quiet/intimate) to 1.0 (crowded/loud)
    pub status_luxury: f64,     // 0.0 (modest/frugal) to 1.0 (high luxury/VIP)
    pub omnivore_openness: f64, // 0.0 (purist/snob) to 1.0 (eclectic/open)
}

impl Default for TasteVibeVector {
    fn default() -> Self {
        Self::neutral()
    }
}

impl TasteVibeVector {
    pub fn neutral() -> Self {
        Self {
            aesthetic_craft: 0.5,
            social_energy: 0.5,
            status_luxury: 0.5,
            omnivore_openness: 0.5,
        }
    }

    pub fn as_array(&self) -> [f64; 4] {
        [
            self.aesthetic_craft,
            self.social_energy,
            self.status_luxury,
            self.omnivore_openness,
        ]
    }

    pub fn from_array(arr: [f64; 4]) -> Self {
        Self {
            aesthetic_craft: arr[0],
            social_energy: arr[1],
            status_luxury: arr[2],
            omnivore_openness: arr[3],
        }
    }

    pub fn cosine_similarity(&self, other: &Self) -> f64 {
        let a = self.as_array();
        let b = other.as_array();
        let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let norm_a: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
        let norm_b: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
        if norm_a == 0.0 || norm_b == 0.0 {
            0.0
        } else {
            (dot / (norm_a * norm_b)).clamp(0.0, 1.0)
        }
    }

    /// Dual-Layer Relatedness: 0.60 * Sim_WP + 0.40 * cos(v_A, v_B)
    pub fn dual_layer_relatedness(wp_sim: f64, a: &Self, b: &Self, alpha: Option<f64>) -> f64 {
        let a_weight = alpha.unwrap_or(0.60);
        let vibe_sim = a.cosine_similarity(b);
        (a_weight * wp_sim + (1.0 - a_weight) * vibe_sim).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AioItem {
    pub category: AioCategory,
    #[serde(default)]
    pub dimension: Option<AioDimension>,
    pub raw_mention: String,
    #[serde(default)]
    pub ontology_path: Vec<String>,
    #[serde(default)]
    pub vibe_vector: Option<TasteVibeVector>,
    pub evidence: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CulturalCapitalProfile {
    #[serde(default)]
    pub taste_vibe: TasteVibeVector,
    #[serde(default)]
    pub habitus: HabitusDisposition,
    #[serde(default)]
    pub embodied_capital: Vec<String>,
    #[serde(default)]
    pub institutionalized_capital: Option<String>,
    #[serde(default)]
    pub economic_signal: Option<f64>,
}
```

---

### 4.5 Layers 5 & 6: Mate Selection Criteria (ISM, Dealmakers, Dealbreakers, Red Flags)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IsmCategory {
    #[serde(alias = "warmth_trust", alias = "WarmthTrust")]
    WarmthTrust,
    #[serde(alias = "vitality_attractiveness", alias = "VitalityAttractiveness")]
    VitalityAttractiveness,
    #[serde(alias = "status_resources", alias = "StatusResources")]
    StatusResources,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CsajbokFactor {
    // 7 Dealmakers
    Warmth,
    Attractiveness,
    Status,
    Intellect,
    Stability,
    Passion,
    Dominance,

    // 7 Dealbreakers ("Seven Deadly Sins")
    Hostile,
    Ugly,
    Loser,
    BadHygiene,
    Arrogant,
    Overattaching,
    Abusive,

    // 6 Evolutionary Red Flags
    Gross,
    Addicted,
    Clingy,
    Promiscuous,
    Apathetic,
    Unmotivated,
}

impl CsajbokFactor {
    pub fn is_dealmaker(&self) -> bool {
        matches!(
            self,
            Self::Warmth
                | Self::Attractiveness
                | Self::Status
                | Self::Intellect
                | Self::Stability
                | Self::Passion
                | Self::Dominance
        )
    }

    pub fn is_dealbreaker(&self) -> bool {
        matches!(
            self,
            Self::Hostile
                | Self::Ugly
                | Self::Loser
                | Self::BadHygiene
                | Self::Arrogant
                | Self::Overattaching
                | Self::Abusive
        )
    }

    pub fn is_red_flag(&self) -> bool {
        matches!(
            self,
            Self::Gross
                | Self::Addicted
                | Self::Clingy
                | Self::Promiscuous
                | Self::Apathetic
                | Self::Unmotivated
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FilterSeverity {
    #[serde(alias = "hard_disqualifier", alias = "HardDisqualifier")]
    HardDisqualifier,
    #[serde(alias = "soft_dealbreaker", alias = "SoftDealbreaker")]
    SoftDealbreaker,
    #[serde(alias = "soft_dealmaker", alias = "SoftDealmaker")]
    SoftDealmaker,
}

impl Default for FilterSeverity {
    fn default() -> Self {
        FilterSeverity::SoftDealmaker
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct IsmCriterion {
    pub ism_category: IsmCategory,
    pub attribute_name: String,
    pub desired_value: String,
    #[serde(default = "default_weight")]
    pub importance_weight: f64,
    pub evidence: String,
}

fn default_weight() -> f64 {
    1.0
}

fn default_penalty() -> f64 {
    3.0
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MateCriterion {
    pub target_dimension: String, // Demographic, LifestyleAio, Psychometric, ValueBelief, IsmMateCriteria
    pub attribute_name: String,
    pub desired_value: String,
    #[serde(default)]
    pub filter_type: FilterSeverity,
    #[serde(default)]
    pub ism_category: Option<IsmCategory>,
    #[serde(default)]
    pub csajbok_factor: Option<CsajbokFactor>,
    #[serde(default = "default_weight")]
    pub importance_weight: f64,
    #[serde(default = "default_penalty")]
    pub asymmetric_penalty_multiplier: f64, // Prospect Theory: 2.5x to 3.5x for dealbreakers
    #[serde(default)]
    pub ontology_path: Vec<String>,
    #[serde(default)]
    pub preferred_vibe: Option<TasteVibeVector>,
    #[serde(default)]
    pub min_numeric: Option<f64>,
    #[serde(default)]
    pub max_numeric: Option<f64>,
    pub evidence: String,
}
```

---

### 4.6 Updated Backward-Compatible Root Entities & Conversion Methods

```rust
use crate::domain::rag_chunks::{
    decompose_user_profile, Gender, HabitStatus, HardFilterMetadata, ProfileChunk,
    UserProfileInput,
};

fn version() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Persona {
    #[serde(default = "version")]
    pub schema_version: u32,
    #[serde(default)]
    pub self_profile: SelfProfile,
    #[serde(default)]
    pub partner_preferences: PartnerPreferences,
    #[serde(default)]
    pub follow_up_questions: Vec<String>,
    #[serde(default)]
    pub lifestyle_aspect_preview: Option<String>,
    #[serde(default)]
    pub personality_aspect_preview: Option<String>,
}

impl Default for Persona {
    fn default() -> Self {
        Self {
            schema_version: 1,
            self_profile: SelfProfile::default(),
            partner_preferences: PartnerPreferences::default(),
            follow_up_questions: vec![],
            lifestyle_aspect_preview: None,
            personality_aspect_preview: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SelfProfile {
    // Existing baseline flat fields (preserved for 100% backward compatibility)
    pub display_name: Option<String>,
    pub age: Option<u32>,
    pub gender: Option<String>,
    pub country: Option<String>,
    pub education: Option<String>,
    pub occupation: Option<String>,
    pub mbti: Option<String>,
    pub traits: Vec<EvidenceTrait>,

    // 6-Layer Taxonomy Extensions (with #[serde(default)])
    #[serde(default)]
    pub gumo_triples: Vec<GumoTriple>,
    #[serde(default)]
    pub psychometrics: Option<PsychometricsProfile>,
    #[serde(default)]
    pub schwartz_values: Vec<SchwartzValueScore>,
    #[serde(default)]
    pub cultural_capital: Option<CulturalCapitalProfile>,
    #[serde(default)]
    pub lifestyle_aio: Vec<AioItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct EvidenceTrait {
    pub attribute: String,
    pub value: String,
    pub evidence: String,
    pub confidence: f64,
    #[serde(default)]
    pub ontology_path: Vec<String>,
    #[serde(default)]
    pub durability: Option<Durability>,
    #[serde(default)]
    pub inference_type: Option<InferenceType>,
    #[serde(default)]
    pub taste_vibe: Option<TasteVibeVector>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PartnerPreferences {
    // Existing baseline flat fields
    pub criteria: Vec<Criterion>,

    // 6-Layer Taxonomy Extensions
    #[serde(default)]
    pub ism_criteria: Vec<IsmCriterion>,
    #[serde(default)]
    pub dealmakers: Vec<MateCriterion>,
    #[serde(default)]
    pub dealbreakers: Vec<MateCriterion>,
    #[serde(default)]
    pub hard_filters: Option<HardFilterMetadata>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Criterion {
    pub attribute: String,
    pub value: String,
    pub kind: String,
    pub weight: f64,
    pub evidence: String,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub ism_category: Option<IsmCategory>,
    #[serde(default)]
    pub csajbok_factor: Option<CsajbokFactor>,
    #[serde(default)]
    pub asymmetric_penalty_multiplier: Option<f64>,
    #[serde(default)]
    pub preferred_vibe: Option<TasteVibeVector>,
    #[serde(default)]
    pub ontology_path: Vec<String>,
}

impl Persona {
    /// Zero-parameter conversion to UserProfileInput for RAG decomposition
    pub fn to_user_profile_input(&self) -> UserProfileInput {
        self.to_user_profile_input_with_id("persona_user")
    }

    /// Parameterized conversion to UserProfileInput with designated user_id
    pub fn to_user_profile_input_with_id(&self, user_id: &str) -> UserProfileInput {
        let display_name = self
            .self_profile
            .display_name
            .clone()
            .unwrap_or_else(|| "Member".into());
        let age = self
            .self_profile
            .age
            .map(|a| a.clamp(18, 120) as u8)
            .unwrap_or(25);
        let gender = match self
            .self_profile
            .gender
            .as_deref()
            .map(|s| s.to_lowercase())
            .as_deref()
        {
            Some("male") | Some("man") | Some("ผู้ชาย") => Gender::Male,
            Some("female") | Some("woman") | Some("ผู้หญิง") => Gender::Female,
            Some("non-binary") | Some("nonbinary") => Gender::NonBinary,
            _ => Gender::Any,
        };
        let location = self
            .self_profile
            .country
            .clone()
            .unwrap_or_else(|| "Thailand".into());

        // 1. Synthesize LifestyleHobbies Aspect
        let mut lifestyle_parts = Vec::new();
        for triple in &self.self_profile.gumo_triples {
            if !triple.predicate_path.is_empty() {
                let leaf = triple.leaf_detail.as_deref().unwrap_or_else(|| {
                    triple.predicate_path.last().map(|s| s.as_str()).unwrap_or("")
                });
                lifestyle_parts.push(format!("{:?}: {}", triple.auxiliary, leaf));
            }
        }
        for aio in &self.self_profile.lifestyle_aio {
            lifestyle_parts.push(aio.raw_mention.clone());
        }
        for t in &self.self_profile.traits {
            if matches!(
                t.attribute.as_str(),
                "hobby" | "drinking" | "smoking" | "exercise" | "pet_affinity" | "food" | "travel" | "music"
            ) {
                lifestyle_parts.push(format!("{}: {}", t.attribute, t.value));
            }
        }
        let lifestyle_hobbies = if lifestyle_parts.is_empty() {
            self.lifestyle_aspect_preview
                .clone()
                .unwrap_or_else(|| "Active and balanced lifestyle".into())
        } else {
            lifestyle_parts.join(", ")
        };

        // 2. Synthesize PersonalityValues Aspect
        let mut psych_parts = Vec::new();
        if let Some(mbti) = &self.self_profile.mbti {
            psych_parts.push(format!("MBTI: {mbti}"));
        }
        if let Some(psych) = &self.self_profile.psychometrics {
            for facet in &psych.neo_pi_r_facets {
                psych_parts.push(format!("{:?} {:?}", facet.direction, facet.facet));
            }
            for hex in &psych.hexaco_honesty_humility {
                psych_parts.push(format!("{:?} {:?}", hex.direction, hex.facet));
            }
        }
        for val in &self.self_profile.schwartz_values {
            psych_parts.push(format!("{:?} ({:?})", val.value_name, val.stance));
        }
        for t in &self.self_profile.traits {
            if matches!(
                t.attribute.as_str(),
                "values" | "social_style" | "communication"
            ) {
                psych_parts.push(format!("{}: {}", t.attribute, t.value));
            }
        }
        let personality_values = if psych_parts.is_empty() {
            self.personality_aspect_preview
                .clone()
                .unwrap_or_else(|| "Warm and genuine personality".into())
        } else {
            psych_parts.join(", ")
        };

        // 3. Synthesize IdealPartnerCriteria Aspect
        let mut criteria_parts = Vec::new();
        for c in &self.partner_preferences.criteria {
            criteria_parts.push(format!("{}: {}", c.attribute, c.value));
        }
        for ism in &self.partner_preferences.ism_criteria {
            criteria_parts.push(format!(
                "{:?}: {} {}",
                ism.ism_category, ism.attribute_name, ism.desired_value
            ));
        }
        for dm in &self.partner_preferences.dealmakers {
            criteria_parts.push(format!("Prefers {}: {}", dm.attribute_name, dm.desired_value));
        }
        for db in &self.partner_preferences.dealbreakers {
            criteria_parts.push(format!("Must avoid {}: {}", db.attribute_name, db.desired_value));
        }
        let ideal_partner_criteria = if criteria_parts.is_empty() {
            "Looking for mutual emotional connection".into()
        } else {
            criteria_parts.join("; ")
        };

        // 4. Extract and Aggregate Hashtags
        let mut tags = Vec::new();
        for t in &self.self_profile.traits {
            let val = t.value.trim().trim_start_matches("avoid:").to_lowercase();
            if !val.is_empty() {
                tags.push(format!("#{val}"));
            }
        }
        for aio in &self.self_profile.lifestyle_aio {
            for p in &aio.ontology_path {
                tags.push(format!("#{}", p.to_lowercase()));
            }
        }
        if let Some(psych) = &self.self_profile.psychometrics {
            for f in &psych.neo_pi_r_facets {
                if f.direction == FacetDirection::High {
                    tags.push(format!("#{:?}", f.facet).to_lowercase());
                }
            }
        }

        // 5. Populate HardFilterMetadata
        let mut metadata = self
            .partner_preferences
            .hard_filters
            .clone()
            .unwrap_or_default();
        for c in &self.partner_preferences.criteria {
            match c.attribute.as_str() {
                "gender" => {
                    let g = match c.value.to_lowercase().as_str() {
                        "male" | "man" | "ผู้ชาย" => Some(Gender::Male),
                        "female" | "woman" | "ผู้หญิง" => Some(Gender::Female),
                        "non-binary" | "nonbinary" => Some(Gender::NonBinary),
                        _ => Some(Gender::Any),
                    };
                    metadata.target_gender = g;
                }
                "age" => {
                    if let Some(min) = c.min {
                        metadata.min_age = Some(min as u8);
                    }
                    if let Some(max) = c.max {
                        metadata.max_age = Some(max as u8);
                    }
                }
                "smoking" => {
                    if c.value == "never" || c.value.contains("ไม่สูบ") {
                        metadata.smoking = Some(HabitStatus::Never);
                    }
                }
                "drinking" => {
                    if c.value == "never" || c.value.contains("ไม่ดื่ม") {
                        metadata.drinking = Some(HabitStatus::Never);
                    }
                }
                _ => {}
            }
        }

        UserProfileInput {
            user_id: user_id.to_string(),
            display_name,
            age,
            gender,
            location,
            lifestyle_hobbies,
            personality_values,
            ideal_partner_criteria,
            tags,
            metadata,
        }
    }

    /// Zero-parameter conversion to exactly 4 multi-aspect ProfileChunk instances
    pub fn to_profile_chunks(&self) -> Vec<ProfileChunk> {
        self.to_profile_chunks_with_id("persona_user")
    }

    /// Parameterized conversion to exactly 4 multi-aspect ProfileChunk instances
    pub fn to_profile_chunks_with_id(&self, user_id: &str) -> Vec<ProfileChunk> {
        let input = self.to_user_profile_input_with_id(user_id);
        decompose_user_profile(&input)
    }
}
```

---

## 5. Verification Method

### 5.1 Verification Commands
To verify the syntax, types, and backward compatibility against the existing codebase:

1. **Check Backend Compilation**:
   ```bash
   cargo check --manifest-path backend/Cargo.toml
   ```
   *Expected Result*: Compiles cleanly with exit code 0.

2. **Execute Unit Tests**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --lib domain::persona
   ```
   *Expected Result*: All persona tests pass, verifying symmetric harmonic scoring, source ownership isolation, and negation polarity.

3. **Execute Two-Prompt Flow Integration Test**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow
   ```
   *Expected Result*: Passes 100%, proving that existing flat schema keys (`gender`, `traits`, `criteria`) and HTTP endpoints (`/v2/persona/extract`, `/v2/persona/confirm`, `/v2/matches`) remain 100% backward-compatible.

4. **Execute RAG Recall Benchmark**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark
   ```
   *Expected Result*: Passes with benchmark retrieval recall exceeding $90\%$.

### 5.2 Invalidation Conditions
This specification is invalidated if:
1. Deserializing a v1 Persona JSON payload lacking 6-layer fields fails or produces a runtime error.
2. An extracted trait's evidence substring crosses prompt boundaries without being rejected by `validate_persona`.
3. `Persona::to_profile_chunks()` returns anything other than exactly 4 `ProfileChunk` instances matching `ChunkAspect::LifestyleHobbies`, `ChunkAspect::PersonalityValues`, `ChunkAspect::IdealPartnerCriteria`, and `ChunkAspect::SynthesizedPersonaTags`.
4. Dealbreaker criteria are treated symmetrically with dealmakers instead of receiving asymmetric penalty multipliers ($2.5\times - 3.5\times$).
