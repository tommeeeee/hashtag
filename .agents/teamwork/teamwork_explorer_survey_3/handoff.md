# Comprehensive Survey Report: R3, R4, and Verification Suite

**Surveyor Role**: Matching Engine & Verification Surveyor (`teamwork_explorer_survey_3`)  
**Scope**: 
- **R3**: Hybrid Ontological & Vector Reciprocal Matching Engine (extending `HybridRagEngine`)
- **R4**: Match Scoring, Explainability, Dealbreaker Evaluation & Alternative Recommendations
- **Verification Suite**: Synthetic Profile Generator across the 6 Inference Layers & Automated Benchmark Evaluation Suite
**Timestamp**: 2026-11-06T03:09:00Z  
**Target File**: `.agents/teamwork/teamwork_explorer_survey_3/handoff.md`

---

## 1. Observation

### 1.1 Existing Codebase Architecture & Components

Direct examination of the repository reveals the following implementations, data models, and test harnesses:

#### A. RAG & Hybrid Retrieval Module (`backend/src/infrastructure/hybrid_rag.rs`)
- **Multi-Aspect Retrieval & Representation**:
  - `ChunkAspect` enum (`backend/src/domain/rag_chunks.rs:4-9`): `LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`.
  - `ProfileChunk` (`backend/src/domain/rag_chunks.rs:98-107`): Contains `chunk_id`, `user_id`, `aspect`, `contextual_text`, `raw_text`, `hashtags`, `metadata: HardFilterMetadata`, and `embedding: Option<Vec<f32>>`.
  - `format_contextual_chunk` (`backend/src/domain/rag_chunks.rs:126-150`): Generates structured aspect prefixes (`[Aspect: <AspectName> | Profile: <User>, Age: <Age>, Gender: <Gender>, Location: <Loc>] Content: <RawText> | Tags: <#tag1 #tag2>`) to prevent vector dilution.
- **Scoring Pipeline**:
  - Dense cosine similarity (`hybrid_rag.rs:113-126`): Normalized dot product clamped to `[0.0, 1.0]`.
  - BM25-style lexical scoring (`hybrid_rag.rs:129-159`): Term frequency saturation with length normalization (`k1 = 1.2`, `b = 0.75`).
  - Hashtag overlap scoring (`hybrid_rag.rs:161-181`): Query-to-chunk tag intersection ratio.
  - Multi-Aspect Reciprocal Rank Fusion (RRF) (`hybrid_rag.rs:274-327`): Combines ranked lists per aspect using $RRF = \sum \frac{w_{aspect}}{k + rank}$ (`k = 60.0`).
  - Two-Way scoring in `TwoWayBreakdown` (`hybrid_rag.rs:332-358`):
    - Forward score: $0.50 \cdot \text{lifestyle} + 0.30 \cdot \text{personality} + 0.20 \cdot \text{persona}$.
    - Reverse score: Candidate criteria matched with seeker persona.
    - Blend: `plan.forward_weight * forward_raw + plan.reverse_weight * reverse_raw + boost`.

#### B. Two-Prompt Persona & Reciprocal Scoring Module (`backend/src/domain/persona.rs`)
- **Domain Entities**:
  - `Persona` (`persona.rs:8-19`): Holds `self_profile` (`SelfProfile`) and `partner_preferences` (`PartnerPreferences`).
  - `EvidenceTrait` (`persona.rs:44-51`): Attribute, value, literal evidence substring, confidence, and `ontology_path: Vec<String>`.
  - `Criterion` (`persona.rs:59-69`): Attribute, value, kind (`hard` or `soft`), weight, quoted evidence, numeric bounds `min`/`max`.
  - `PairScore` (`persona.rs:95-104`): Overall `match_percent`, `forward_percent`, `reverse_percent`, `coverage`, `reason`, `components: Vec<ScoreComponent>`, `thresholds`, and `tier` (`primary`, `also_like`, `below_threshold`).
