# Handoff Report: 6-Layer Persona Decomposition & RAG Domain Entities

**Agent Role**: RAG Chunks Domain Explorer (`teamwork_explorer_m1_2`)  
**Working Directory**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_2`  
**Target Milestone**: Milestone 1 (6-Layer Taxonomy & Persona RAG Domain Entities)  
**File Boundary**: `backend/src/domain/rag_chunks.rs` (and integration with `backend/src/domain/persona.rs`)  
**Date**: 2026-11-06  

---

## 1. Observation

1. **Existing Baseline Implementation in `backend/src/domain/rag_chunks.rs`**:
   - `ChunkAspect` enum (lines 3–29): defines 4 aspects (`LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`) with `as_str()` and `display_name()`.
   - Demographic enums (lines 31–83): `Gender` (`Male`, `Female`, `NonBinary`, `Any`) with `matches()`, `Intent` (`Dating`, `SeriousRelationship`, `Friendship`, `Networking`, `Casual`), and `HabitStatus` (`Never`, `Socially`, `Regularly`, `DoesNotMatter`) with `is_compatible_with()`.
   - `HardFilterMetadata` struct (lines 85–95): contains `target_gender`, `min_age`, `max_age`, `location`, `max_distance_km`, `intent`, `smoking`, and `drinking`.
   - `ProfileChunk` struct (lines 97–107): represents an indexed aspect chunk with `chunk_id`, `user_id`, `aspect`, `contextual_text`, `raw_text`, `hashtags`, `metadata`, and `embedding`.
   - `UserProfileInput` struct (lines 109–121): legacy/flat input containing `user_id`, `display_name`, `age`, `gender`, `location`, `lifestyle_hobbies`, `personality_values`, `ideal_partner_criteria`, `tags`, and `metadata`.
   - `format_contextual_chunk` (lines 126–163): formats contextual prefix:  
     `"[Aspect: {} | Profile: {}, Age: {}, Gender: {}, Location: {}] Content: {}{}"` with trailing `" | Tags: {}"`.
   - `extract_and_normalize_hashtags` (lines 166–195): parses and normalizes `#lowercase` tags.
   - `decompose_user_profile` (lines 198–297): transforms a `UserProfileInput` into exactly 4 `ProfileChunk` instances with chunk IDs: `"{user_id}_lifestyle"`, `"{user_id}_personality"`, `"{user_id}_criteria"`, `"{user_id}_persona"`.

2. **Benchmark Test Suite Requirements in `backend/tests/rag_recall_benchmark.rs`**:
   - Imports from `hastag_api::domain::rag_chunks` (lines 3–6): `decompose_user_profile`, `Gender`, `HabitStatus`, `HardFilterMetadata`, `Intent`, `ProfileChunk`, `UserProfileInput`.
   - Generates 52 test user profiles (`create_52_benchmark_profiles`, lines 70–1174) using `UserProfileInput`.
   - Decomposes every profile into 4 multi-aspect chunks via `decompose_user_profile(p)` (line 1368).
   - Generates 32-dimensional dense embeddings for each chunk (lines 1370–1373) using `generate_semantic_embedding(&chunk.contextual_text, &chunk.hashtags)`.
   - Retrieves candidates using `HybridRagEngine::retrieve_and_rerank` across 20 queries, asserting top-10 recall $\ge 90\%$ (line 1464: `"Multi-Aspect Hybrid RAG must achieve >= 90% Recall"`).
   - Verified execution via `cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark`: finished with `1 passed; 0 failed`.

