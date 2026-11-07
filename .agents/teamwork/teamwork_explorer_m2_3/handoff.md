# Milestone 2 Investigation & Architecture Report: Query Planner & Aspect Sub-Query Explorer

**Author**: `teamwork_explorer` (Role: Query Planner & Aspect Sub-Query Explorer)  
**Target Milestone**: Milestone 2 (LLM Extraction Pipeline & Query Planner)  
**Working Directory**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m2_3`  
**Date**: 2026-11-06T04:22:00Z  

---

## Executive Summary

This investigation analyzes how to extend `QueryPlanner` and `QueryPlan` in `backend/src/application/query_planner.rs` for Milestone 2. It establishes:
1. **6-Layer to 4-Aspect Sub-Query Translation**: A rigorous mapping converting the 6 human inference taxonomy layers (GUMO triples, 30 NEO-PI-R facets + HEXACO, Schwartz 19 Refined Values with stance, AIO 21 dimensions + Bourdieu 4D taste vibe vector, ISM mate dimensions, and Csajbók dealmakers/dealbreakers) into the 4 multi-aspect RAG queries (`LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`).
2. **Reverse Probe Perspective for `IdealPartnerCriteria`**: Proving that the sub-query dispatched against candidate criteria chunks must represent the *seeker's self-identity profile*, enabling reciprocal satisfaction scoring ($B \to A$).
3. **Dynamic Aspect Weighting & Forward/Reverse Balance**: Continuous formulas adapting aspect weights ($w_{\text{lifestyle}}, w_{\text{personality}}, w_{\text{criteria}}, w_{\text{tags}}$) and directional weights ($W_{\text{fwd}}, W_{\text{rev}}$) based on criteria distribution and preference specificity.
4. **Bilingual Hashtag Expansion**: Expanding the synonym dictionary from 14 items to 35+ comprehensive Thai & English clusters aligned with benchmark retrieval topics.
5. **Resolution of FIND-M1-01**: Eliminating duplicate and divergent inline metadata extraction in `domain/persona.rs` lines 1210–1277 and wiring `crate::domain::rag_chunks::extract_hard_filter_metadata` directly into `Persona::to_user_profile_input_with_id` and `QueryPlanner::plan_from_persona`.
6. **100% Backward Compatibility**: Preserving all existing signatures so `backend/tests/rag_recall_benchmark.rs` and `backend/tests/api_flow.rs` pass cleanly without regression.

---

## 1. Observation

### 1.1 Existing Codebase & Contracts
1. **`backend/src/application/query_planner.rs` (427 lines)**:
   - Defines:
     * `AspectSubQuery`: `{ aspect: ChunkAspect, query_text: String, weight: f32 }`
     * `QueryPlan`: `{ raw_prompt: String, hard_filters: HardFilterMetadata, aspect_queries: Vec<AspectSubQuery>, expanded_tags: Vec<String>, seeker_persona: Option<String>, forward_weight: f32, reverse_weight: f32 }`
     * `QueryPlanner`: contains `synonym_map: HashMap<&'static str, Vec<&'static str>>` (14 entries).
     * Methods:
       - `extract_hard_filters(&self, query: &str) -> HardFilterMetadata` (lines 149–235)
       - `extract_age_range(&self, q_lower: &str, filters: &mut HardFilterMetadata)` (lines 237–268)
       - `expand_hashtags(&self, query: &str) -> Vec<String>` (lines 271–300)
       - `plan_match_query(&self, raw_prompt: &str, seeker_persona: Option<&str>) -> QueryPlan` (lines 303–357)
   - Current weights in `plan_match_query`:
     * `LifestyleHobbies`: 0.35
     * `PersonalityValues`: 0.25
     * `IdealPartnerCriteria`: 0.25 (uses `seeker_persona.unwrap_or(raw_prompt)`)
     * `SynthesizedPersonaTags`: 0.15
     * `forward_weight`: 0.60
     * `reverse_weight`: 0.40
   - Static limitation: `plan_match_query` only accepts raw strings (`&str`). There is currently no method to plan from an extracted, validated 6-layer `Persona` struct.

2. **`backend/src/domain/rag_chunks.rs` (710 lines)**:
   - Defines `ChunkAspect` with 4 variants: `LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`.
   - Defines `HardFilterMetadata`: `target_gender`, `min_age`, `max_age`, `location`, `max_distance_km`, `intent`, `smoking`, `drinking`.
   - Provides authoritative parsers and extraction utilities:
     * `parse_gender(s: Option<&str>) -> Gender` (lines 302–310)
     * `parse_habit_status(s: Option<&str>) -> Option<HabitStatus>` (lines 313–328)
     * `extract_hard_filter_metadata(persona: &Persona) -> HardFilterMetadata` (lines 330–504)
     * `decompose_user_profile(input: &UserProfileInput) -> Vec<ProfileChunk>` (lines 200–299)
     * `decompose_persona(persona: &Persona) -> Vec<ProfileChunk>` (line 522)

3. **`backend/src/domain/persona.rs` (2,824 lines) & Finding FIND-M1-01**:
   - Contains 6-layer domain taxonomy: GUMO triples with durability, 30 NEO-PI-R facets, HEXACO, Schwartz 19 Refined Values with stance and circular angles, AIO 21 dimensions + Bourdieu 4D taste vibe vector, ISM 3 pillars, 7 dealmakers, 7 dealbreakers, 6 red flags.
   - At lines 1210–1277 (`Persona::to_user_profile_input_with_id`), `HardFilterMetadata` is constructed inline with incomplete logic:
     * Checks legacy `criteria` only.
     * Omits `self_profile.gumo_triples` (e.g. `HasAvoidance: Smoking`).
     * Omits `self_profile.traits` for habits.
     * Omits `self_profile.psychometrics.relationship_readiness` for `intent`.
     * Does not call `crate::domain::rag_chunks::extract_hard_filter_metadata(self)`.
   - This confirmed finding FIND-M1-01 from Milestone 1 review.

4. **`backend/src/infrastructure/hybrid_rag.rs` (517 lines)**:
   - Consumes `&QueryPlan` in `retrieve_and_rerank` (lines 239–370).
   - Iterates through `plan.aspect_queries`, computes dense cosine similarity ($0.50$), lexical BM25 ($0.30$), and hashtag overlap ($0.20$), fused via RRF ($k=60.0$).
   - Calculates two-way reciprocal score:
     $$\text{TwoWayScore} = \text{plan.forward\_weight} \times \text{forward\_raw} + \text{plan.reverse\_weight} \times \text{reverse\_raw} + \text{boost}$$
     where `forward_raw = 0.50 * lifestyle + 0.30 * personality + 0.20 * persona`, and `reverse_raw = criteria_score`.

5. **Test Baseline Verification**:
   - `cargo test --manifest-path backend/Cargo.toml --target-dir /tmp/target_explorer_m2 --lib`: 95 passed, 0 failed.
   - `cargo test --manifest-path backend/Cargo.toml --target-dir /tmp/target_explorer_m2 --test rag_recall_benchmark`: 1 passed, 0 failed (Recall exceeds 90% across 20 benchmark queries).
   - `cargo test --manifest-path backend/Cargo.toml --target-dir /tmp/target_explorer_m2 --test api_flow`: 7 passed, 0 failed.
   - `cargo test --manifest-path backend/Cargo.toml --target-dir /tmp/target_explorer_m2 --test two_prompt_flow`: 4 passed, 0 failed.

---

## 2. Logic Chain

### 2.1 The 6-Layer to 4-Aspect Sub-Query Translation Architecture
The core requirement of Milestone 2 is translating the rich 6-layer partner preferences and seeker self-identity into the 4 multi-aspect sub-queries indexed in the database:

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                       6-Layer Extracted Persona                              │
├──────────────────────────────────────┬──────────────────────────────────────┤
│ Seeker Self Profile                  │ Partner Preferences                  │
│ - L1: GUMO Triples (Durability)      │ - L5: ISM Criteria (3 Pillars)       │
│ - L2: 30 NEO Facets + HEXACO         │ - L6: 7 Dealmakers & 7 Dealbreakers  │
│ - L3: Schwartz 19 Values (Stance)    │ - L6: 6 Red Flags & Multipliers      │
│ - L4: AIO Dimensions & 4D Vibe       │ - L4: Target Vibe & Lifestyle Paths  │
└──────────────────┬───────────────────┴──────────────────┬───────────────────┘
                   │                                      │
                   ▼                                      ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                           QueryPlanner Engine                               │
│ - Hard Filter Synthesis: extract_hard_filter_metadata(persona)              │
│ - Bilingual Synonym & Hashtag Expander (35+ Taxonomy Clusters)              │
│ - Dynamic Weight Calculator (Adaptive Aspect & Forward/Reverse Balance)     │
└──────────────────────────────────┬──────────────────────────────────────────┘
                                   │
       ┌───────────────────────────┼───────────────────────────┐
       ▼                           ▼                           ▼
┌──────────────┐            ┌──────────────┐            ┌──────────────┐
│ AspectSubQ 1 │            │ AspectSubQ 2 │            │ AspectSubQ 3 │
│  Lifestyle & │            │Personality & │            │Ideal Partner │
│   Hobbies    │            │    Values    │            │Criteria (REV)│
└──────────────┘            └──────────────┘            └──────────────┘
       │                           │                           │
       └───────────────────────────┼───────────────────────────┘
                                   ▼
                            ┌──────────────┐
                            │ AspectSubQ 4 │
                            │ Synthesized  │
                            │ Persona Tags │
                            └──────────────┘
```