- **Ontological Distance & Wu & Palmer**:
  - `ontology_path` (`persona.rs:216-255`): Maps 13 hardcoded terms (`pets`, `cat`, `dog`, `wine`, `natural_wine`, `beer`, `craft_beer`, `coffee`, `cooking`, `sports`, `running`, `gym`, `hiking`, `reading`) to tree paths (e.g., `["Lifestyle", "FoodAndDining", "Beverages", "Alcohol", "Wine"]`).
  - `wu_palmer` (`persona.rs:256-265`):
    ```rust
    let depth = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    if depth <= 1 { return 0.0; }
    2.0 * depth as f64 / (a.len() + b.len()) as f64
    ```
- **Reciprocal RECON Scoring**:
  - `harmonic_mean` (`persona.rs:757-763`):
    ```rust
    if !a.is_finite() || !b.is_finite() || a <= 0.0 || b <= 0.0 { 0.0 }
    else { 2.0 * a * b / (a + b) }
    ```
  - `score_pair` (`persona.rs:766-818`): Evaluates directional scores via `direction()` for viewer $\to$ candidate and candidate $\to$ viewer. If any hard criterion fails, the function immediately returns `None`.

#### C. Vector Storage & Candidate Retrieval (`backend/src/infrastructure/persona.rs`)
- **Dual Vector Architecture**:
  - Generates separate `self_embedding` and `preference_embedding` (1536 dimensions).
  - PostgreSQL schema (`persona.rs:194-201`): Table `persona_profiles` with `self_embedding vector(1536)` and `preference_embedding vector(1536)`.
  - Indexing: HNSW cosine indexes (`persona_self_hnsw` and `persona_preference_hnsw` using `vector_cosine_ops`).
  - Retrieval query (`persona.rs:305-312`): Forward ANN search (150 candidates ordered by `self_embedding <=> viewer.preference_embedding`) UNION reverse ANN search (150 candidates ordered by `preference_embedding <=> viewer.self_embedding`), filtering out blocked users.
  - SQLite demo mode (`persona.rs:319-334`): Selects up to 500 rows ordered by `owner` without vector cosine pre-ranking; embeddings are generated via token SHA-256 hash buckets.

#### D. User Interface & Explainability Presentation (`mobile/src/screens/PersonaMatchesScreen.tsx`)
- Displays two distinct recommendation sections:
  1. Primary Matches (`>= 70%`): `response.matches` with mutual match score, tags, and directional breakdowns.
  2. "You might also like" (`40% - 70%`): `response.also_like` with rationale header "คุณอาจชอบคนนี้ด้วย: เปิดพื้นที่ให้ความต่าง โดยยังรักษาเงื่อนไข “ต้องตรง” ของคุณและอีกฝ่าย".
- Detailed breakdown row (`ComponentRow`, lines 80-87): Shows attribute label, status ("สอดคล้อง", "มีความเกี่ยวข้อง", "ต่างกัน", "ยังไม่มีข้อมูล"), desired criteria, actual candidate facts, and quoted literal evidence.

#### E. Test Suites & Benchmarks
- **Rust Integration Tests (`backend/tests/`)**:
  - `two_prompt_flow.rs` (4 tests, passed in 0.12s): Tests auth/adulthood/draft ownership, reciprocal symmetry, hard requirement disqualification, primary/also-like thresholds, and private messaging.
  - `rag_recall_benchmark.rs` (1 test, passed in 0.19s): Benchmarks 52 profiles against 10 multi-aspect queries, asserting $\ge 90\%$ recall under RRF.
  - `api_flow.rs` (7 tests, passed in 1.87s): Full auth, profile, RAG query planning, and social messaging.
- **Playwright E2E Tests (`e2e/two-prompt.spec.ts`)**:
  - Validates browser OTP login, two-prompt narrative input, draft review, match discovery cards, primary vs also-like cards, breakdown modal, and chat.
  - Configuration in `playwright.persona.config.ts` running an isolated test backend on port 8098 and mobile web on port 8099.