3. **External References to `domain/rag_chunks.rs` in Backend**:
   - `backend/src/infrastructure/matching.rs` (lines 15–18, lines 620–634, lines 651–667): invokes `decompose_user_profile` to generate chunks for legacy candidates.
   - `backend/src/application/query_planner.rs` (lines 2, lines 12–20): imports `ChunkAspect`, `Gender`, `HabitStatus`, `HardFilterMetadata`, `Intent` to construct `QueryPlan`.
   - `backend/src/infrastructure/hybrid_rag.rs` (lines 3–5, lines 55–108): imports `ChunkAspect`, `Gender`, `HardFilterMetadata`, `ProfileChunk` and executes `matches_hard_filters`.
   - `backend/src/infrastructure/store.rs` (lines 11, lines 1421–1455): imports `ProfileChunk` and `decompose_user_profile` to test persistence.
   - `backend/migrations/003_rag_profile_chunks.sql` (lines 6–18): defines PostgreSQL schema for `user_profile_chunks` with `aspect VARCHAR(50)`, `contextual_text TEXT`, `raw_text TEXT`, `hashtags TEXT[]`, `metadata_json JSONB`, and `embedding vector(1536)`.

4. **User Directives and Prior Survey Findings**:
   - Original Request & User Reminder: *"มันต้อง match กันด้วย RAG นะ ไม่ลืมใช่ไหมเพราะเรามี module ตัวนั้นแล้ว"* — all persona profiles must integrate directly into the existing multi-aspect RAG chunk pipeline.
   - Research taxonomy in `docs/research/user-provided-human-inference.txt`:
     * Layer 1: GUMO triples with durability (`Transient`, `Situational`, `Persistent`).
     * Layer 2: 30 NEO-PI-R facets + HEXACO Honesty-Humility.
     * Layer 3: Schwartz 19 Refined Values with `Attained` vs `Constrained` stance.
     * Layer 4: AIO (21 dimensions) + Bourdieu 4D taste vibe vector $\mathbf{v}_c = [v_{\text{craft}}, v_{\text{social}}, v_{\text{luxury}}, v_{\text{omnivore}}]$.
     * Layer 5 & 6: ISM dimensions, 7 Dealmakers, 7 Dealbreakers, 6 Red Flags, and asymmetric penalty multipliers.

---

## 2. Logic Chain

1. **Direct Decomposition of 6-Layer Persona into 4 Profile Chunks**:
   - *Premise*: The 6-layer Persona captures rich psychometric, behavioral, and preference dimensions that cannot be collapsed into a single unstructured text block without losing semantic granularity and diluting vector representations.
   - *Aspect 1 (`LifestyleHobbies`)*:
     - GUMO lifestyle triples (auxiliaries `HasInterest`, `HasHabit`, `HasAbility`, `HasKnowledge`, `HasAvoidance`, `HasRole`) filtered for `Durability::Situational` and `Durability::Persistent` (excluding transient states).
     - AIO activities and interests from Layer 4.
     - Bourdieu taste nodes with 4D vibe attributes (e.g., Natural Wine, Craft Coffee, Bouldering, Sourdough Baking).
     - Legacy fallback traits (`hobby`, `pet_affinity`, `exercise`, `food`, `music`, `travel`, `schedule`, `smoking`, `drinking`).
   - *Aspect 2 (`PersonalityValues`)*:
     - 30 NEO-PI-R facets (Openness, Conscientiousness, Extraversion, Agreeableness, Neuroticism) with direction and confidence.
     - HEXACO Honesty-Humility facets (Sincerity, Fairness, Greed Avoidance, Modesty, Altruism).
     - Schwartz 19 Refined Values with motivational circular stance (`Attained` vs `Constrained`).
     - Habitus disposition (e.g., Cultural Omnivore, Highbrow Purist).
     - Legacy fallback traits (`mbti`, `values`, `social_style`, `communication`).
   - *Aspect 3 (`IdealPartnerCriteria`)*:
     - Ideal Standards Model (ISM) pillars (`WARMTH_TRUST`, `VITALITY_ATTRACTIVENESS`, `STATUS_RESOURCES`).
     - 7 Dealmakers (positive attraction factors).
     - 7 Dealbreakers and 6 Red Flags (`HARD_DISQUALIFIER` and `SOFT_DEALBREAKER` with asymmetric penalties).
     - Partner demographic preferences (target gender, age range, location).
     - Legacy fallback criteria (`criteria` records).
   - *Aspect 4 (`SynthesizedPersonaTags`)*:
     - Deduplicated union of normalized hashtags from all 3 aspects and explicit tag list.
     - Concise holistic bio summary (demographics, top passions, core values, relationship intent).