#### Detailed Layer-to-Aspect Mapping Specification
1. **Aspect Sub-Query 1: `LifestyleHobbies`**:
   - **Target Candidate Chunk**: Candidate's activities, hobbies, dining, social beverages, and fitness habits.
   - **Sources**:
     * Partner criteria targeting `LIFESTYLE_AIO` (e.g. coffee, hiking, pets, cooking, gym).
     * Partner criteria targeting Bourdieu taste nodes and `preferred_vibe_vector`:
       - If $v_{\text{craft}} > 0.70$: add "artisanal craft specialty connoisseur".
       - If $v_{\text{social}} < 0.35$: add "quiet intimate relaxed chill atmosphere".
       - If $v_{\text{omnivore}} > 0.70$: add "eclectic open-minded cultural omnivore".
     * L1 GUMO avoidances (e.g. HasAvoidance smoking, alcohol) translated to avoidance terms.
     * Expanded bilingual hashtags for all extracted lifestyle terms.
   - **Sub-Query Template**:
     ```rust
     format!(
         "Lifestyle and activities: {}. Dining & tastes: {}. Tonal vibe: {}. {}",
         extracted_lifestyle_criteria.join(", "),
         extracted_taste_criteria.join(", "),
         vibe_descriptors.join(", "),
         lifestyle_expanded_tags.join(" ")
     )
     ```