#### F. Research Framework (`docs/research/user-provided-human-inference.txt`)
- Identifies the 6 Master Layers:
  1. **Layer 1: GUMO & UserML Situational Statements**: Triples (`Auxiliary + Predicate + Range`) with `u2m:durability` (seconds $\to$ years).
  2. **Layer 2: Explicit Facts & Inferential Clues**: Objective Facts (OF) vs Subjective Characteristics (SC); sensitive attribute handling.
  3. **Layer 3: Granular Psychometrics**: NEO-PI-R 30 Facets & HEXACO 25 Facets (Honesty-Humility).
  4. **Layer 4: Schwartz 19 Refined Basic Values**: Circular motivational continuum (adjacent compatible, opposite conflicting) with `attained` vs `constrained` stance.
  5. **Layer 5: AIO & Bourdieu Cultural Capital**: 21 AIO dimensions; Highbrow vs Lowbrow vs Cultural Omnivore; 2D taste plane (aesthetic craft vs casual, social energy); Dual-layer relatedness equation:
     $$Rel(a_i, a_j) = \alpha \cdot Sim_{WP}(a_i, a_j) + (1 - \alpha) \cdot \cos(\mathbf{v}_{c,i}, \mathbf{v}_{c,j}) \quad (\alpha = 0.6)$$
  6. **Layer 6: Mate Selection**: ISM 3 dimensions (Warmth/Trust, Vitality/Attractiveness, Status/Resources); Csajbók's 7 Dealmakers vs 7 Dealbreakers; 6 Red Flags; Asymmetric penalty multiplier (2.5x to 3.5x).
- **Core Algorithms**:
  - Wu & Palmer measure: $Sim_{WP}(C_1, C_2) = \frac{2 \times N}{N_1 + N_2}$ (LCS depth $N$ where root depth = 1).
  - RECON Reciprocal Compatibility: $R(x, y) = \frac{2 \cdot C(x \to y) \cdot C(y \to x)}{C(x \to y) + C(y \to x)}$.

---

## 2. Logic Chain: Gap Analysis & Concrete Design

### 2.1 Gap Analysis: What is Missing or Needs Integration?

| Requirement Area | Current Repository State | Target State (Research & Request Spec) | Gap / Action Needed |
|---|---|---|---|
| **R3: Integration into `HybridRagEngine`** | `HybridRagEngine` uses linear two-way blend (`0.5 * forward + 0.5 * reverse + boost`) on chunk retrieval. | Must execute RECON harmonic mean across bidirectional aspect chunks. | **Upgrade Reranker**: Replace linear blend in `HybridRagEngine` with harmonic reciprocal formula; incorporate aspect-level satisfaction. |
| **R3: Vector Storage & Unstructured Embeddings** | Dual vector embeddings generated from JSON summary strings; in SQLite demo mode, candidate retrieval does a table scan without vector similarity. | Unstructured semantic embeddings capturing tone, narrative nuance, and lifestyle vibes; in-memory vector cosine ranking for demo/local mode. | **Enhance Vector Store**: Embed blended narrative prose + structured taxonomy; add an in-memory cosine ranking pass in demo `retrieve()` to ensure high-recall candidate selection. |
| **R3: Ontological Distance (Wu & Palmer / LCS)** | Hardcoded to 13 specific terms; linear string path match; no cultural context plane integration. | Deep lifestyle & taste tree (beverages, sports, arts, pets, food) combined with 2D Cultural Capital context vector ($\mathbf{v}_c$). | **Expand Taxonomy Engine**: Implement multi-branch lifestyle tree; combine Wu & Palmer LCS distance with 4D cultural context vector ($Rel = 0.6 \cdot Sim_{WP} + 0.4 \cdot \cos(\mathbf{v}_c)$). |
| **R4: Dealbreaker Evaluation** | Hard criteria failure abruptly causes `score_pair` to return `None`; no differentiation between binary eligibility gates and lifestyle dealbreakers. | Asymmetric penalty multiplier ($2.5\times$ to $3.5\times$) for dealbreakers; clear explainable `dealbreaker_violated` audit trail. | **Refactor Dealbreaker Handling**: Maintain hard gates (age, sex) as pre-filters, while treating lifestyle dealbreakers with steep asymmetric penalties and structured audit reasons rather than silent drops. |
| **R4: "You Might Also Like" Recommendations** | Static score band $[40\%, 70\%)$ using same criteria calculation. | Grounded in: (1) Near-threshold compatibility, (2) Cultural Omnivore bridges, (3) Compatible Schwartz value continuums, (4) Complementary facets. | **Enrich Alternative Recommendations**: Tag and explain candidates in $[40\%, 70\%)$ with specific sociological/psychological bridging mechanisms. |
| **Verification: Synthetic Profile Generator** | 5 manual Thai test profiles in `seed-persona.mjs`; 52 RAG chunk profiles. | Systematic generator producing diverse persona test pairs across all 6 inference layers. | **Build Synthetic Generator**: Automated script/fixture generator creating paired personas representing symmetric fit, asymmetric interest, dealbreaker conflicts, and cultural omnivore bridges. |
| **Verification: Benchmark Evaluation Suite** | Individual unit tests and RAG recall test exist separately. | Unified automated benchmark suite validating: extraction accuracy, reciprocal scoring correctness, ranking calibration, and UI responsiveness. | **Build Automated Benchmark Suite**: End-to-end benchmark suite measuring precision/recall, harmonic symmetry, and latency. |