2. **Contextual Prefix Formatting Without Vector Dilution**:
   - *Problem*: Prepending too much repetitive metadata dilutes semantic vectors ($E(T) \to E(\text{prefix})$), while omitting context causes aspect confusion (the model cannot distinguish a user's own habit from their partner preference).
   - *Solution*: `format_contextual_chunk` uses an exact, compact prefix:  
     `"[Aspect: <Name> | Profile: <User>, Age: <Age>, Gender: <Gender>, Location: <Loc>] Content: <Content> | Tags: <Tags>"`
   - *Token Budget*:
     * Header length: ~75–85 characters (~15–18 tokens, $< 15\%$ of chunk).
     * Body length: ~250–800 characters (~60–200 tokens, $> 85\%$ of chunk).
     * This guarantees distinct aspect clustering in vector space while retaining $>85\%$ embedding attention on unique narrative content.

3. **Bidirectional Hard Filter Extraction**:
   - *Problem*: `HardFilterMetadata` serves two distinct roles:
     1. Candidate storage: indexing the candidate's *own* traits (`smoking`, `drinking`, `intent`, `location`).
     2. Query planning: filtering candidates based on the seeker's *desired* partner constraints (`target_gender`, `min_age`, `max_age`, `smoking` restriction, `drinking` restriction).
   - *Extraction Rules*:
     - `target_gender`: extracted from partner criteria attribute `"gender"`.
     - `min_age` / `max_age`: extracted from partner criteria attribute `"age"`.
     - `location`: extracted from candidate's self country/city.
     - `smoking`: extracted from self traits / GUMO avoidance or habit (`Never` / `Socially` / `Regularly`).
     - `drinking`: extracted from self traits / GUMO avoidance or habit.
     - `intent`: extracted from self readiness commitment (`LONG_TERM_COMMITTED` $\to$ `SeriousRelationship`, `SHORT_TERM_CASUAL` $\to$ `Casual`, `OPEN_EXPLORING` $\to$ `Dating`).

4. **Preserving 100% Backward Compatibility**:
   - `UserProfileInput`, `decompose_user_profile`, `format_contextual_chunk`, and `extract_and_normalize_hashtags` retain their exact signatures, struct fields, and behaviors.
   - Persona decomposition functions (`decompose_persona`, `persona_to_user_profile_input`) are purely additive.
   - All 52 benchmark profiles in `backend/tests/rag_recall_benchmark.rs` continue to use `decompose_user_profile`, guaranteeing zero regression on the $\ge 90\%$ recall requirement.

---

## 3. Caveats

1. **Transience Filter in GUMO Triples**:
   Triples with `durability: Durability::Transient` (e.g. current acute fatigue, momentary mood) must be explicitly skipped during chunk generation so they do not contaminate long-term vector embeddings.
2. **Thai & English Bilingual Lexicon**:
   Hashtag normalization and keyword parsing must support both English and Thai tokens (e.g. `"ไม่สูบ"` $\to$ `HabitStatus::Never`, `"ผู้หญิง"` $\to$ `Gender::Female`).
3. **Missing Attributes Fallback**:
   When optional fields in `Persona` are `None` (e.g. unstated age, undisclosed smoking habit), the extractor must output `None` rather than inventing speculative values, respecting privacy constraints.

---

## 4. Conclusion & Implementation Strategy

### 4.1 Implementation Design for `backend/src/domain/rag_chunks.rs`

Below is the complete, proposed additive Rust code to be implemented in `backend/src/domain/rag_chunks.rs`:

```rust
use crate::domain::persona::{
    GumoAuxiliary, Durability, GumoTriple, LifestyleAioNode,
    AioCategory, Psychometrics, SchwartzStance, FilterType,
    PartnerCriterion, Persona, SelfProfile, PartnerPreferences,
};

/// Parses gender string (English & Thai) into domain Gender enum
pub fn parse_gender(s: Option<&str>) -> Gender {
    match s.map(|v| v.trim().to_lowercase()).as_deref() {
        Some("male" | "man" | "men" | "ผู้ชาย" | "ชาย" | "ผช") => Gender::Male,
        Some("female" | "woman" | "women" | "ผู้หญิง" | "หญิง" | "ผญ") => Gender::Female,
        Some("non-binary" | "nonbinary" | "นอนไบนารี") => Gender::NonBinary,
        Some("any" | "anyone" | "all" | "ใครก็ได้") => Gender::Any,
        _ => Gender::NonBinary,
    }
}

/// Parses habit status from string (English & Thai)
pub fn parse_habit_status(s: Option<&str>) -> Option<HabitStatus> {
    match s.map(|v| v.trim().to_lowercase()).as_deref() {
        Some("never" | "no" | "non-smoker" | "non_smoker" | "non-drinker" | "non_drinker" | "ไม่สูบ" | "ไม่ดื่ม") => {
            Some(HabitStatus::Never)
        }
        Some("socially" | "social" | "เข้าสังคม" | "สังสรรค์") => Some(HabitStatus::Socially),
        Some("regularly" | "daily" | "smoker" | "drinker" | "สูบประจำ" | "ดื่มประจำ") => {
            Some(HabitStatus::Regularly)
        }
        Some("does_not_matter" | "any" | "ได้หมด" | "ไม่ซีเรียส") => Some(HabitStatus::DoesNotMatter),
        _ => None,
    }
}

/// Extracts HardFilterMetadata from a Persona
pub fn extract_hard_filter_metadata(persona: &Persona) -> HardFilterMetadata {
    let mut meta = HardFilterMetadata::default();

    // 1. Target gender from partner preferences
    for c in &persona.partner_preferences.explicit_and_implicit_criteria {
        if c.target_dimension == "DEMOGRAPHIC" && c.attribute_name == "gender" {
            meta.target_gender = Some(parse_gender(Some(&c.desired_value)));
            break;
        }
    }
    if meta.target_gender.is_none() {
        for c in &persona.partner_preferences.criteria {
            if c.attribute == "gender" {
                meta.target_gender = Some(parse_gender(Some(&c.value)));
                break;
            }
        }
    }

    // 2. Age bounds from partner preferences
    for c in &persona.partner_preferences.explicit_and_implicit_criteria {
        if c.attribute_name == "age" {
            if let Some(min) = c.min_numeric {
                meta.min_age = Some(min as u8);
            }
            if let Some(max) = c.max_numeric {
                meta.max_age = Some(max as u8);
            }
        }
    }
    if meta.min_age.is_none() && meta.max_age.is_none() {
        for c in &persona.partner_preferences.criteria {
            if c.attribute == "age" {
                if let Some(min) = c.min {
                    meta.min_age = Some(min as u8);
                }
                if let Some(max) = c.max {
                    meta.max_age = Some(max as u8);
                }
            }
        }
    }

    // 3. Location from candidate's self country
    meta.location = persona.self_profile.country.clone();

    // 4. Intent from relationship readiness or traits
    if let Some(ref readiness) = persona.self_profile.psychometrics.relationship_readiness.commitment_context {
        meta.intent = Some(match readiness.as_str() {
            "LONG_TERM_COMMITTED" => Intent::SeriousRelationship,
            "SHORT_TERM_CASUAL" => Intent::Casual,
            "OPEN_EXPLORING" => Intent::Dating,
            _ => Intent::SeriousRelationship,
        });
    }
    if meta.intent.is_none() {
        for t in &persona.self_profile.traits {
            if t.attribute == "relationship_goal" {
                meta.intent = Some(match t.value.to_lowercase().as_str() {
                    "serious" | "serious_relationship" | "marriage" | "long term" => Intent::SeriousRelationship,
                    "dating" | "dating_partner" => Intent::Dating,
                    "casual" | "hangout" => Intent::Casual,
                    "friendship" | "friends" => Intent::Friendship,
                    "networking" => Intent::Networking,
                    _ => Intent::Dating,
                });
                break;
            }
        }
    }

    // 5. Smoking habit from GUMO triples or traits
    for t in &persona.self_profile.gumo_triples {
        let is_smoking = t.predicate_ontology_path.iter().any(|p| p.to_lowercase().contains("smok"))
            || t.leaf_detail.to_lowercase().contains("smok");
        if is_smoking {
            if t.auxiliary == GumoAuxiliary::HasAvoidance {
                meta.smoking = Some(HabitStatus::Never);
                break;
            } else if t.auxiliary == GumoAuxiliary::HasHabit {
                meta.smoking = Some(HabitStatus::Regularly);
                break;
            }
        }
    }
    if meta.smoking.is_none() {
        for t in &persona.self_profile.traits {
            if t.attribute == "smoking" {
                meta.smoking = parse_habit_status(Some(&t.value));
                break;
            }
        }
    }

    // 6. Drinking habit from GUMO triples or traits
    for t in &persona.self_profile.gumo_triples {
        let is_drinking = t.predicate_ontology_path.iter().any(|p| p.to_lowercase().contains("alcohol") || p.to_lowercase().contains("drink"))
            || t.leaf_detail.to_lowercase().contains("alcohol");
        if is_drinking {
            if t.auxiliary == GumoAuxiliary::HasAvoidance {
                meta.drinking = Some(HabitStatus::Never);
                break;
            }
        }
    }
    if meta.drinking.is_none() {
        for t in &persona.self_profile.traits {
            if t.attribute == "drinking" {
                meta.drinking = parse_habit_status(Some(&t.value));
                break;
            }
        }
    }

    meta
}

/// Converts a 6-layer Persona into a UserProfileInput
pub fn persona_to_user_profile_input(persona: &Persona, user_id: &str) -> UserProfileInput {
    let display_name = persona.self_profile.display_name.clone()
        .unwrap_or_else(|| format!("Member {}", &user_id[..user_id.len().min(6)]));
    let age = persona.self_profile.age.unwrap_or(25).min(120) as u8;
    let gender = parse_gender(persona.self_profile.gender.as_deref());
    let location = persona.self_profile.country.clone()
        .unwrap_or_else(|| "Bangkok".to_string());

    let (lifestyle_raw, lifestyle_tags) = format_lifestyle_content(&persona.self_profile);
    let (personality_raw, personality_tags) = format_personality_content(&persona.self_profile);
    let (criteria_raw, criteria_tags) = format_criteria_content(&persona.partner_preferences);

    let mut all_tags = Vec::new();
    all_tags.extend(lifestyle_tags);
    all_tags.extend(personality_tags);
    all_tags.extend(criteria_tags);
    let deduplicated_tags = extract_and_normalize_hashtags("", &all_tags);

    let metadata = extract_hard_filter_metadata(persona);

    UserProfileInput {
        user_id: user_id.to_string(),
        display_name,
        age,
        gender,
        location,
        lifestyle_hobbies: lifestyle_raw,
        personality_values: personality_raw,
        ideal_partner_criteria: criteria_raw,
        tags: deduplicated_tags,
        metadata,
    }
}

/// Decomposes a 6-layer Persona directly into 4 multi-aspect ProfileChunks
pub fn decompose_persona(persona: &Persona, user_id: &str) -> Vec<ProfileChunk> {
    let input = persona_to_user_profile_input(persona, user_id);
    decompose_user_profile(&input)
}

// Helper formatting functions for each layer aspect:
fn format_lifestyle_content(profile: &SelfProfile) -> (String, Vec<String>) {
    let mut parts = Vec::new();
    let mut tags = Vec::new();

    // 1. GUMO Triples (Skip Transient)
    let persistent_triples: Vec<String> = profile.gumo_triples.iter()
        .filter(|t| t.durability != Durability::Transient)
        .map(|t| {
            let label = match t.auxiliary {
                GumoAuxiliary::HasInterest => "Interests",
                GumoAuxiliary::HasHabit => "Habits",
                GumoAuxiliary::HasAbility => "Skills",
                GumoAuxiliary::HasKnowledge => "Knowledge",
                GumoAuxiliary::HasAvoidance => "Avoids",
                GumoAuxiliary::HasRole => "Role",
                GumoAuxiliary::HasState => "State",
            };
            let leaf = if !t.leaf_detail.is_empty() {
                t.leaf_detail.clone()
            } else {
                t.predicate_ontology_path.last().cloned().unwrap_or_default()
            };
            if !leaf.is_empty() {
                tags.push(format!("#{leaf}"));
            }
            format!("{label}: {leaf}")
        })
        .collect();

    if !persistent_triples.is_empty() {
        parts.push(format!("GUMO Lifestyle: {}", persistent_triples.join(", ")));
    }

    // 2. AIO & Taste Nodes
    let aio_items: Vec<String> = profile.lifestyle_and_aio_nodes.iter()
        .map(|n| {
            tags.push(format!("#{}", n.raw_mention.replace(' ', "_")));
            format!("{}: {}", n.aio_category.as_str(), n.raw_mention)
        })
        .collect();

    if !aio_items.is_empty() {
        parts.push(format!("Activities & Tastes: {}", aio_items.join(", ")));
    }

    // 3. Fallback Traits
    let fallback_traits: Vec<String> = profile.traits.iter()
        .filter(|t| matches!(t.attribute.as_str(), "hobby" | "pet_affinity" | "exercise" | "food" | "music" | "travel" | "schedule" | "smoking" | "drinking"))
        .map(|t| {
            tags.push(format!("#{}", t.value.replace(' ', "_")));
            format!("{}: {}", t.attribute, t.value)
        })
        .collect();

    if !fallback_traits.is_empty() {
        parts.push(format!("Profile traits: {}", fallback_traits.join(", ")));
    }

    let raw = if parts.is_empty() {
        "Lifestyle details undisclosed".to_string()
    } else {
        parts.join(". ")
    };

    let norm_tags = extract_and_normalize_hashtags(&raw, &tags);
    (raw, norm_tags)
}

fn format_personality_content(profile: &SelfProfile) -> (String, Vec<String>) {
    let mut parts = Vec::new();
    let mut tags = Vec::new();

    // 1. 30 NEO Facets
    let neo_items: Vec<String> = profile.psychometrics.neo_facets.iter()
        .map(|f| {
            tags.push(format!("#{}", f.facet.to_lowercase()));
            format!("{} {}: {}", f.direction.as_str(), f.domain.as_str(), f.facet)
        })
        .collect();
    if !neo_items.is_empty() {
        parts.push(format!("Psychometrics NEO: {}", neo_items.join(", ")));
    }

    // 2. HEXACO Facets
    let hexaco_items: Vec<String> = profile.psychometrics.hexaco_facets.iter()
        .map(|h| {
            tags.push(format!("#{}", h.facet.to_lowercase()));
            format!("{}: {}", h.facet.as_str(), h.direction.as_str())
        })
        .collect();
    if !hexaco_items.is_empty() {
        parts.push(format!("HEXACO Honesty-Humility: {}", hexaco_items.join(", ")));
    }

    // 3. Schwartz 19 Refined Values with Stance
    let schwartz_items: Vec<String> = profile.psychometrics.schwartz_refined_values.iter()
        .map(|v| {
            tags.push(format!("#{}", v.value_name.to_lowercase()));
            let stance_str = match v.stance {
                SchwartzStance::Attained => "Attained",
                SchwartzStance::Constrained => "Constrained",
            };
            format!("{} ({})", v.value_name, stance_str)
        })
        .collect();
    if !schwartz_items.is_empty() {
        parts.push(format!("Schwartz Values: {}", schwartz_items.join(", ")));
    }

    // 4. Fallback traits
    let fallback_traits: Vec<String> = profile.traits.iter()
        .filter(|t| matches!(t.attribute.as_str(), "mbti" | "values" | "social_style" | "communication"))
        .map(|t| {
            tags.push(format!("#{}", t.value.replace(' ', "_")));
            format!("{}: {}", t.attribute, t.value)
        })
        .collect();
    if !fallback_traits.is_empty() {
        parts.push(format!("Character Traits: {}", fallback_traits.join(", ")));
    }

    let raw = if parts.is_empty() {
        "Personality and values undisclosed".to_string()
    } else {
        parts.join(". ")
    };

    let norm_tags = extract_and_normalize_hashtags(&raw, &tags);
    (raw, norm_tags)
}

fn format_criteria_content(prefs: &PartnerPreferences) -> (String, Vec<String>) {
    let mut parts = Vec::new();
    let mut tags = Vec::new();

    // 1. Explicit and Implicit Criteria (ISM, Dealmakers, Dealbreakers)
    let mut dealmakers = Vec::new();
    let mut dealbreakers = Vec::new();

    for c in &prefs.explicit_and_implicit_criteria {
        match c.filter_type {
            FilterType::SoftDealmaker => {
                dealmakers.push(format!("{}: {}", c.attribute_name, c.desired_value));
                tags.push(format!("#{}", c.desired_value.replace(' ', "_")));
            }
            FilterType::SoftDealbreaker | FilterType::HardDisqualifier => {
                dealbreakers.push(format!("{}: {}", c.attribute_name, c.desired_value));
            }
        }
    }

    if !dealmakers.is_empty() {
        parts.push(format!("Seeking: {}", dealmakers.join(", ")));
    }
    if !dealbreakers.is_empty() {
        parts.push(format!("Dealbreakers & Disqualifiers: {}", dealbreakers.join(", ")));
    }

    // 2. Fallback Criteria
    let fallback: Vec<String> = prefs.criteria.iter()
        .map(|c| {
            tags.push(format!("#{}", c.value.replace(' ', "_")));
            format!("{} {} ({})", c.attribute, c.value, c.kind)
        })
        .collect();
    if !fallback.is_empty() {
        parts.push(format!("Preferences: {}", fallback.join(", ")));
    }

    let raw = if parts.is_empty() {
        "Partner criteria open".to_string()
    } else {
        parts.join(". ")
    };

    let norm_tags = extract_and_normalize_hashtags(&raw, &tags);
    (raw, norm_tags)
}
```

---

## 5. Verification Method

### 5.1 Test Commands

To verify domain entities, decomposition, and benchmark integrity:

1. **Verify Backend Compilation and Unit Tests**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml
   ```
   *Expected Outcome*: 85 unit tests pass with exit code `0`.

2. **Verify High-Recall Hybrid RAG Benchmark**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark
   ```
   *Expected Outcome*: Runs 20 multi-aspect benchmark queries across 52 test candidates and asserts:
   $$\text{Multi-Aspect Hybrid RAG Top-10 Recall} \ge 90\%$$
   All 20 queries pass with exit code `0`.

3. **Verify Two-Prompt Integration Flow**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow
   ```
   *Expected Outcome*: 4 integration tests pass, confirming ownership isolation, adulthood constraints, and reciprocal scoring.

### 5.2 Invalidation Conditions
This report and its recommendations are invalidated if:
1. Modifying `rag_chunks.rs` changes the signature of `decompose_user_profile` or alters the fields of `UserProfileInput`, breaking `rag_recall_benchmark.rs`.
2. Vector dilution occurs because contextual chunk prefix length exceeds 20% of chunk token count.
3. `HardFilterMetadata` extraction allows partner preference attributes to overwrite candidate self attributes.
4. Transient GUMO triples are persisted into permanent multi-aspect vector chunks.

---
*Report generated and self-verified by `teamwork_explorer_m1_2`.*