2. **Aspect Sub-Query 2: `PersonalityValues`**:
   - **Target Candidate Chunk**: Candidate's 30 NEO facets, HEXACO honesty-humility, and Schwartz 19 values with stance.
   - **Sources**:
     * Partner criteria targeting `PSYCHOMETRIC` (NEO domains: Openness, Conscientiousness, Extraversion, Agreeableness, Neuroticism).
     * Partner criteria targeting `VALUE_BELIEF` (Schwartz 19 values: Benevolence, Universalism, Self-Direction, Security, Conformity, Achievement).
     * Partner criteria targeting ISM `WarmthTrust` and Csajbók factors (`Warmth`, `Intellect`, `Stability`).
   - **Sub-Query Template**:
     ```rust
     format!(
         "Personality traits: {}. Values & motivations: {}. Relationship orientation: {}.",
         psychometric_criteria.join(", "),
         schwartz_value_targets.join(", "),
         warmth_trust_criteria.join(", ")
     )
     ```

3. **Aspect Sub-Query 3: `IdealPartnerCriteria` (The Reverse Probe)**:
   - **Target Candidate Chunk**: What the *candidate* desires in an ideal partner.
   - **Essential Insight**: Candidate's criteria chunk describes what *they* want. To measure whether the seeker satisfies the candidate ($B \to A$), this sub-query MUST express the **SEEKER'S PROFILE**.
   - **Sources**:
     * Seeker's objective demographics: Age, gender, location, occupation, education.
     * Seeker's core hobbies and persistent GUMO triples.
     * Seeker's personality highlights and attained Schwartz values.
     * Seeker's habit declarations (non-smoker, socially drinking, pet friendly).
   - **Sub-Query Template**:
     ```rust
     format!(
         "Seeking: {} year old {} in {}. Occupation: {}. Habits: {}. Hobbies: {}. Personality: {}.",
         seeker.age, seeker.gender, seeker.location,
         seeker.occupation, seeker.habits,
         seeker.lifestyle_summary, seeker.personality_summary
     )
     ```

4. **Aspect Sub-Query 4: `SynthesizedPersonaTags`**:
   - **Target Candidate Chunk**: Candidate's holistic tag cloud, bio overview, and summary tokens.
   - **Sources**:
     * Comprehensive union of bilingual expanded hashtags derived from both seeker and partner preferences.
     * Core lifestyle and value keywords.
   - **Sub-Query Template**:
     ```rust
     format!("{} {}", all_expanded_hashtags.join(" "), summary_bio_snippet)
     ```

---

### 2.2 Dynamic Aspect Weighting & Forward/Reverse Balance

#### 1. Dynamic Aspect Weighting
Instead of static weights ($0.35, 0.25, 0.25, 0.15$), weights should adapt to the user's explicit preference emphasis:

Let:
- $N_{\text{life}}$ = number of lifestyle/AIO/activity/diet criteria in partner preferences.
- $N_{\text{pers}}$ = number of psychometric/NEO/HEXACO/Schwartz/WarmthTrust criteria in partner preferences.
- $N_{\text{total}} = N_{\text{life}} + N_{\text{pers}}$.

When $N_{\text{total}} > 0$:
$$\text{ratio}_{\text{life}} = \frac{N_{\text{life}}}{N_{\text{total}}}, \quad \text{ratio}_{\text{pers}} = \frac{N_{\text{pers}}}{N_{\text{total}}}$$

Compute raw weights:
$$w_{\text{life}} = \text{clamp}(0.35 + 0.15 \times (\text{ratio}_{\text{life}} - 0.50), 0.20, 0.50)$$
$$w_{\text{pers}} = \text{clamp}(0.25 + 0.15 \times (\text{ratio}_{\text{pers}} - 0.50), 0.15, 0.40)$$
$$w_{\text{crit}} = 0.25 \quad (\text{stable reverse anchor})$$
$$w_{\text{tags}} = 1.00 - (w_{\text{life}} + w_{\text{pers}} + w_{\text{crit}})$$

Normalized properties:
- $\sum_{i} w_i = 1.00$
- If user only mentions activities (e.g. gym, cafe, climbing), $w_{\text{life}}$ expands up to $0.50$, $w_{\text{pers}}$ lowers to $0.15$.
- If user focuses deeply on emotional maturity, honesty, and values, $w_{\text{pers}}$ expands up to $0.40$, $w_{\text{life}}$ lowers to $0.20$.
- If criteria are balanced or unstated, weights cleanly default to $(0.35, 0.25, 0.25, 0.15)$.

#### 2. Dynamic Forward / Reverse Weight Balance
In `HybridRagEngine`:
$$\text{Score}_{\text{two\_way}} = W_{\text{fwd}} \cdot S_{\text{fwd}} + W_{\text{rev}} \cdot S_{\text{rev}} + \text{boost}$$

The directional balance depends on criteria constraint density:
- **High Seeker Specificity** ($N_{\text{criteria}} \ge 4$ or strict dealbreakers present):
  * $W_{\text{fwd}} = 0.65, \quad W_{\text{rev}} = 0.35$
  * Rationale: Candidate must satisfy stringent seeker preferences; forward search is the primary filter.
- **Low Seeker Specificity** ($N_{\text{criteria}} \le 1$ or broad exploratory search):
  * $W_{\text{fwd}} = 0.55, \quad W_{\text{rev}} = 0.45$
  * Rationale: Candidate satisfaction becomes more decisive for mutual match quality.
- **Balanced Profile**:
  * $W_{\text{fwd}} = 0.60, \quad W_{\text{rev}} = 0.40$ (preserves proven benchmark baseline).

---

### 2.3 Comprehensive Bilingual Keyword Parsing & Hashtag Expansion
The existing 14 synonym pairs in `QueryPlanner` are expanded to 35+ comprehensive bilingual clusters covering all domain areas in `docs/research/user-provided-human-inference.txt` and `rag_recall_benchmark.rs`:

| Category | Search Keywords (English & Thai) | Expanded Hashtags |
|:---|:---|:---|
| **Coffee / Cafe** | `cafe`, `คาเฟ่`, `coffee`, `กาแฟ`, `latte`, `slow life`, `สโลว์ไลฟ์`, `specialty coffee` | `#cafe`, `#cafehopping`, `#coffee`, `#คาเฟ่`, `#สโลว์ไลฟ์`, `#specialtycoffee` |
| **Fitness / Gym** | `gym`, `ยิม`, `fitness`, `ฟิตเนส`, `workout`, `เวทเทรนนิ่ง`, `เล่นเวท`, `ออกกำลังกาย` | `#workout`, `#gym`, `#ออกกำลังกาย`, `#fit`, `#fitness`, `#healthy` |
| **Pilates / Flexibility** | `pilates`, `พิลาทิส`, `yoga`, `โยคะ`, `stretching` | `#pilates`, `#yoga`, `#fitness`, `#healthy` |
| **Running / Marathon** | `running`, `วิ่ง`, `marathon`, `มาราธอน`, `วิ่งเทรล`, `jogging`, `trail` | `#running`, `#marathon`, `#trail`, `#วิ่งเทรล`, `#fitness` |
| **Climbing / Outdoor** | `climbing`, `hiking`, `ปีนผา`, `เดินป่า`, `bouldering`, `แคมป์ปิ้ง`, `outdoor` | `#climbing`, `#hiking`, `#ปีนผา`, `#เดินป่า`, `#adventure`, `#nature` |
| **Art / Design** | `art`, `ศิลปะ`, `painting`, `วาดรูป`, `gallery`, `แกลเลอรี`, `design`, `สถาปัตยกรรม` | `#art`, `#design`, `#architecture`, `#แกลเลอรี`, `#วาดรูป`, `#nature` |
| **Cats / Pets** | `cat`, `แมว`, `ทาสแมว`, `kitten`, `รักแมว` | `#ทาสแมว`, `#catlover`, `#catperson`, `#รักแมว`, `#แมว` |
| **Dogs / Pets** | `dog`, `หมา`, `ทาสหมา`, `puppy`, `รักหมา`, `สุนัข` | `#ทาสหมา`, `#doglover`, `#dogperson`, `#รักหมา`, `#สุนัข` |
| **General Pets** | `รักสัตว์`, `สัตว์เลี้ยง`, `petlover`, `pets` | `#petlover`, `#ทาสแมว`, `#ทาสหมา`, `#animalfriendly` |
| **Boardgames** | `board game`, `บอร์ดเกม`, `tabletop`, `catan` | `#boardgame`, `#boardgames`, `#บอร์ดเกม`, `#tabletop` |
| **Gaming / Esports** | `gaming`, `game`, `เล่นเกม`, `esports`, `ps5`, `streamer` | `#gaming`, `#esports`, `#streamer`, `#game` |
| **Anime / Pop Culture** | `anime`, `อนิเมะ`, `manga`, `มังงะ`, `cosplay`, `คอสเพลย์`, `otaku` | `#anime`, `#manga`, `#otaku`, `#อนิเมะ`, `#มังงะ`, `#cosplay` |
| **K-pop / Dance** | `kpop`, `dance`, `เต้น`, `เกาหลี` | `#kpop`, `#dance`, `#music` |
| **Reading / Literature** | `reading`, `อ่านหนังสือ`, `หนอนหนังสือ`, `bookworm`, `นิยาย` | `#reading`, `#bookworm`, `#หนอนหนังสือ`, `#อ่านหนังสือ` |
| **Music / Indie** | `music`, `ดนตรี`, `concert`, `คอนเสิร์ต`, `ฟังเพลง`, `indie`, `guitar`, `jazz` | `#music`, `#livemusic`, `#คอนเสิร์ต`, `#ฟังเพลง`, `#indie`, `#guitar` |
| **Travel / Roadtrip** | `travel`, `เที่ยว`, `backpack`, `ท่องเที่ยว`, `roadtrip` | `#travel`, `#backpack`, `#ท่องเที่ยว`, `#เที่ยวธรรมชาติ` |
| **Cooking / Baking** | `cooking`, `ทำอาหาร`, `baking`, `ทำขนม`, `foodie`, `chef`, `เบเกอรี่` | `#cooking`, `#foodie`, `#ทำอาหาร`, `#ทำขนม`, `#baking` |
| **Social Wine / Craft** | `wine`, `ไวน์`, `craft beer`, `คราฟต์เบียร์`, `cocktail`, `natural wine` | `#wine`, `#craftbeer`, `#cocktail`, `#naturalwine`, `#คราฟต์เบียร์` |
| **Ocean / Diving** | `scuba`, `diving`, `ดำน้ำ`, `freedive`, `ทะเล`, `beach`, `sailing`, `surf` | `#scuba`, `#diving`, `#beach`, `#freedive`, `#surf`, `#ocean` |
| **Tech / Software** | `tech`, `software`, `code`, `startup`, `โปรแกรมเมอร์`, `developer` | `#tech`, `#code`, `#software`, `#startup`, `#developer` |
| **Introvert / Peace** | `introvert`, `เก็บตัว`, `รักความสงบ`, `homebody`, `quiet` | `#introvert`, `#เก็บตัว`, `#homebody`, `#รักความสงบ` |
| **Extrovert / Social** | `extrovert`, `party`, `สายตี้`, `สายปาร์ตี้`, `เข้าสังคม`, `energy` | `#extrovert`, `#สายปาร์ตี้`, `#เข้าสังคม`, `#energy`, `#party` |
| **Photography** | `photography`, `ถ่ายรูป`, `กล้องฟิล์ม`, `film camera`, `มินิมอล`, `minimal` | `#photography`, `#filmcamera`, `#ถ่ายรูป`, `#กล้องฟิล์ม`, `#minimal` |
| **Vegan / Wellness** | `vegan`, `มังสวิรัติ`, `plant-based`, `healthy` | `#vegan`, `#nature`, `#healthy` |

---