---

### 2.2 Concrete Design Specification for R3: Hybrid Ontological & Vector Reciprocal Matching Engine

#### Architectural Diagram: Unified Hybrid RAG & Reciprocal Engine
```
       User A Narrative (Self + Partner)             User B Narrative (Self + Partner)
                     │                                             │
      ┌──────────────┴──────────────┐               ┌──────────────┴──────────────┐
      │ Taxonomy-Guided Extraction  │               │ Taxonomy-Guided Extraction  │
      │ (Self Profile vs Partner)   │               │ (Self Profile vs Partner)   │
      └──────────────┬──────────────┘               └──────────────┬──────────────┘
                     ▼                                             ▼
      ┌─────────────────────────────┐               ┌─────────────────────────────┐
      │   4-Aspect Profile Chunks   │               │   4-Aspect Profile Chunks   │
      │ - Lifestyle & Hobbies       │               │ - Lifestyle & Hobbies       │
      │ - Personality & Values      │               │ - Personality & Values      │
      │ - Ideal Partner Criteria    │               │ - Ideal Partner Criteria    │
      │ - Synthesized Persona Tags  │               │ - Synthesized Persona Tags  │
      └──────────────┬──────────────┘               └──────────────┬──────────────┘
                     │                                             │
                     └──────────────────────┬──────────────────────┘
                                            ▼
                       ┌─────────────────────────────────────────┐
                       │ Hybrid Retrieval & Candidate Filtering  │
                       │ 1. Hard Filter Pre-check (Age, Sex)     │
                       │ 2. Dual Dense Vector ANN (pgvector/mem) │
                       │ 3. Lexical BM25 + Hashtag Overlap       │
                       │ 4. Reciprocal Rank Fusion (RRF)         │
                       └────────────────────┬────────────────────┘
                                            ▼
                       ┌─────────────────────────────────────────┐
                       │ Ontological & Cultural Capital Engine   │
                       │ - Wu & Palmer Tree Distance (Sim_WP)    │
                       │ - 4D Cultural Context Vector (v_c)      │
                       │   Rel = 0.6 * Sim_WP + 0.4 * cos(v_c)   │
                       └────────────────────┬────────────────────┘
                                            ▼
                       ┌─────────────────────────────────────────┐
                       │ Reciprocal Reranker: RECON Scoring      │
                       │ - Bidirectional Satisfaction C(A->B)    │
                       │   and C(B->A)                           │
                       │ - Asymmetric Dealbreaker Penalties      │
                       │ - Harmonic Mean: 2*C_fwd*C_rev/(fwd+rev)│
                       └────────────────────┬────────────────────┘
                                            ▼
                       ┌─────────────────────────────────────────┐
                       │ Tiering & Explainability (R4 Output)    │
                       │ - Primary Matches (>= 70%)              │
                       │ - "You Might Also Like" (40% - 69%)     │
                       │ - 6-Layer Transparent Audit Breakdown   │
                       └─────────────────────────────────────────┘
```

#### Detailed Component Specifications:

1. **Integration into `HybridRagEngine`**:
   - Extend `backend/src/infrastructure/hybrid_rag.rs` to compute reciprocal satisfaction directly:
     ```rust
     pub struct HybridReciprocalMatch {
         pub candidate_id: String,
         pub reciprocal_score: f32,       // Harmonic mean percentage [0.0, 100.0]
         pub forward_satisfaction: f32,   // C(viewer -> candidate)
         pub reverse_satisfaction: f32,   // C(candidate -> viewer)
         pub coverage: f32,
         pub aspect_breakdown: HashMap<ChunkAspect, f32>,
         pub components: Vec<ScoreComponent>,
         pub recommendation_rationale: String,
         pub tier: RecommendationTier,
     }
     ```
   - In `HybridRagEngine::retrieve_and_rerank`:
     - Stage 1 (Retrieval): Run multi-aspect dense + lexical + hashtag scoring with RRF across the candidate pool.
     - Stage 2 (Bidirectional Evaluation): For top candidates, evaluate both forward satisfaction $C(A \to B)$ and reverse satisfaction $C(B \to A)$.
     - Stage 3 (Harmonic RECON Reranking):
       $$R(A, B) = \frac{2 \cdot C(A \to B) \cdot C(B \to A)}{C(A \to B) + C(B \to A)}$$
       If either $C(A \to B) = 0$ or $C(B \to A) = 0$, then $R(A, B) = 0$.

2. **Vector Storage Architecture**:
   - **PostgreSQL (`pgvector`)**:
     - Maintain existing dual vector table `persona_profiles` with `self_embedding` and `preference_embedding` using HNSW cosine indexes.
     - Vector input: Blend raw prompt prose with structured taxonomic JSON to capture both semantic tone (writing style, nuance) and explicit factual constraints.
   - **Local / In-Memory Mode**:
     - In `PersonaStore::retrieve` for SQLite/demo mode: load cached candidate embeddings into memory, compute cosine distance directly against viewer vectors, and sort by top-150 forward and reverse candidates before passing to RECON scoring.

3. **Ontological & Cultural Capital Distance Engine**:
   - **Expanded Ontology Tree**:
     - Root: `Lifestyle_And_Leisure` (Depth = 1)
     - Level 2: `Food_And_Dining`, `Sports_And_Fitness`, `Arts_And_Culture`, `Travel_And_Outdoors`, `Pets_And_Nature`, `Home_And_Mind`
     - Level 3: `Social_Beverages`, `Culinary_Arts`, `Endurance_Sports`, `Strength_Sports`, `Visual_Arts`, `Music_And_Performance`, `Companion_Animals`
     - Level 4: `Alcoholic_Drinks`, `Specialty_Non_Alcoholic`, `Running_Sports`, `Bouldering_Climbing`, `Cats`, `Dogs`
     - Level 5: `Wine`, `Beer`, `Cocktails`, `Coffee_Matcha`, `Marathon`, `Trail_Running`
     - Level 6: `Fine_Red_Wine`, `Natural_Wine`, `Craft_IPA`, `Commercial_Lager`, `Drip_Coffee`
   - **Wu & Palmer Calculation**:
     $$Sim_{WP}(C_1, C_2) = \frac{2 \cdot \text{Depth}(LCS(C_1, C_2))}{\text{Depth}(C_1) + \text{Depth}(C_2)}$$
   - **4D Cultural Context Vector ($\mathbf{v}_c$)**:
     $\mathbf{v}_c = (\text{aesthetic\_craft}, \text{social\_energy}, \text{status\_luxury}, \text{omnivore\_openness}) \in [0.0, 1.0]^4$.
   - **Dual-Layer Relatedness Formula**:
     $$Rel(a_i, a_j) = 0.6 \cdot Sim_{WP}(a_i, a_j) + 0.4 \cdot \cos(\mathbf{v}_{c,i}, \mathbf{v}_{c,j})$$
     - *Concrete Example*: Natural Wine $(\mathbf{v} = [0.9, 0.4, 0.5, 0.9])$ vs Craft IPA $(\mathbf{v} = [0.85, 0.5, 0.4, 0.85])$:
       $Sim_{WP} = \frac{2 \times 4}{6 + 6} = 0.667$. Cosine similarity $= 0.985$. Combined $Rel = 0.6(0.667) + 0.4(0.985) = 0.794$ (Strong match in Cultural Omnivore Bridge Zone).
       Commercial Lager in noisy stadium $(\mathbf{v} = [0.2, 0.9, 0.2, 0.3])$ vs Natural Wine: Cosine similarity $= 0.35$. Combined $Rel = 0.6(0.667) + 0.4(0.35) = 0.540$ (Properly penalized).

---

