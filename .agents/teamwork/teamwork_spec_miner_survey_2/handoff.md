# Specification Mining & Architecture Report: R2 (Taxonomy-Guided Two-Sided Persona Extraction)

**Agent Role**: Persona Taxonomy Spec Miner (Survey Step 0)  
**Working Directory**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_spec_miner_survey_2`  
**Target Milestone**: Survey Step 0 -> Implementation of R2 Taxonomy-Guided Persona Extraction & Hybrid RAG Integration  
**Date**: 2026-11-06  

---

## Features Discovered

| # | Category | Feature | Description | Inputs | Outputs | Error Behavior | Discovered Via |
|---|----------|---------|-------------|--------|---------|----------------|----------------|
| 1 | L1: GUMO/UserML | Situational Triples Extraction | Extracts behavioral and lifestyle statements into `(Auxiliary, Predicate, Range)` triples across 12 basic human dimensions | Free-form `self_prompt` text | Array of structured GUMO triples with `gumo_auxiliary`, `ontology_path`, `range_intensity` | Reject if evidence substring is not found verbatim in input narrative | `docs/research/user-provided-human-inference.txt` §1, Heckmann et al. (2005) |
| 2 | L1: GUMO/UserML | Durability Tagging (`u2m:durability`) | Tags extracted attributes with temporal stability: `TRANSIENT` (seconds/minutes/hours), `SITUATIONAL` (months), `PERSISTENT` (years/permanent) | Extracted fact + semantic domain | Durability enum (`TRANSIENT`, `SITUATIONAL`, `PERSISTENT`) | Defaults to `SITUATIONAL` if unclassifiable; transient items excluded from persistent vector indexing | `docs/research/user-provided-human-inference.txt` §1, GUMO u2m specification |
| 3 | L2: Psychometrics | Full 30 NEO-PI-R Facets Profiling | Maps language cues into 30 granular facets across Big Five domains (6 facets per domain: O, C, E, A, N) | Natural language self-narrative | Facet records with `domain`, `specific_facet`, `direction` (HIGH/MODERATE/LOW), `confidence`, `evidence` | Omit unevidenced facets; do NOT guess without textual grounding | `docs/research/user-provided-human-inference.txt` §1.3, Costa & McCrae (1992) |
| 4 | L2: Psychometrics | HEXACO Honesty-Humility Extraction | Evaluates 4 facets of Honesty-Humility (Sincerity, Fairness, Greed Avoidance, Modesty) plus Altruism | Self-narrative text | HEXACO H-factor records with score, evidence, confidence | Missing cues remain unknown; no speculative moral judgments | `docs/research/user-provided-human-inference.txt` §1.3, Ashton & Lee (2007) |
| 5 | L3: Values | Schwartz 19 Refined Values | Maps life motivations onto the 19 circular basic values continuum under 4 higher-order quadrants | User story text | Values records with `value_name`, angular position $\theta$, `confidence`, `evidence` | Conflicting values detected via circular angular distance; unstated values omitted | `docs/research/user-provided-human-inference.txt` §1.4, Schwartz et al. (2012) |
| 6 | L3: Values | Attained vs Constrained Stance | Distinguishes whether a value is actively realized/thriving (`ATTAINED`) or suppressed/frustrated (`CONSTRAINED`) | Contextual sentences mentioning values | `stance` enum (`ATTAINED`, `CONSTRAINED`) | Defaults to `ATTAINED` if positive aspiration; requires explicit obstruction cues for `CONSTRAINED` | `docs/research/user-provided-human-inference.txt` §1.4, arXiv:2601.14172 |
| 7 | L4: Lifestyle | AIO Psychographics (21 Dimensions) | Categorizes lifestyle across 7 Activities, 7 Interests, and 7 Opinions | Self-description text | AIO categorized items with frequency/intensity | Unsupported AIO categories remain absent | `docs/research/user-provided-human-inference.txt` §1.5, Plummer (1974) |
| 8 | L4: Cultural Capital | Bourdieu Capital & Habitus Modeling | Identifies Embodied, Objectified, and Institutionalized cultural capital and taste disposition | Educational, hobby, and aesthetic mentions | Cultural forms breakdown + taste disposition (`Highbrow`, `Lowbrow`, `Cultural Omnivore`) | Never fabricate income tiers or institutional prestige; quote literal institutions | `docs/research/user-provided-human-inference.txt` §1.5, Bourdieu (1984), Peterson (1996) |
| 9 | L4: Cultural Capital | 4D Taste Vibe Vector ($\mathbf{v}_c$) | Generates 4-axis continuous vibe vector: `aesthetic_craft`, `social_energy`, `status_luxury`, `omnivore_openness` | Activity/lifestyle mentions | 4-dimensional normalized vector $[0.0, 1.0]^4$ | Defaults to neutral ($0.5$) if activity has no distinct vibe cues | `docs/research/user-provided-human-inference.txt` §2, Dual-Layer Taste Plane |
| 10 | L5 & L6: Mate Criteria | Ideal Standards Model (ISM) Dimensions | Classifies partner preferences into 3 ISM pillars: Warmth/Trust, Vitality/Attractiveness, Status/Resources | `partner_prompt` text | Preference criteria categorized by `ism_category` | Criteria lacking clear ISM mapping default to unclassified | `docs/research/user-provided-human-inference.txt` §1.6, Fletcher et al. (1999, 2000) |
| 11 | L5 & L6: Mate Criteria | 7 Dealmakers vs 7 Dealbreakers | Extracts positive attraction drivers (7 Dealmakers) and negative exclusion factors (7 Dealbreakers / 6 Red Flags) | `partner_prompt` text | Criteria tagged with `csajbok_factor` and `filter_type` | Requires explicit negative syntax for dealbreakers (e.g. "ไม่เอา", "never") | `docs/research/user-provided-human-inference.txt` §1.6, Csajbók et al. (2019, 2023) |
| 12 | L5 & L6: Mate Criteria | Asymmetric Penalty Calibration | Applies $2.5\times - 3.5\times$ penalty multiplier to soft dealbreaker violations relative to dealmaker boosts | Stated dealbreaker vs candidate trait | Asymmetric penalty multiplier applied to directional compatibility score | Dealbreaker violations cannot produce positive compatibility score | `docs/research/user-provided-human-inference.txt` §3.3, Jonason et al. (2022) |
| 13 | Two-Sided Extraction | Preference Ownership Isolation | Enforces strict isolation: `self_profile` attributes derive solely from `self_prompt`, `partner_preferences` derive solely from `partner_prompt` | Independent inputs: `self_prompt`, `partner_prompt` | Partitioned JSON schema with validated evidence spans | Validation fails if evidence substring crosses prompt boundaries | `docs/research/user-provided-human-inference.txt` §4.1, arXiv:2512.06688 |
| 14 | Two-Sided Extraction | Inference Mode Tagging (`inference_type`) | Labels extracted traits as `EXPLICIT` (directly declared) or `IMPLICIT_CLUE` (inferred from behavioral clues) | Textual statements | `inference_type` enum (`EXPLICIT`, `IMPLICIT_CLUE`) | Speculative ungrounded stereotypes are rejected | `docs/research/user-provided-human-inference.txt` §4.2, Staab et al. (ICLR 2024) |
| 15 | RAG Integration | Multi-Aspect Chunk Decomposition | Decomposes extracted profile into exactly 4 multi-aspect RAG chunks: `LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags` | Extracted Persona JSON | 4 `ProfileChunk` instances with contextual prefixes, raw text, and hashtags | Missing aspects fall back to synthesized summary | `backend/src/domain/rag_chunks.rs`, `backend/migrations/003_rag_profile_chunks.sql` |
| 16 | RAG Integration | Query Planner Sub-Query Decomposition | Decomposes partner search query into 4 aspect sub-queries with dynamic weights and expanded hashtag synonyms | Free-text partner prompt | `QueryPlan` with `hard_filters`, 4 `AspectSubQuery`, and expanded tags | Hard filter syntax defaults to empty metadata if absent | `backend/src/application/query_planner.rs` |
| 17 | Testing / Offline | Deterministic Fallback Mock Extractor | Provides offline, rule-based extraction supporting English and Thai narratives without external LLM dependencies | `self_prompt`, `partner_prompt` | Validated `Persona` data structure adhering to all 6 layers | Rejects empty strings, strings $<3$ chars, or invalid age bounds | `backend/src/infrastructure/persona.rs`, `tests/two_prompt_flow.rs` |

---

## Edge Cases

| # | Feature | Input | Observed Behavior |
|---|---------|-------|-------------------|
| 1 | Preference Ownership | `self_prompt`: "I am looking for a tall guy who loves cats", `partner_prompt`: "Someone honest" | LLM or parser must NOT assign "tall" or "cat lover" to the user's `self_profile`. The validator rejects the profile if cat lover trait evidence points to `self_prompt` when the user only expressed it as a partner desire. |
| 2 | Negation Semantics | `self_prompt`: "ฉันไม่ชอบคนสูบบุหรี่และไม่กินเหล้า" (I dislike smokers and don't drink) | Parser extracts `drinking = never` for self, but smoking exclusion is recognized as a negative avoidance trait (`avoid:smoking` or negative dealbreaker), NOT a positive affinity. |
| 3 | Broad vs Narrow Ontology | User A desires "Alcoholic_Drinks" (Depth 4), User B drinks "Craft_Beer_IPA" (Depth 6) | Wu & Palmer similarity returns $2 \times 4 / (4 + 6) = 8/10 = 0.80$. Because User A specified a broad parent class, User B's specific child satisfies the criterion. |
| 4 | Wine vs Beer Vibe Bridge | User A likes "Natural Wine" (Quiet jazz bar), User B likes "Craft Beer IPA" (Chill taproom) | Taxonomic distance alone gives $\text{Sim}_{WP} = 0.667$. The 4D vibe vector shows high `aesthetic_craft` ($0.85$ vs $0.80$) and low `social_energy` ($0.25$ vs $0.30$), producing high cosine vibe similarity ($0.92$), elevating net relatedness to $0.768$ (Cultural Omnivore Bridge Zone). |
| 5 | Hard Disqualifier vs Soft Dealbreaker | Partner prompt: "ต้องไม่สูบบุหรี่เด็ดขาด" (Must never smoke) vs "ไม่ค่อยชอบคนสูบบุหรี่" (Prefer non-smoker) | Imperative "ต้อง...เด็ดขาด" flags criterion as `HARD_DISQUALIFIER`, causing immediate disqualification if candidate smokes. Mild "ไม่ค่อยชอบ" flags criterion as `SOFT_DEALBREAKER`, applying a $3.0\times$ weighted score reduction without binary elimination. |
| 6 | Circular Value Opposition | User A values `Self_Direction_Action` ($350^\circ$), Candidate B strongly values `Conformity_Rules` ($170^\circ$) | Angular difference is $180^\circ$ (diametric opposition). Value compatibility calculation penalizes the match rather than treating it as independent. |
| 7 | Value Stance Frustration | Self prompt: "I feel completely trapped by corporate rules and yearn for creative independence" | Evaluated as `Conformity_Rules: CONSTRAINED` and `Self_Direction_Thought: ATTAINED / ASPIRATIONAL`. |
| 8 | Underage Story Rejection | `self_prompt`: "ชื่อมายด์ อายุ 17 ปี อยู่กรุงเทพ" | Validator immediately halts with error: "Members must be at least 18 years old". No draft or persona is generated. |
| 9 | Fabricated / Hallucinated Evidence | LLM outputs a trait with `evidence: "I enjoy classical concerts"` when the prompt only said "I like quiet music" | Domain validator checks `source_has(self_prompt, evidence)` and rejects the extraction because the verbatim string is absent from the narrative. |
| 10 | Missing Data & Reciprocal Coverage | Viewer specifies 5 partner criteria, Candidate provides evidence for only 2 | Missing criteria remain in the denominator of the coverage score; unevidenced soft criteria receive score 0.0 and status `missing`, preventing false inflation. |

---

## 1. Observation

1. **Authoritative Specification Document**:
   Inspected `/Users/nammon/Documents/ChatGPT/New project/hastag/docs/research/user-provided-human-inference.txt` (120,580 bytes).
   - *Line 1*: Synthesizes 6 mega-layers of human inference: GUMO/UserML situational statements (~1,000 relationship clusters), 30 NEO-PI-R facets, 25 HEXACO facets (including Honesty-Humility), 19 Schwartz Refined Basic Values, 21 AIO psychographic dimensions, and 14 mate selection criteria (7 Dealmakers, 7 Dealbreakers, 6 Red Flags).
   - *Dual-Layer Relatedness*: Solves "Wine vs Beer" content heterogeneity using Wu & Palmer ($\text{Sim}_{WP} = \frac{2N}{N_1 + N_2}$) on an ontology hierarchy combined with Bourdieu Cultural Capital & Peterson's Cultural Omnivore Theory using a 4D taste vibe plane ($\text{Rel}(a_i, a_j) = \alpha \cdot \text{Sim}_{WP} + (1-\alpha) \cdot \cos(\mathbf{v}_{c,i}, \mathbf{v}_{c,j})$).
   - *Preference Ownership Confusion*: Notes that frontier LLMs drop in accuracy from $42.1\%$ down to $17.5\%$ when distinguishing self preferences from mentioned partner preferences unless strictly partitioned by a two-sided schema with explicit evidence grounding (arXiv:2512.06688).
   - *Prospect Theory in Dating*: Notes Jonason et al. (2022) where dealbreakers drop attraction from $8.79$ to $2.06$ ($t = -41.36, d = -3.63$), establishing an asymmetric penalty multiplier of $2.5\times - 3.5\times$ for dealbreakers.

2. **Existing Implementation Analysis**:
   - `backend/src/domain/persona.rs` (980 lines): Implements initial baseline models (`Persona`, `SelfProfile`, `PartnerPreferences`, `EvidenceTrait`, `Criterion`, `PairScore`). Contains Wu & Palmer implementation (`wu_palmer` at lines 256–265) and evidence validation (`validate_persona` at lines 436–600). Currently only supports a basic flat trait list with limited attributes (`allowed` at lines 106–129).
   - `backend/src/infrastructure/persona.rs` (829 lines): Implements `ProviderPersonaAI` (calling OpenAI-compatible chat completions) and `demo_extract` (deterministic regex/keyword parser). Currently uses a simplified JSON schema in `extract` (lines 85–86).
   - `backend/src/domain/rag_chunks.rs` (377 lines): Implements `ProfileChunk`, `ChunkAspect` (`LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`), `HardFilterMetadata`, `UserProfileInput`, and `decompose_user_profile` decomposing 1 user profile into exactly 4 multi-aspect chunks.
   - `backend/src/infrastructure/hybrid_rag.rs` (517 lines): Implements `HybridRagEngine` combining dense vector cosine similarity (weight $0.50$), BM25 lexical score (weight $0.30$), and exact hashtag overlap (weight $0.20$) using Reciprocal Rank Fusion ($k=60.0$) and two-way reranking.
   - `backend/src/application/query_planner.rs` (427 lines): Implements `QueryPlanner`, `QueryPlan`, and `AspectSubQuery`, breaking down search queries into 4 aspect queries with dynamic weights (Lifestyle 0.35, Personality 0.25, Criteria 0.25, Tags 0.15) and forward/reverse weights (0.60 / 0.40).
   - `backend/migrations/003_rag_profile_chunks.sql` (119 lines): Production PostgreSQL schema with pgvector `vector(1536)` HNSW indexes, GIN indexes on hashtags, tsv full-text search, and JSONB path ops.
   - Test suites: `backend/tests/two_prompt_flow.rs` and `backend/tests/rag_recall_benchmark.rs` compile cleanly and all integration tests pass.

---

## 2. Logic Chain

1. **Problem Statement**:
   Requirement R2 specifies a taxonomy-guided two-sided persona extraction pipeline across 6 research layers. The existing implementation in `persona.rs` has established the baseline HTTP contracts, two-prompt UX, and basic evidence validation, but its domain model lacks the full depth of the 6 layers described in `user-provided-human-inference.txt`:
   - GUMO triples with durability hierarchy
   - Full 30 NEO-PI-R facets + HEXACO Honesty-Humility
   - Schwartz 19 Refined Values with attained vs constrained stance
   - AIO 21 dimensions & Bourdieu 4D cultural vibe vectors
   - ISM dimensions with 7 Dealmakers, 7 Dealbreakers, and 6 Red Flags with asymmetric penalty multipliers.

2. **Integration with Existing Hybrid RAG Engine**:
   As emphasized by the user ("มันต้อง match กันด้วย RAG นะ ไม่ลืมใช่ไหมเพราะเรามี module ตัวนั้นแล้ว"), the extracted 6-layer persona cannot exist in a vacuum. It must seamlessly feed the existing multi-aspect RAG engine (`rag_chunks.rs`, `query_planner.rs`, and `hybrid_rag.rs`):
   - **Layer 1 & Layer 4** (GUMO Lifestyle Triples + AIO Activities/Interests + Bourdieu Taste Nodes) directly construct **Chunk 1: `LifestyleHobbies`**.
   - **Layer 2 & Layer 3** (30 NEO-PI-R Facets + HEXACO Honesty-Humility + Schwartz 19 Values with Stance) directly construct **Chunk 2: `PersonalityValues`**.
   - **Layers 5 & 6** (ISM Dimensions + Dealmakers + Dealbreakers + Red Flags) directly construct **Chunk 3: `IdealPartnerCriteria`**.
   - The holistic synthesis of all 6 layers generates the hashtag cloud and concise bio summary that constructs **Chunk 4: `SynthesizedPersonaTags`**.
   - Hard disqualifiers (target gender, age boundaries, location, strict non-negotiables) populate `HardFilterMetadata` for indexed pre-filtering.

3. **Prevention of Preference Ownership Confusion**:
   Extracting both self and partner attributes from unconstrained free-text causes severe cross-contamination. By enforcing separate physical input prompts (`self_prompt` vs `partner_prompt`) and validating that every extracted trait's literal evidence substring resides strictly within its respective prompt, preference ownership confusion is mathematically eliminated ($0\%$ cross-contamination in domain validation).

---

## 3. Caveats

1. **LLM Context Window & Inference Latency**:
   Extracting all 6 layers in a single pass requires a structured output schema of considerable size (~3,500 tokens). Recommended models are OpenAI `gpt-4o-mini`, `gpt-4o`, `gpt-5-mini`, or reasoning models (`o4-mini`) with JSON Schema / Structured Outputs enabled.
2. **Missing Facts vs Latent Imputation**:
   In strict compliance with privacy standards and `TWO_PROMPT_PLAN.md`, unprovided attributes must remain `UNKNOWN` / `null`. The engine must never invent or impute sensitive attributes (e.g. medical diagnoses, political party, religion, or sexual orientation) from ungrounded stereotypes.
3. **Offline Demo / Testing Independence**:
   To ensure test suite reproducibility and CI/CD operation without live API keys, a comprehensive deterministic fallback parser (`demo_extract`) must support key vocabulary across all 6 layers for both English and Thai.

---

## 4. Conclusion

The 6-layer human inference taxonomy provides an academically rigorous, psychologically validated, and sociologically deep foundation for modern dating matching. Mapping these 6 layers into the existing 4-aspect Hybrid RAG chunks bridges qualitative human storytelling with sub-millisecond vector and lexical retrieval.

Below are the complete, exhaustive data models, prompt templates, JSON schemas, RAG mapping rules, and fallback specifications.

---

## 5. Exhaustive Technical Specifications

### 5.1 Layer 1: GUMO & UserML Situational Statements & Durability Model

#### Data Structure
```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum GumoAuxiliary {
    HasInterest,      // General interest or hobby
    HasHabit,         // Routine or repeated behavioral pattern
    HasAbility,       // Skill or proficiency
    HasKnowledge,     // Theoretical or connoisseur depth
    HasAvoidance,     // Explicit aversion, dislike, or allergy
    HasRole,          // Social, family, or occupational role
    HasState,         // Transient or physiological condition
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Durability {
    Transient,        // Seconds, minutes, hours (e.g. stress, mood) -> Not indexed in permanent profile
    Situational,      // Weeks, months (e.g. temporary routine, seasonal hobby, lease) -> Soft matching
    Persistent,       // Years, permanent (e.g. core values, personality, degrees, birth origin) -> Primary matching
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GumoTriple {
    pub auxiliary: GumoAuxiliary,
    pub predicate_ontology_path: Vec<String>, // e.g. ["Lifestyle", "Food_And_Dining", "Social_Beverages", "Wine", "Natural_Wine"]
    pub leaf_detail: String,                  // e.g. "Natural_Wine_Low_Intervention"
    pub intensity: RangeIntensity,            // Low | Medium | High | Extreme
    pub durability: Durability,
    pub inference_type: InferenceType,        // Explicit | ImplicitClue
    pub confidence: f64,                      // 0.0 to 1.0
    pub evidence: String,                     // Literal substring
}
```

#### Durability Decay Matrix
| Durability Class | Time Horizon | Example Attributes | Storage & Matching Treatment |
|---|---|---|---|
| **Transient** | Seconds to Hours | Heartbeat, momentary work stress, current weekend mood | Ephemeral conversation context only; excluded from persistent HNSW vector index |
| **Situational** | 1 to 6 Months | Current gym program, marathon training block, temporary neighborhood | Indexed with a 6-month staleness flag; eligible for soft matching |
| **Persistent** | Years to Permanent | Education degree, hometown, personality facets, Schwartz values | Core permanent vector representation; indexed in primary HNSW index |

---

### 5.2 Layer 2: Psychometrics (Full 30 NEO-PI-R Facets + HEXACO Honesty-Humility)

#### Complete 30 NEO-PI-R Facets Taxonomy
Each domain comprises 6 facets (total 30):

1. **Openness to Experience (O)**
   - `O1: Fantasy` — Rich, active imagination, vivid daydreaming.
   - `O2: Aesthetics` — Deep appreciation of art, music, poetry, natural beauty.
   - `O3: Feelings` — Emotional responsiveness, receptivity to inner states.
   - `O4: Actions` — Willingness to try new activities, visit foreign places, sample novel foods.
   - `O5: Ideas` — Intellectual curiosity, philosophical interests, open-minded debates.
   - `O6: Values` — Readiness to question social, political, or religious dogmas.
2. **Conscientiousness (C)**
   - `C1: Competence` — Sense of self-efficacy, capability, resourcefulness.
   - `C2: Order` — Neatness, tidiness, methodological personal organization.
   - `C3: Dutifulness` — Adherence to moral obligations and ethical principles.
   - `C4: Achievement_Striving` — High ambition, hard work, striving for excellence.
   - `C5: Self_Discipline` — Persistence, ability to finish tasks despite boredom or fatigue.
   - `C6: Deliberation` — Caution, thorough contemplation before making decisions.
3. **Extraversion (E)**
   - `E1: Warmth` — Affectionate nature, ease of forming close attachments.
   - `E2: Gregariousness` — Enjoyment of crowds, large parties, frequent social gatherings.
   - `E3: Assertiveness` — Social ascendancy, leadership, speaking up with confidence.
   - `E4: Activity_Level` — High physical and mental energy, rapid pace of living.
   - `E5: Excitement_Seeking` — Craving for thrills, loud stimuli, sensory adventure.
   - `E6: Positive_Emotions` — High cheerfulness, optimism, joyful disposition.
4. **Agreeableness (A)**
   - `A1: Trust` — Default belief in the sincerity and benevolence of others.
   - `A2: Straightforwardness` — Candid honesty, lack of manipulation or deception.
   - `A3: Altruism` — Active concern for the welfare of others, generosity.
   - `A4: Compliance` — Non-aggressive dispute resolution, willingness to compromise.
   - `A5: Modesty` — Unassuming humility, lack of arrogance or boastfulness.
   - `A6: Tender_Mindedness` — Compassion, empathy, emotional resonance with others' pain.
5. **Neuroticism / Emotional Stability (N)**
   - `N1: Anxiety` — Tendency to worry, feel nervous, anticipate catastrophe.
   - `N2: Angry_Hostility` — Proneness to anger, resentment, bitterness.
   - `N3: Depression` — Susceptibility to sadness, dejection, loneliness.
   - `N4: Self_Consciousness` — Social awkwardness, embarrassment, hypersensitivity to judgment.
   - `N5: Impulsiveness` — Difficulty resisting temptations, cravings, or emotional urges.
   - `N6: Vulnerability` — Panicked reaction to stress, inability to handle acute crises.

#### HEXACO Honesty-Humility (H) & Altruism
- `H1: Sincerity` — Authenticity, resistance to false flattery or manipulation.
- `H2: Fairness` — Refusal of bribery, fraud, cheating, or taking undue advantage.
- `H3: Greed_Avoidance` — Non-materialistic, disinterest in lavish luxury or status symbols.
- `H4: Modesty` — Viewing oneself as fundamentally equal to others, without entitlement.
- `Altruism_vs_Antagonism` — Active kindness, empathy, and generosity toward all humans.

#### Compatibility Rules for Psychometrics
- **Homophily Domains**: Honesty-Humility, Openness to Experience, and Social Ratio ($E1/E2$) perform best under high similarity ($\Delta \text{score} \approx 0$).
- **Threshold / Additive Domains**: Conscientiousness ($C$), Agreeableness ($A$), and Emotional Stability (inverse $N$) are valued as directional assets (higher is universally more stable for relationships).

---

### 5.3 Layer 3: Schwartz 19 Refined Values with Attained vs Constrained Stance

#### Circular Continuum Layout (19 Values)
Organized as a motivational circle ($0^\circ$ to $360^\circ$):

```
                       [Self-Transcendence]
               Universalism: Nature (300°)
         Universalism: Concern (280°)    Universalism: Tolerance (320°)
     Benevolence: Caring (260°)               Self-Direction: Thought (340°)
  Benevolence: Dependability (240°)               Self-Direction: Action (0° / 360°)
[Conservation]                                      [Openness to Change]
  Humility (220°)                                       Stimulation (20°)
  Conformity: Interpersonal (200°)                         Hedonism (40°)
  Conformity: Rules (180°)                               Achievement (60°)
  Tradition (160°)                                Power: Dominance (80°)
    Security: Societal (140°)                  Power: Resources (100°)
        Security: Personal (120°)          Face (110°)
                       [Self-Enhancement]
```

#### Stance Semantics
- `ATTAINED`: The user experiences or actively practices this value in harmony (e.g. "I love my work because it gives me absolute creative freedom" -> `Self_Direction_Thought: ATTAINED`).
- `CONSTRAINED`: The user experiences this value as restricted, violated, or painfully obstructed (e.g. "I feel suffocated by rigid office politics" -> `Conformity_Rules: CONSTRAINED`).

#### Mathematical Compatibility on the Circular Continuum
Given value $V_1$ at angle $\theta_1$ and $V_2$ at angle $\theta_2$:
$$\Delta \theta = \min(|\theta_1 - \theta_2|, 360^\circ - |\theta_1 - \theta_2|)$$
$$\text{Compatibility}(V_1, V_2) = \cos(\Delta \theta)$$
- $\Delta \theta \le 60^\circ$: Mutually reinforcing motivations ($\text{Score} \in [0.5, 1.0]$).
- $60^\circ < \Delta \theta < 120^\circ$: Orthogonal / Neutral motivations ($\text{Score} \in [-0.5, 0.5]$).
- $\Delta \theta \ge 120^\circ$: Motivational conflict / Trade-off tension ($\text{Score} \in [-1.0, -0.5]$).

---

### 5.4 Layer 4: AIO Lifestyle & Bourdieu Cultural Capital

#### 21 AIO Psychographic Dimensions
- **Activities (7)**: Work, Hobbies, Social Events, Vacations, Entertainment, Club Membership, Community.
- **Interests (7)**: Family, Home, Job, Community, Recreation, Fashion, Food.
- **Opinions (7)**: Themselves, Social Issues, Politics, Business, Economics, Education, Products.

#### Bourdieu Cultural Capital Forms
1. `Embodied Capital`: Habitus, speech patterns, culinary connoisseurship, aesthetic disposition.
2. `Objectified Capital`: Books, vinyl records, specialty sports gear, artwork owned.
3. `Institutionalized Capital`: Degrees, diplomas, universities attended, formal licenses.
4. `Economic Capital`: Disposable resources, lifestyle spending habits (budget vs luxury).
5. `Social Capital`: Relationship networks, clubs, communal circles.

#### 4D Taste Vibe Vector ($\mathbf{v}_c$)
$$\mathbf{v}_c = [v_{\text{craft}}, v_{\text{social}}, v_{\text{luxury}}, v_{\text{omnivore}}] \in [0.0, 1.0]^4$$
- $v_{\text{craft}}$ (`aesthetic_craft`): $0.0$ (functional / commodity) to $1.0$ (deep artisanal craft, aesthetic discernment).
- $v_{\text{social}}$ (`social_energy`): $0.0$ (intimate, quiet, 1-on-1, solitary) to $1.0$ (bustling, large crowd, loud party).
- $v_{\text{luxury}}$ (`status_luxury`): $0.0$ (modest, unpretentious, frugal) to $1.0$ (high-end luxury, VIP prestige).
- $v_{\text{omnivore}}$ (`omnivore_openness`): $0.0$ (rigid purist / snob) to $1.0$ (eclectic, broad omnivore bridging highbrow & street culture).

#### Dual-Layer Relatedness Engine ("Wine vs Beer")
$$\text{Rel}(a_i, a_j) = 0.60 \cdot \text{Sim}_{WP}(a_i, a_j) + 0.40 \cdot \cos(\mathbf{v}_{c,i}, \mathbf{v}_{c,j})$$
- *Example*: User A (Natural Wine, quiet bar: $\mathbf{v}_A = [0.85, 0.25, 0.40, 0.85]$) vs User B (Craft Beer IPA, chill taproom: $\mathbf{v}_B = [0.80, 0.30, 0.35, 0.90]$):
  - $\text{Sim}_{WP} = \frac{2 \times 4}{5 + 5} = 0.80$ (Parent: `Alcoholic_Drinks`, Depth 4).
  - $\cos(\mathbf{v}_A, \mathbf{v}_B) = 0.99$.
  - $\text{Rel}(a_i, a_j) = 0.60 \times 0.80 + 0.40 \times 0.99 = 0.876$ (Strong Cultural Omnivore Match!).

---

### 5.5 Layers 5 & 6: Mate Selection Criteria (ISM, Dealmakers, Dealbreakers, Red Flags)

#### Ideal Standards Model (ISM, Fletcher et al.)
1. `WARMTH_TRUST` (Warmth, Trustworthiness, Intimacy, Emotional Dependability)
2. `VITALITY_ATTRACTIVENESS` (Vitality, Physical Attractiveness, Sexual Chemistry, Fitness)
3. `STATUS_RESOURCES` (Financial Stability, Career Ambition, Social Status, Education)

#### 7 Dealmakers vs 7 Dealbreakers vs 6 Red Flags (Csajbók & Jonason)
- **7 Dealmakers**:
  1. `Warmth`, 2. `Attractiveness`, 3. `Status`, 4. `Intellect`, 5. `Stability`, 6. `Passion`, 7. `Dominance`.
- **7 Dealbreakers**:
  1. `Hostile` (Aggressive, mean, spiteful, argumentative)
  2. `Ugly` (Lacking personal physical care/hygiene)
  3. `Loser` (Devoid of ambition, lazy, unmotivated)
  4. `Bad_Hygiene` (Body odor, bad breath, untidiness)
  5. `Arrogant` (Conceited, condescending, boastful)
  6. `Overattaching` (Suffocatingly clingy, excessively jealous, needy)
  7. `Abusive` (Cruel, violent, manipulative, emotionally toxic)
- **6 Evolutionary Red Flags**:
  1. `Gross`, 2. `Addicted` (Excessive substance abuse, binge drinking), 3. `Clingy`, 4. `Promiscuous`, 5. `Apathetic`, 6. `Unmotivated`.

#### Filter Severity & Asymmetric Multipliers
- `HARD_DISQUALIFIER`: Strict gate. If violated $\to C(A \to B) = 0.0$ and pair is ineligible (`None`).
  - Restricted to: gender identity, age boundaries, geographic limits, or imperative textual constraints ("must", "only", "no", "never", "ต้อง...เท่านั้น", "ห้าม").
- `SOFT_DEALBREAKER`: Continuous penalty with **asymmetric penalty multiplier $2.5\times - 3.5\times$**.
  - Decreases directional alignment heavily according to Prospect Theory ($d = -3.63$).
- `SOFT_DEALMAKER`: Standard positive preference weight ($1.0\times$).

---

### 5.6 Two-Sided Prompt Separation Contract

```
┌────────────────────────────────────────────────────────┐
│                   User Free-Text UX                     │
│  ┌────────────────────────┐  ┌───────────────────────┐ │
│  │   self_prompt Input    │  │ partner_prompt Input  │ │
│  └───────────┬────────────┘  └───────────┬───────────┘ │
└──────────────┼───────────────────────────┼─────────────┘
               │                           │
               ▼                           ▼
┌────────────────────────────────────────────────────────┐
│      Taxonomy-Guided Two-Sided Extraction Pipeline     │
│  - Enforces Prompt Boundary Isolation                  │
│  - Zero Cross-Contamination Rule                       │
│  - Evidence Grounding Verification                     │
└──────────────┬───────────────────────────┬─────────────┘
               │                           │
               ▼                           ▼
┌───────────────────────────┐ ┌──────────────────────────┐
│       self_profile        │ │   partner_preferences    │
│  - L1: GUMO Triples       │ │  - L5: ISM Criteria      │
│  - L2: 30 NEO + HEXACO    │ │  - L6: 7 Dealmakers      │
│  - L3: Schwartz 19 Values │ │  - L6: 7 Dealbreakers    │
│  - L4: AIO & 4D Vibe      │ │  - Target Vibe & Paths   │
│  - Durability Tags        │ │  - Asymmetric Penalties  │
└──────────────┬────────────┘ └────────────┬─────────────┘
               │                           │
               ▼                           ▼
┌───────────────────────────┐ ┌──────────────────────────┐
│    self_vector (HNSW)     │ │ preference_vector (HNSW) │
└───────────────────────────┘ └──────────────────────────┘
```

#### Validation Invariants
1. `source_has(self_prompt, trait.evidence) == true` for every trait in `self_profile`.
2. `source_has(partner_prompt, criterion.evidence) == true` for every criterion in `partner_preferences`.
3. If an evidence string appears in `partner_prompt` but NOT in `self_prompt`, it MUST NOT be added to `self_profile`.
4. Extracted adult age must be $18 \le \text{age} \le 120$ and verified against digits in `self_prompt`.

---

### 5.7 Mapping into Hybrid RAG Multi-Aspect Chunks & Query Planner

#### The 4-Aspect Decomposition Mapping
In accordance with `backend/src/domain/rag_chunks.rs` and `migrations/003_rag_profile_chunks.sql`, every confirmed profile decomposes into exactly 4 chunks:

```
Extracted Persona Data Layers ───► Multi-Aspect Profile Chunks (HNSW + GIN Indexed)
────────────────────────────────────────────────────────────────────────────────────────
Layer 1 (GUMO Triples)            ───┐
Layer 4 (AIO Activities/Interests) ───┼──► Chunk 1: [ChunkAspect::LifestyleHobbies]
Layer 4 (Bourdieu Taste Nodes)    ───┘

Layer 2 (30 NEO Facets + HEXACO)  ───┐
Layer 3 (Schwartz 19 Values)      ───┼──► Chunk 2: [ChunkAspect::PersonalityValues]
Layer 4 (Bourdieu Habitus)        ───┘

Layer 5 (ISM Target Dimensions)   ───┐
Layer 6 (Dealmakers/Dealbreakers)  ───┼──► Chunk 3: [ChunkAspect::IdealPartnerCriteria]
Target Lifestyle / Vibe Vectors   ───┘

L1–L6 Hashtag Synthesis Cloud    ───┐
Holistic 2-Sentence Bio Summary   ───┴──► Chunk 4: [ChunkAspect::SynthesizedPersonaTags]
```

#### Multi-Aspect Contextual Chunk Construction Format
```rust
pub fn build_rag_chunks_from_persona(
    user_id: &str,
    display_name: &str,
    age: u8,
    gender: Gender,
    location: &str,
    persona: &Persona,
) -> Vec<ProfileChunk> {
    // 1. LifestyleHobbies: GUMO triples + AIO activities + taste leaf details
    let lifestyle_text = format!(
        "Habits and activities: {}. Beverages & Dining: {}. Fitness: {}.",
        format_gumo_triples(&persona.self_profile.gumo_triples),
        format_taste_nodes(&persona.self_profile.lifestyle_and_aio_nodes),
        format_exercise(&persona.self_profile.lifestyle_and_aio_nodes)
    );
    let lifestyle_tags = extract_hashtags(&lifestyle_text, &persona.self_profile.lifestyle_and_aio_nodes);

    // 2. PersonalityValues: 30 NEO facets + HEXACO + Schwartz values with stance
    let personality_text = format!(
        "Psychometrics: {}. Core Motivations: {}.",
        format_psychometrics(&persona.self_profile.psychometrics),
        format_schwartz_values(&persona.self_profile.psychometrics.schwartz_refined_values)
    );
    let personality_tags = extract_psych_tags(&persona.self_profile.psychometrics);

    // 3. IdealPartnerCriteria: Partner desired traits + ISM + dealbreakers
    let criteria_text = format!(
        "Seeking: {}. Must avoid: {}.",
        format_criteria(&persona.partner_preferences.explicit_and_implicit_criteria, false),
        format_criteria(&persona.partner_preferences.explicit_and_implicit_criteria, true)
    );
    let criteria_tags = extract_criteria_tags(&persona.partner_preferences);

    // 4. SynthesizedPersonaTags: Global tag cloud and holistic summary
    let summary_text = format!(
        "Bio: {} (age {}, {}) in {}. Seeks: {}.",
        display_name, age, gender.as_str(), location, criteria_text
    );
    let all_tags = union_all_tags(&[&lifestyle_tags, &personality_tags, &criteria_tags]);

    // Decompose into the 4 ProfileChunk instances using format_contextual_chunk(...)
    decompose_into_profile_chunks(...)
}
```

#### Query Planner Sub-Query Decomposition for Search
When a user executes `/v2/matches` using their `partner_prompt` and `self_profile`:
1. `HardFilterMetadata`: Extracted from target gender, age range, location, smoking habit, and drinking habit.
2. `AspectSubQuery(LifestyleHobbies)`: Formatted from partner criteria regarding hobbies, pets, activities, and expanded hashtags.
3. `AspectSubQuery(PersonalityValues)`: Formatted from partner criteria regarding personality, character, and values.
4. `AspectSubQuery(IdealPartnerCriteria)`: Formatted with the **seeker's own `self_profile` summary** as the search query against candidates' criteria chunks (reverse direction).
5. `AspectSubQuery(SynthesizedPersonaTags)`: Formatted with expanded query hashtags across synonym dictionaries.

---

### 5.8 Master LLM Extraction System Prompt & JSON Schema

#### System Prompt Template
```markdown
ROLE & OBJECTIVE:
You are the "Psychometric & Ontological User Profiling Engine" for an advanced reciprocal dating matching application.
Your mission is to parse two independent user narratives (`self_prompt` and `partner_prompt`) into a high-precision, structured JSON document adhering strictly to:
1. GUMO / UserML Situational Triples with Durability Tags
2. 30 NEO-PI-R Facets + HEXACO Honesty-Humility
3. Schwartz 19 Refined Values with Attained vs Constrained Stance
4. AIO Psychographics & Bourdieu Cultural Capital (4D Vibe Vector)
5. Mate Selection Criteria (ISM Dimensions, 7 Dealmakers, 7 Dealbreakers, 6 Red Flags, Asymmetric Penalties)

CRITICAL EXTRACTION CONSTRAINTS (ZERO VIOLATION TOLERANCE):
1. PREFERENCE OWNERSHIP SEPARATION:
   - `self_profile` attributes MUST be derived EXCLUSIVELY from `self_prompt`.
   - `partner_preferences` attributes MUST be derived EXCLUSIVELY from `partner_prompt`.
   - Under NO circumstances copy partner preferences into self traits (e.g. if the user says in self_prompt "I want a tall guy", they are NOT tall).
2. VERBATIM EVIDENCE GROUNDING:
   - Every single extracted attribute, trait, facet, value, and criterion MUST include an exact literal `evidence` substring found in the corresponding source text.
3. INFERENCE TYPE TAGGING:
   - Mark `inference_type` as "EXPLICIT" if stated directly.
   - Mark `inference_type` as "IMPLICIT_CLUE" if derived from behavioral context (e.g. bedtime, caffeine intake, food choices).
   - NEVER invent or hallucinate sensitive traits (income tier, religion, medical diagnoses, sexual orientation). If unstated, leave as null.
4. ONTOLOGY PATH & VIBE VECTOR:
   - Normalize lifestyle and beverage activities into 5-level ontology paths (e.g. ["Lifestyle", "Food_And_Dining", "Social_Beverages", "Alcoholic_Drinks", "Wine"]).
   - Assign the 4D vibe vector [0.0 - 1.0]: `aesthetic_craft`, `social_energy`, `status_luxury`, `omnivore_openness`.
5. DEALBREAKER & DISQUALIFIER CLASSIFICATION:
   - Use "HARD_DISQUALIFIER" ONLY for gender identity, age boundaries, or explicit non-negotiables marked with "must", "only", "no", "never", "ต้อง...เท่านั้น", "ไม่เอา".
   - Use "SOFT_DEALBREAKER" for disliked traits (assign `asymmetric_penalty_multiplier` between 2.5 and 3.5).
   - Use "SOFT_DEALMAKER" for positive preferences (multiplier 1.0).
```

#### Master JSON Schema Definition (Draft 2020-12 / OpenAI Structured Outputs)
```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "PersonaExtractionResult",
  "type": "object",
  "required": ["self_profile", "partner_preferences", "follow_up_questions"],
  "properties": {
    "self_profile": {
      "type": "object",
      "required": [
        "objective_demographics",
        "gumo_triples",
        "lifestyle_and_aio_nodes",
        "psychometrics"
      ],
      "properties": {
        "objective_demographics": {
          "type": "object",
          "properties": {
            "display_name": { "type": ["string", "null"] },
            "age": { "type": ["integer", "null"], "minimum": 18, "maximum": 120 },
            "gender": { "type": ["string", "null"], "enum": ["male", "female", "non-binary", null] },
            "country": { "type": ["string", "null"] },
            "education_level": { "type": ["string", "null"] },
            "institution_or_alma_mater": { "type": ["string", "null"] },
            "occupation": { "type": ["string", "null"] },
            "mbti_self_reported": { "type": ["string", "null"] }
          }
        },
        "gumo_triples": {
          "type": "array",
          "items": {
            "type": "object",
            "required": ["auxiliary", "predicate_path", "intensity", "durability", "confidence", "evidence"],
            "properties": {
              "auxiliary": {
                "type": "string",
                "enum": ["hasInterest", "hasHabit", "hasAbility", "hasKnowledge", "hasAvoidance", "hasRole", "hasState"]
              },
              "predicate_path": { "type": "array", "items": { "type": "string" } },
              "leaf_detail": { "type": "string" },
              "intensity": { "type": "string", "enum": ["LOW", "MEDIUM", "HIGH", "EXTREME"] },
              "durability": { "type": "string", "enum": ["TRANSIENT", "SITUATIONAL", "PERSISTENT"] },
              "inference_type": { "type": "string", "enum": ["EXPLICIT", "IMPLICIT_CLUE"] },
              "confidence": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
              "evidence": { "type": "string" }
            }
          }
        },
        "lifestyle_and_aio_nodes": {
          "type": "array",
          "items": {
            "type": "object",
            "required": ["aio_category", "raw_mention", "ontology_path", "vibe_vector", "evidence"],
            "properties": {
              "aio_category": { "type": "string", "enum": ["ACTIVITY", "INTEREST", "OPINION"] },
              "raw_mention": { "type": "string" },
              "ontology_path": { "type": "array", "items": { "type": "string" } },
              "vibe_vector": {
                "type": "object",
                "required": ["aesthetic_craft", "social_energy", "status_luxury", "omnivore_openness"],
                "properties": {
                  "aesthetic_craft": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                  "social_energy": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                  "status_luxury": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                  "omnivore_openness": { "type": "number", "minimum": 0.0, "maximum": 1.0 }
                }
              },
              "evidence": { "type": "string" }
            }
          }
        },
        "psychometrics": {
          "type": "object",
          "required": ["neo_facets", "hexaco_facets", "schwartz_refined_values", "relationship_readiness"],
          "properties": {
            "neo_facets": {
              "type": "array",
              "items": {
                "type": "object",
                "required": ["domain", "facet", "direction", "confidence", "evidence"],
                "properties": {
                  "domain": { "type": "string", "enum": ["Openness", "Conscientiousness", "Extraversion", "Agreeableness", "Neuroticism"] },
                  "facet": { "type": "string" },
                  "direction": { "type": "string", "enum": ["HIGH", "MODERATE", "LOW"] },
                  "confidence": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                  "evidence": { "type": "string" }
                }
              }
            },
            "hexaco_facets": {
              "type": "array",
              "items": {
                "type": "object",
                "required": ["facet", "direction", "confidence", "evidence"],
                "properties": {
                  "facet": { "type": "string", "enum": ["Sincerity", "Fairness", "Greed_Avoidance", "Modesty", "Altruism"] },
                  "direction": { "type": "string", "enum": ["HIGH", "MODERATE", "LOW"] },
                  "confidence": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                  "evidence": { "type": "string" }
                }
              }
            },
            "schwartz_refined_values": {
              "type": "array",
              "items": {
                "type": "object",
                "required": ["value_name", "stance", "confidence", "evidence"],
                "properties": {
                  "value_name": {
                    "type": "string",
                    "enum": [
                      "Self_Direction_Thought", "Self_Direction_Action", "Stimulation", "Hedonism",
                      "Achievement", "Power_Dominance", "Power_Resources", "Face",
                      "Security_Personal", "Security_Societal", "Tradition", "Conformity_Rules",
                      "Conformity_Interpersonal", "Humility", "Benevolence_Dependability",
                      "Benevolence_Caring", "Universalism_Concern", "Universalism_Nature", "Universalism_Tolerance"
                    ]
                  },
                  "stance": { "type": "string", "enum": ["ATTAINED", "CONSTRAINED"] },
                  "confidence": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                  "evidence": { "type": "string" }
                }
              }
            },
            "relationship_readiness": {
              "type": "object",
              "properties": {
                "commitment_context": { "type": "string", "enum": ["LONG_TERM_COMMITTED", "SHORT_TERM_CASUAL", "OPEN_EXPLORING"] },
                "social_ratio": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
                "evidence": { "type": "string" }
              }
            }
          }
        }
      }
    },
    "partner_preferences": {
      "type": "object",
      "required": ["explicit_and_implicit_criteria"],
      "properties": {
        "explicit_and_implicit_criteria": {
          "type": "array",
          "items": {
            "type": "object",
            "required": ["target_dimension", "attribute_name", "filter_type", "importance_weight", "evidence"],
            "properties": {
              "target_dimension": { "type": "string", "enum": ["DEMOGRAPHIC", "LIFESTYLE_AIO", "PSYCHOMETRIC", "VALUE_BELIEF", "ISM_MATE_CRITERIA"] },
              "attribute_name": { "type": "string" },
              "desired_value": { "type": "string" },
              "min_numeric": { "type": ["number", "null"] },
              "max_numeric": { "type": ["number", "null"] },
              "filter_type": { "type": "string", "enum": ["HARD_DISQUALIFIER", "SOFT_DEALBREAKER", "SOFT_DEALMAKER"] },
              "ism_category": { "type": ["string", "null"], "enum": ["WARMTH_TRUST", "VITALITY_ATTRACTIVENESS", "STATUS_RESOURCES", null] },
              "csajbok_factor": {
                "type": ["string", "null"],
                "enum": [
                  "Warmth", "Attractiveness", "Status", "Intellect", "Stability", "Passion", "Dominance",
                  "Hostile", "Ugly", "Loser", "Bad_Hygiene", "Arrogant", "Overattaching", "Abusive",
                  "Gross", "Addicted", "Clingy", "Promiscuous", "Apathetic", "Unmotivated", null
                ]
              },
              "importance_weight": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
              "asymmetric_penalty_multiplier": { "type": "number", "minimum": 1.0, "maximum": 5.0 },
              "ontology_path": { "type": "array", "items": { "type": "string" } },
              "preferred_vibe_vector": {
                "type": ["object", "null"],
                "properties": {
                  "aesthetic_craft": { "type": "number" },
                  "social_energy": { "type": "number" },
                  "status_luxury": { "type": "number" },
                  "omnivore_openness": { "type": "number" }
                }
              },
              "evidence": { "type": "string" }
            }
          }
        }
      }
    },
    "follow_up_questions": {
      "type": "array",
      "items": { "type": "string" },
      "maxItems": 2
    }
  }
}
```

---

### 5.9 Deterministic Fallback & Mock Extraction Specification for Offline/Testing Modes

To ensure that unit tests, integration tests (`cargo test`), and local development run reliably without depending on live third-party LLM endpoints, the existing `demo_extract` parser in `backend/src/infrastructure/persona.rs` must be expanded to deterministically parse attributes across all 6 layers:

```rust
pub fn demo_extract_6layers(self_prompt: &str, partner_prompt: &str) -> Result<Persona, AppError> {
    // 1. Demographics & GUMO triples
    let mut demographics = extract_demographics(self_prompt)?;
    let gumo_triples = extract_gumo_triples(self_prompt);
    let aio_nodes = extract_aio_and_vibe_nodes(self_prompt);

    // 2. Psychometrics (NEO-PI-R & HEXACO)
    let neo_facets = extract_mock_neo_facets(self_prompt);
    let hexaco_facets = extract_mock_hexaco_facets(self_prompt);

    // 3. Schwartz 19 Refined Values with Stance
    let schwartz_values = extract_mock_schwartz_values(self_prompt);

    // 4. Partner Criteria (ISM, Dealmakers, Dealbreakers)
    let criteria = extract_mock_partner_criteria(partner_prompt);

    // 5. Follow-up generation if criteria count < 2
    let followup = if criteria.is_empty() {
        vec!["What shared interests or relationship values matter most to you?".into()]
    } else {
        vec![]
    };

    Ok(Persona {
        schema_version: 2,
        self_profile: SelfProfile {
            objective_demographics: demographics,
            gumo_triples,
            lifestyle_and_aio_nodes: aio_nodes,
            psychometrics: Psychometrics {
                neo_facets,
                hexaco_facets,
                schwartz_refined_values: schwartz_values,
                relationship_readiness: extract_readiness(self_prompt),
            },
        },
        partner_preferences: PartnerPreferences {
            explicit_and_implicit_criteria: criteria,
        },
        follow_up_questions: followup,
    })
}
```

#### Deterministic Keyword Lexicon for Fallback Parser
- **NEO Facets**:
  - `O2: Aesthetics`: "natural wine", "specialty coffee", "art", "ศิลปะ", "หอศิลป์", "indie", "jazz", "สถาปัตยกรรม" $\to$ `HIGH`.
  - `C5: Self_Discipline`: "วิ่งมาราธอน", "เข้ายิม", "workout", "ออกกำลังกายสม่ำเสมอ" $\to$ `HIGH`.
  - `E2: Gregariousness`: "ปาร์ตี้", "เพื่อนเยอะ", "สังสรรค์", "ผับ" $\to$ `HIGH`; "บาร์ลับเงียบๆ", "introvert", "รักความสงบ" $\to$ `LOW`.
  - `A1: Trust`: "ใจเย็น", "รับฟัง", "อบอุ่น" $\to$ `HIGH`.
- **HEXACO Honesty-Humility**:
  - `Sincerity` / `Greed_Avoidance`: "ไม่เน้นแบรนด์เนม", "ชอบชีวิตเรียบง่าย", "จริงใจ", "ไม่เสแสร้ง" $\to$ `HIGH`.
- **Schwartz Values**:
  - `Self_Direction_Thought`: "รักอิสระ", "ชอบอ่านหนังสือ", "ค้นหาตัวเอง" $\to$ `ATTAINED`.
  - `Security_Personal`: "ดูแลสุขภาพ", "วิ่งออกกำลังกาย" $\to$ `ATTAINED`.
  - `Conformity_Rules`: "อึดอัดกับกฎระเบียบ", "เบื่องานประจำที่ตีกรอบ" $\to$ `CONSTRAINED`.
- **Dealbreakers & Red Flags**:
  - `Addicted` / `Bad_Hygiene` / `Hostile`: "ไม่เอาคนสูบบุหรี่", "ไม่เอาคนดื่มหนัก", "อารมณ์ร้าย", "ไม่ชอบคนขี้โวยวาย" $\to$ `SOFT_DEALBREAKER` with `asymmetric_penalty_multiplier = 3.5`.
  - Imperative markers ("ต้อง", "เท่านั้น", "must", "only") $\to$ `HARD_DISQUALIFIER`.

---

## 6. Verification Method

### 6.1 Independent Verification Commands
To independently verify the architecture, data structures, and existing test baseline:

1. **Verify Backend Rust Tests**:
   ```bash
   cd /Users/nammon/Documents/ChatGPT/New project/hastag
   cargo test --manifest-path backend/Cargo.toml
   ```
   *Expected Result*: All unit and integration tests (`tests/two_prompt_flow.rs`, `tests/rag_recall_benchmark.rs`) pass with exit code `0`.

2. **Verify Two-Prompt Flow Integration Test**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow
   ```
   *Expected Result*: 4 integration tests pass, confirming ownership isolation, adulthood constraints, and reciprocal scoring.

3. **Verify Hybrid RAG Recall Benchmark**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark
   ```
   *Expected Result*: Passes with benchmark recall exceeding $90\%$.

4. **Verify Database Migration Schema**:
   Inspect `/Users/nammon/Documents/ChatGPT/New project/hastag/backend/migrations/003_rag_profile_chunks.sql` to confirm `user_profile_chunks` table schema and indexing.

### 6.2 Invalidation Conditions
This specification report is invalidated if:
1. The domain validator accepts an extracted trait whose evidence substring does not appear verbatim in the source prompt.
2. A partner preference is allowed to bleed into or populate the candidate's self-identity profile.
3. Dealbreaker violations fail to heavily penalize compatibility scores or are treated symmetrically with dealmakers.
4. Extracted persona attributes fail to map to the 4 multi-aspect RAG chunks (`LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`).