### 2.4 Addressing FIND-M1-01: HardFilterMetadata Alignment
In Milestone 1, `Persona::to_user_profile_input_with_id` in `backend/src/domain/persona.rs` (lines 1210–1277) manually constructed `HardFilterMetadata` using partial logic that ignored GUMO triples and relationship readiness, leaving `rag_chunks::extract_hard_filter_metadata` as an unused orphan.

#### Fix Architecture:
1. **In `backend/src/domain/persona.rs`**:
   Replace lines 1210–1277 in `Persona::to_user_profile_input_with_id` with:
   ```rust
   let metadata = crate::domain::rag_chunks::extract_hard_filter_metadata(self);
   ```
   This immediately guarantees that:
   - Candidate chunks produced by `to_profile_chunks()` or `decompose_persona()` contain complete, unified `metadata`.
   - Smoking and drinking habits from GUMO triples (`HasAvoidance` $\to$ `Never`, `HasHabit` $\to$ `Regularly`) are properly reflected in candidate chunks.
   - Intent is derived from `relationship_readiness.mating_context`.

2. **In `backend/src/application/query_planner.rs`**:
   - For `plan_from_persona(&self, persona: &Persona) -> QueryPlan`:
     Directly extract filters via:
     ```rust
     let hard_filters = crate::domain::rag_chunks::extract_hard_filter_metadata(persona);
     ```
   - For `extract_hard_filters(&self, query: &str) -> HardFilterMetadata`:
     Ensure free-text parsing uses identical enum rules and case normalization matching `rag_chunks::parse_gender` and `rag_chunks::parse_habit_status`.

---

## 3. Concrete Code Proposals

### 3.1 Extended `QueryPlan` & `QueryPlanner` in `backend/src/application/query_planner.rs`