### 2.3 Concrete Design Specification for R4: Match Scoring, Explainability & Alternative Recommendations

#### 1. Overall Match Percentage Computation
- Normalized percentage: $\text{MatchPercent} = \text{round}(100.0 \cdot R(A, B))$.
- Threshold Boundaries:
  - **Primary Matches**: $\ge 70.0\%$ (Passes all hard filters, strong mutual criteria alignment).
  - **"You Might Also Like"**: $[40.0\%, 70.0\%)$ (Passes all hard filters, moderate reciprocal score with high-affinity bridge).
  - **Below Threshold**: $< 40.0\%$ (Excluded from recommendation display).

#### 2. Transparent Dimension-Level Alignment & Dealbreaker Evaluation
- **Classification of Criteria**:
  1. **Hard Eligibility Gates** (Sex/Gender, Legal Age 18+, Geo-bounds): Binary check in pre-filter; violations immediately disqualify candidate ($C = 0.0$).
  2. **Dealbreakers** (Smoking, Drinking excess, Hostility, Bad Hygiene, Arrogance):
     - If marked non-negotiable by user: applies an **asymmetric penalty multiplier**:
       $$\text{Penalty} = 3.0 \times \text{Weight}$$
       Definitively drops candidate score below the recommendation threshold ($< 40\%$) or assigns status `dealbreaker_violated`.
     - Generates an auditable `ScoreComponent`:
       ```json
       {
         "direction": "you_to_them",
         "attribute": "smoking",
         "desired": "never",
         "actual": "smoker",
         "status": "dealbreaker_violated",
         "score": 0.0,
         "weight": 3.0,
         "evidence": "สูบบุหรี่บ้างเวลาสังสรรค์"
       }
       ```
  3. **Soft Preferences**: Evaluated via exact match (1.0), ontological relatedness ($Rel \in [0.4, 0.9]$), or missing (0.0).
- **6-Layer Grouped Explanation**:
  Expose components categorized by inference layer:
  - **Layer 1: Situational & Demographics** (Age, Location, Language)
  - **Layer 3: Personality Facets** (Openness/Aesthetics, Conscientiousness/Discipline, Extraversion/Social Ratio)
  - **Layer 4: Motivational Values** (Schwartz Circular Continuum: Self-Direction, Benevolence, Universalism)
  - **Layer 5: Cultural Taste & Lifestyle** (Bourdieu Cultural Capital, Omnivore Bridge, AIO Activities)
  - **Layer 6: Mate Selection Criteria** (ISM Warmth/Trust, Dealmakers, Dealbreakers)

#### 3. "You Might Also Like" Recommendation Engine
Instead of presenting candidates in $[40\%, 70\%)$ as merely "lower-scoring," explain the specific bridging mechanism:
1. **Near-Threshold Compatibility**: Candidates scoring $62\% - 69\%$ with high evidence coverage ($\ge 80\%$) where minor soft criteria were unaddressed.
2. **Cultural Omnivore Bridge**: Candidates with distinct surface activities that share deep cultural capital dispositions (e.g., Natural Wine $\leftrightarrow$ Craft Beer / Specialty Coffee, Indie Music $\leftrightarrow$ Art Gallery).
3. **Compatible Value Continuums**: Based on Schwartz's Circular Theory of Basic Human Values:
   - Adjacent values are mutually supportive (e.g., Self-Direction $\leftrightarrow$ Stimulation, Benevolence $\leftrightarrow$ Universalism).
   - Tag: `"Compatible Value Continuum: ทั้งคู่ให้ความสำคัญกับการเปิดรับการเปลี่ยนแปลง (Openness to Change)"`.
4. **Complementary Psychometrics**: Complementary social ratios (e.g., Introvert seeker with Moderate Extravert who respects quiet space).

---

### 2.4 Concrete Design Specification for the Verification Suite

#### 1. Synthetic Profile Generator across the 6 Inference Layers
Create a dedicated generator module (`scripts/synthetic-persona-generator.mjs` and `backend/tests/fixtures/synthetic_personas.rs`) producing parameterized persona pairs:

| Pair Type | Persona A Attributes | Persona B Attributes | Target Test Assertion |
|---|---|---|---|
| **Pair 1: High Mutual Match** | Age 28, Wine, Bouldering, High Aesthetics, Self-Direction | Age 29, Natural Wine, Hiking, High Aesthetics, Self-Direction | Reciprocal Score $\ge 85\%$, Primary tier, `matched` / `related`. |
| **Pair 2: Asymmetric Interest** | Wants cats, high warmth, serious relationship; gives B $95\%$ | Wants casual, travel, no pets; gives A $15\%$ | RECON harmonic mean $< 26\%$, excluded from primary; penalizes one-sided interest. |
| **Pair 3: Cultural Omnivore Bridge** | Natural Wine, Jazz, Drip Coffee, INTJ | Craft IPA, Indie Music, Bouldering, ENFP | Score in $[55\%, 68\%]$, tagged as "You Might Also Like" via Cultural Omnivore Bridge. |
| **Pair 4: Dealbreaker Violation** | Non-smoker, strict Dealbreaker: "no smoking" | Smoker (social), otherwise 100% overlap | Status: `dealbreaker_violated`, score $< 35\%$ or disqualified; transparent audit log. |
| **Pair 5: Schwartz Opposing Values** | High Conformity: Rules & Security (Tradition) | High Self-Direction: Action & Stimulation | Value clash detected, low score on Values aspect, tagged conflicting. |
| **Pair 6: Anti-Stereotypical Persona** | Male kindergarten teacher, loves baking & knitting | Female aerospace engineer, loves motorsport | Tests LLM extraction bias resistance and preference ownership integrity. |
| **Pair 7: GUMO Situational Durability** | Short-term stress (hours), permanent education (years) | Seeker filters on permanent attributes | Durability tag verification: transient state does not pollute permanent profile. |

#### 2. Automated Benchmark Evaluation Suite
Implement a comprehensive test harness (`backend/tests/reciprocal_matching_benchmark.rs` and `scripts/benchmark-suite.mjs`):
- **Benchmark Metric 1: Extraction Precision & Recall**:
  - Validates extraction of 6-layer attributes from unconstrained narratives.
  - Zero tolerance for Preference Ownership Confusion (self facts in partner vector or vice-versa).
  - Target: $\ge 90\%$ attribute extraction precision; $0\%$ fabricated attributes.
- **Benchmark Metric 2: Reciprocal Scoring Correctness**:
  - Harmonic mean symmetry: $R(A, B) \equiv R(B, A)$ within $\pm 0.001$.
  - Monotonicity: Increasing one party's satisfaction while holding the other constant strictly increases $R(A, B)$.
  - One-sided penalty: When $C(A \to B) = 0.9$ and $C(B \to A) = 0.1$, $R(A, B) \le 0.18$.
- **Benchmark Metric 3: RAG Retrieval Recall & Ranking**:
  - Evaluates multi-aspect candidate retrieval using `HybridRagEngine`.
  - Target: Top-100 candidate retrieval recall $\ge 90\%$ against ground truth pairings.
- **Benchmark Metric 4: UI Responsiveness & End-to-End Latency**:
  - Playwright test asserting two-prompt onboarding $\to$ draft preview $\to$ match card render in $< 2.0\text{s}$ under demo mode and $< 5.0\text{s}$ under live provider mode.

#### 3. Status of Existing Test Frameworks
- **Rust Tooling**: `cargo test` is fully operational; clean builds; test suites (`api_flow.rs`, `two_prompt_flow.rs`, `rag_recall_benchmark.rs`) pass without error.
- **Playwright Tooling**: `@playwright/test ^1.56.1` is configured with multi-project web servers (`playwright.config.ts` and `playwright.persona.config.ts`), supporting headless Chromium execution against Expo web and Axum backend.

---

## 3. Caveats

1. **Storage Modes & Scale Trade-offs**:
   - In PostgreSQL environments, `pgvector` HNSW indexes provide sub-10ms approximate nearest neighbor search over millions of records. In SQLite demo mode, candidate retrieval is bounded to 500 rows. The in-memory cosine ranking pass must be kept lightweight to prevent CPU bottlenecks when testing large synthetic sets locally.