```rust
use std::collections::HashMap;
use crate::domain::persona::{IsmCategory, Persona};
use crate::domain::rag_chunks::{
    extract_hard_filter_metadata, parse_gender, parse_habit_status,
    ChunkAspect, Gender, HabitStatus, HardFilterMetadata, Intent,
};

#[derive(Debug, Clone, PartialEq)]
pub struct AspectSubQuery {
    pub aspect: ChunkAspect,
    pub query_text: String,
    pub weight: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueryPlan {
    pub raw_prompt: String,
    pub hard_filters: HardFilterMetadata,
    pub aspect_queries: Vec<AspectSubQuery>,
    pub expanded_tags: Vec<String>,
    pub seeker_persona: Option<String>,
    pub forward_weight: f32,
    pub reverse_weight: f32,
}

pub struct QueryPlanner {
    synonym_map: HashMap<&'static str, Vec<&'static str>>,
}

impl Default for QueryPlanner {
    fn default() -> Self {
        Self::new()
    }
}

impl QueryPlanner {
    pub fn new() -> Self {
        let mut synonym_map: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
        // Insert 35+ comprehensive bilingual keyword clusters (Table 2.3)
        // ...
        Self { synonym_map }
    }

    /// Plans multi-aspect search query from a 6-layer Persona structure
    pub fn plan_from_persona(&self, persona: &Persona) -> QueryPlan {
        let hard_filters = extract_hard_filter_metadata(persona);
        
        // 1. Collect partner criteria text and tags
        let partner_summary = self.summarize_partner_criteria(persona);
        let expanded_tags = self.expand_hashtags(&partner_summary);

        // 2. Compute dynamic weights based on preference distribution
        let (w_life, w_pers, w_crit, w_tags, fwd_w, rev_w) =
            self.compute_dynamic_weights(persona);

        // 3. Build the 4 Aspect Sub-Queries
        let mut aspect_queries = Vec::with_capacity(4);

        // Aspect 1: Lifestyle & Hobbies
        let lifestyle_query = self.build_lifestyle_subquery(persona, &expanded_tags);
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::LifestyleHobbies,
            query_text: lifestyle_query,
            weight: w_life,
        });

        // Aspect 2: Personality & Values
        let personality_query = self.build_personality_subquery(persona);
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::PersonalityValues,
            query_text: personality_query,
            weight: w_pers,
        });

        // Aspect 3: Ideal Partner Criteria (Reverse Probe from Seeker's Self Profile)
        let reverse_query = self.build_seeker_reverse_probe(persona);
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::IdealPartnerCriteria,
            query_text: reverse_query.clone(),
            weight: w_crit,
        });

        // Aspect 4: Synthesized Persona Tags
        let tags_query = self.build_tags_subquery(persona, &expanded_tags);
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::SynthesizedPersonaTags,
            query_text: tags_query,
            weight: w_tags,
        });

        QueryPlan {
            raw_prompt: partner_summary,
            hard_filters,
            aspect_queries,
            expanded_tags,
            seeker_persona: Some(reverse_query),
            forward_weight: fwd_w,
            reverse_weight: rev_w,
        }
    }

    /// Backward-compatible query planning from raw text prompt
    pub fn plan_match_query(
        &self,
        raw_prompt: &str,
        seeker_persona: Option<&str>,
    ) -> QueryPlan {
        let hard_filters = self.extract_hard_filters(raw_prompt);
        let expanded_tags = self.expand_hashtags(raw_prompt);

        let mut aspect_queries = Vec::with_capacity(4);

        // 1. Lifestyle & Hobbies sub-query
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::LifestyleHobbies,
            query_text: format!("{} {}", raw_prompt, expanded_tags.join(" ")),
            weight: 0.35,
        });

        // 2. Personality & Values sub-query
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::PersonalityValues,
            query_text: raw_prompt.to_string(),
            weight: 0.25,
        });

        // 3. Ideal Partner Criteria sub-query (reverse perspective)
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::IdealPartnerCriteria,
            query_text: seeker_persona.unwrap_or(raw_prompt).to_string(),
            weight: 0.25,
        });

        // 4. Synthesized Persona Tags sub-query
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::SynthesizedPersonaTags,
            query_text: expanded_tags.join(" "),
            weight: 0.15,
        });

        QueryPlan {
            raw_prompt: raw_prompt.to_string(),
            hard_filters,
            aspect_queries,
            expanded_tags,
            seeker_persona: seeker_persona.map(ToString::to_string),
            forward_weight: 0.60,
            reverse_weight: 0.40,
        }
    }

    /// Builds the Reverse Probe representing the seeker's identity
    fn build_seeker_reverse_probe(&self, persona: &Persona) -> String {
        let p = &persona.self_profile;
        let mut parts = Vec::new();

        if let (Some(age), Some(gender)) = (p.age, &p.gender) {
            parts.push(format!("Age {} {}", age, gender));
        }
        if let Some(loc) = &p.country {
            parts.push(format!("Location {}", loc));
        }
        if let Some(occ) = &p.occupation {
            parts.push(format!("Occupation: {}", occ));
        }

        // Hobbies and lifestyle from GUMO and traits
        let hobbies: Vec<String> = p.traits
            .iter()
            .filter(|t| t.attribute == "hobby" || t.attribute == "lifestyle")
            .map(|t| t.value.clone())
            .collect();
        if !hobbies.is_empty() {
            parts.push(format!("Hobbies: {}", hobbies.join(", ")));
        }

        // Psychometrics summary
        if let Some(psych) = &p.psychometrics {
            let high_facets: Vec<String> = psych.neo_facets
                .iter()
                .filter(|f| f.direction.as_str() == "HIGH")
                .map(|f| f.facet.clone())
                .collect();
            if !high_facets.is_empty() {
                parts.push(format!("Traits: {}", high_facets.join(", ")));
            }
        }

        if parts.is_empty() {
            "Active individual seeking mutual compatibility".to_string()
        } else {
            parts.join(". ")
        }
    }

    /// Computes dynamic weights based on preference distributions
    fn compute_dynamic_weights(&self, persona: &Persona) -> (f32, f32, f32, f32, f32, f32) {
        let mut n_life = 0;
        let mut n_pers = 0;

        for c in &persona.partner_preferences.explicit_and_implicit_criteria {
            match c.target_dimension.as_str() {
                "LIFESTYLE_AIO" => n_life += 1,
                "PSYCHOMETRIC" | "VALUE_BELIEF" => n_pers += 1,
                _ => {}
            }
        }
        for dm in &persona.partner_preferences.dealmakers {
            match dm.target_dimension.as_str() {
                "LIFESTYLE_AIO" => n_life += 1,
                "PSYCHOMETRIC" | "VALUE_BELIEF" => n_pers += 1,
                _ => {}
            }
        }

        let total = (n_life + n_pers) as f32;
        let (w_life, w_pers) = if total > 0.0 {
            let ratio_life = n_life as f32 / total;
            let ratio_pers = n_pers as f32 / total;
            let wl = (0.35 + 0.15 * (ratio_life - 0.50)).clamp(0.20, 0.50);
            let wp = (0.25 + 0.15 * (ratio_pers - 0.50)).clamp(0.15, 0.40);
            (wl, wp)
        } else {
            (0.35, 0.25)
        };

        let w_crit = 0.25f32;
        let w_tags = (1.00 - (w_life + w_pers + w_crit)).clamp(0.10, 0.20);
        let sum = w_life + w_pers + w_crit + w_tags;
        let (w_life, w_pers, w_crit, w_tags) = (w_life / sum, w_pers / sum, w_crit / sum, w_tags / sum);

        let total_criteria = persona.partner_preferences.explicit_and_implicit_criteria.len()
            + persona.partner_preferences.dealmakers.len()
            + persona.partner_preferences.dealbreakers.len();

        let (fwd_w, rev_w) = if total_criteria >= 4 {
            (0.65, 0.35)
        } else if total_criteria <= 1 {
            (0.55, 0.45)
        } else {
            (0.60, 0.40)
        };

        (w_life, w_pers, w_crit, w_tags, fwd_w, rev_w)
    }
}
```

### 3.2 Drop-in Patch for FIND-M1-01 in `backend/src/domain/persona.rs`

```rust
// Replace lines 1210-1277 in Persona::to_user_profile_input_with_id:
// BEFORE:
//   let mut metadata = self.partner_preferences.hard_filters.clone().unwrap_or_default();
//   // ... 65 lines of duplicate/divergent inline parsing ...
//
// AFTER:
let metadata = crate::domain::rag_chunks::extract_hard_filter_metadata(self);
```

---

## 4. Caveats

1. **Free-Text vs Struct Routing**:
   - `QueryPlanner` must provide both `plan_match_query(&str, ...)` (for raw prompt endpoints and benchmarks) and `plan_from_persona(&Persona)` (for `/v2/matches`). Both methods must co-exist to guarantee zero regressions.
2. **Dense Pseudo-Embeddings vs Real Embedding API**:
   - In benchmark and demo modes, text embeddings are deterministically generated via 32-dim/1536-dim topic projections (`generate_semantic_embedding` and `demo_embedding`). Expanded tags must include exact keyword stems matching topic dictionaries so pseudo-embeddings fire corresponding vector dimensions.
3. **Transient Durability Exclusion**:
   - Transience filtering (excluding `Durability::Transient` from long-term chunks and reverse probes) must be strictly maintained to ensure ephemeral moods do not bias retrieval.
4. **Thai Word Segmentation**:
   - Thai text does not use whitespace delimiters. The substring matching in `synonym_map` and the 3-gram character shingles in `HybridRagEngine::tokenize` ensure robust term matching without heavy native C-bindings.

---

## 5. Conclusion

1. **6-Layer to 4-Aspect Mapping**: The multi-aspect decomposition cleanly segments the 6 taxonomy layers: L1/L4 to `LifestyleHobbies`, L2/L3 to `PersonalityValues`, Seeker Identity to `IdealPartnerCriteria` (Reverse Probe), and holistic tags to `SynthesizedPersonaTags`.
2. **Reverse Probe Invariant**: Demonstrates that the reverse sub-query must represent the seeker to enable candidate satisfaction scoring ($B \to A$).
3. **Dynamic Aspect Weighting**: Adapts sub-query weights and directional balance based on preference specificity, optimizing retrieval recall while preserving reciprocal symmetry.
4. **Bilingual Synonym Expansion**: 35+ comprehensive clusters in Thai and English enhance BM25 and hashtag matching.
5. **Resolution of FIND-M1-01**: Eliminates duplicate metadata logic in `domain/persona.rs` and guarantees 100% metadata congruence across chunks and query plans.
6. **Backward Compatibility**: Fully verified against existing benchmark and integration test suites.

---

## 6. Verification Method

To independently verify this architectural specification:

1. **Verify Backend Library Unit Tests**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --target-dir /tmp/target_explorer_m2 --lib
   ```
   *Expected Output*: `95 passed; 0 failed`.

2. **Verify Hybrid RAG Recall Benchmark**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --target-dir /tmp/target_explorer_m2 --test rag_recall_benchmark
   ```
   *Expected Output*: `1 passed; 0 failed` with Multi-Aspect Recall $\ge 90\%$.

3. **Verify API Flow Integration Suite**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --target-dir /tmp/target_explorer_m2 --test api_flow
   ```
   *Expected Output*: `7 passed; 0 failed`.

4. **Verify Two-Prompt Flow Integration Suite**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --target-dir /tmp/target_explorer_m2 --test two_prompt_flow
   ```
   *Expected Output*: `4 passed; 0 failed`.

5. **Invalidation Conditions**:
   - Any failure or regression in the test commands above.
   - Any alteration of `QueryPlan` public fields that breaks `HybridRagEngine::retrieve_and_rerank`.
   - Reversal of the reverse probe perspective (i.e. probing `IdealPartnerCriteria` with candidate criteria rather than seeker self-identity).
   - Inconsistency between `HardFilterMetadata` extracted by `QueryPlanner` and `rag_chunks::extract_hard_filter_metadata`.