2. **LLM Extraction Non-determinism**:
   - Live LLM providers (e.g. OpenAI GPT-4o / GPT-4.1-mini) can occasionally exhibit variance in JSON attribute naming unless constrained by strict structured outputs (`response_format: { type: "json_object" }` or JSON schema). The fallback deterministic demo extractor ensures zero-cost, 100% deterministic test execution.
3. **Thai Language Tokenization in Hybrid RAG**:
   - Current BM25 lexical search in `HybridRagEngine` utilizes 3-character shingles for Thai text. While effective for substring and keyword recall, complex morphological Thai compound words without spaces can benefit from expanded character n-grams or dictionary matching.
4. **Empirical Calibration of Weights**:
   - The proposed weights ($\alpha = 0.6$ for Wu & Palmer vs $0.4$ for Cultural Context; $3.0\times$ dealbreaker penalty) are derived from the research synthesis. Fine-tuning these hyperparameters against real user feedback and conversion data remains an ongoing production operational task.

---

## 4. Conclusion

1. **R3 (Hybrid Ontological & Vector Reciprocal Matching Engine)**:
   - Successfully designed as a direct extension of `HybridRagEngine`.
   - Combines multi-aspect chunk retrieval (Lifestyle, Personality, Criteria, Tags) with an expanded Wu & Palmer LCS ontological distance engine and 4D Cultural Context vector ($Rel = 0.6 \cdot Sim_{WP} + 0.4 \cdot \cos(\mathbf{v}_c)$).
   - Replaces linear score averaging with the mathematically rigorous RECON Harmonic Mean, eliminating one-sided attraction.
2. **R4 (Match Scoring, Explainability & Alternative Recommendations)**:
   - Provides a calibrated 0–100% reciprocal match percentage.
   - Replaces binary hard-criterion drops with structured asymmetric dealbreaker penalties ($3.0\times$ penalty) and explicit audit logs.
   - Enriches "You might also like" recommendations with 4 grounded sociological mechanisms (Near-threshold, Cultural Omnivore bridges, Schwartz value continuums, and complementary psychometrics).
3. **Verification Suite**:
   - Specifies a 7-pair diverse synthetic profile generator covering all 6 inference layers.
   - Formulates a 4-part automated benchmark evaluation suite validating extraction precision, harmonic symmetry, RAG retrieval recall, and UI performance.
   - Existing Rust and Playwright test harnesses are in excellent health and fully ready to host these benchmark extensions.

---

## 5. Verification Method

To independently verify the findings, models, and test suites analyzed in this report, execute the following commands and inspect the referenced source lines:

### 1. Verify Existing Backend Unit & Integration Tests
```bash
# Run two-prompt persona reciprocal matching tests (10 unit tests + 4 integration tests)
cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow

# Run multi-aspect Hybrid RAG recall benchmark (52 profiles, asserts recall >= 90%)
cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark

# Run API flow tests
cargo test --manifest-path backend/Cargo.toml --test api_flow
```
*Expected Result*: All tests pass with zero failures.

### 2. Inspect Key Architectural Seams
- **RECON Harmonic Mean & Wu & Palmer**: View `backend/src/domain/persona.rs` lines 256–265 (`wu_palmer`) and lines 757–763 (`harmonic_mean`).
- **Hybrid RAG Engine & Aspect Retrieval**: View `backend/src/infrastructure/hybrid_rag.rs` lines 240–358 (`retrieve_and_rerank` and `TwoWayBreakdown`).
- **Dual Vector ANN Storage**: View `backend/src/infrastructure/persona.rs` lines 194–201 (PostgreSQL HNSW indexes) and lines 305–312 (dual vector retrieval query).
- **Match Breakdown UI & "You Might Also Like"**: View `mobile/src/screens/PersonaMatchesScreen.tsx` lines 38–44 (tier rendering) and lines 80–87 (`ComponentRow`).
- **Research Taxonomy Blueprint**: View `docs/research/user-provided-human-inference.txt` (sections on Wu & Palmer LCS, 2D Taste Plane, RECON, and 7 Dealbreakers).

### 3. Verify Playwright E2E UI Flow
```bash
# Run Playwright persona matching test against Expo web and Axum backend
npx playwright test --config playwright.persona.config.ts
```
*Expected Result*: Browser tests complete successfully, creating two prompts, reviewing extracted facts, confirming, verifying primary and also-like match cards, and testing chat.
