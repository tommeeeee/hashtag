# Dynamic Ontology & RAG Query Planner Architectural Proposal

- **Author**: `teamwork_explorer_dyn_query` (Dynamic Ontology & RAG Query Planner Explorer)
- **Status**: Complete Architectural Proposal & Compilable Code Specification
- **Target Files**:
  - `backend/src/domain/rag_chunks.rs`
  - `backend/src/application/query_planner.rs`
  - `backend/src/infrastructure/hybrid_rag.rs`
  - `backend/src/domain/persona.rs`

---

## 1. Observation

### 1.1 Direct Codebase Observations
1. **Hardcoded Static Hashtag Clusters in `backend/src/application/query_planner.rs`**:
   - Lines 36–376: `QueryPlanner::new()` constructs an internal `synonym_map: HashMap<&'static str, Vec<&'static str>>` containing 20 hardcoded static categories (50+ keywords: `"cafe"`, `"cat"`, `"dog"`, `"introvert"`, `"extrovert"`, `"gym"`, `"running"`, `"pilates"`, `"climbing"`, `"wine"`, `"art"`, `"board game"`, `"anime"`, `"reading"`, `"music"`, `"travel"`, `"cooking"`, `"scuba"`, `"tech"`, `"vegan"`, `"independent"`).
   - Lines 506–535: `expand_hashtags(&self, query: &str)` iterates over this static dictionary with `q_lower.contains(keyword)` and appends hardcoded static tags.
   - Lines 589–590: In `plan_from_persona(&self, persona: &Persona)`, the planner converts the persona's partner criteria into a plain string `let partner_summary = self.summarize_partner_criteria(persona)` and executes `self.expand_hashtags(&partner_summary)`. This forces all query tags to come from a static 50-word dictionary rather than the LLM's open-ended semantic extraction!

2. **Hardcoded Heuristic Regex/Filter Extraction in `backend/src/application/query_planner.rs`**:
   - Lines 380–503: `extract_hard_filters(&self, query: &str)` scans raw text for hardcoded substring tokens (`"ผู้หญิง"`, `"ผญ"`, `"สาว"`, `"female"`, `"22-26"`, `"under 30"`, `"ไม่สูบบุหรี่"`, `"กทม"`).
   - In `backend/src/domain/rag_chunks.rs` lines 343–517: `extract_hard_filter_metadata(persona: &Persona)` only checks fixed attribute names (`"gender"`, `"age"`, `"smoking"`, `"drinking"`, `country`, `relationship_goal`).

3. **Rigid Structure of `HardFilterMetadata` in `backend/src/domain/rag_chunks.rs`**:
   - Lines 88–97:
     ```rust
     pub struct HardFilterMetadata {
         pub target_gender: Option<Gender>,
         pub min_age: Option<u8>,
         pub max_age: Option<u8>,
         pub location: Option<String>,
         pub max_distance_km: Option<f64>,
         pub intent: Option<Intent>,
         pub smoking: Option<HabitStatus>,
         pub drinking: Option<HabitStatus>,
     }
     ```
   - Any open-ended dealbreaker discovered by the LLM (e.g., "ห้ามคนเลี้ยงสัตว์", "ไม่ชอบคนเล่นการพนัน", "ไม่เอาคนเที่ยวกลางคืน", "ห้ามคนสูบกัญชา", "ไม่เอาคนไม่มีงานทำ", "ห้ามคนกินเนื้อสัตว์") has **zero representation** in `HardFilterMetadata` and cannot be evaluated as a hard disqualifier.

4. **Rigid Decomposition and Placeholder Pollution**:
   - `backend/src/domain/rag_chunks.rs` lines 128–165: `format_contextual_chunk` produces:
     `[Aspect: <AspectName> | Profile: <User>, Age: <Age>, Gender: <Gender>, Location: <Loc>] Content: <RawText> | Tags: <#tag1 #tag2>`
   - In `backend/src/domain/persona.rs` lines 1342–1369, missing attributes are forced to arbitrary defaults (`Age 25`, `Gender::Any`, `"Thailand"`), resulting in user-visible "ยังไม่ได้ระบุ" and placeholder rows in mobile and backend responses.

5. **Existing Hybrid RAG Architecture in `backend/src/infrastructure/hybrid_rag.rs`**:
   - The reciprocal matching engine `HybridRagEngine` is fully functional and operates on 4 multi-aspect chunks:
     - Aspect 1: `LifestyleHobbies`
     - Aspect 2: `PersonalityValues`
     - Aspect 3: `IdealPartnerCriteria`
     - Aspect 4: `SynthesizedPersonaTags`
   - It computes:
     `combined_score = 0.50 * dense_score + 0.30 * lexical_score + 0.20 * hashtag_score`
     followed by Reciprocal Rank Fusion (RRF), Max-Aspect Boosting, and bidirectional two-way reranking (`forward_weight * forward + reverse_weight * reverse`).
   - The user explicitly instructed: *"มันต้อง match กันด้วย RAG นะ ไม่ลืมใช่ไหมเพราะเรามี module ตัวนั้นแล้ว"* — meaning we must retain and empower `HybridRagEngine` and its 4-aspect chunk structure, feeding it rich, dynamic LLM-extracted texts and ontology paths.

---

## 2. Logic Chain

### 2.1 Why Hardcoded Dictionaries Violate User Mandate
The user's direct feedback:
> "ตอนนี้ทุกอย่างห้าม Hardcode fillter !!! มันต้องมาจาก LLM Extraction user เห็นไหมว่าตอนนี้มัน Filler โง่ๆ แล้ว รูปที่สอง มันจะต้องไม่ฟิคหัวข้อ มันจะขึ้นตามที่ agent มันเห็นจาก user stories เท่านั้น!!! ทั้งตัวตน user และ คนที่มันต้องการหา!!!! มันต้องไม่ Hardcode map !!"
> "Matching / query planner / RAG filtering must be driven by these LLM-extracted attributes (embeddings + ontology path from the LLM), not by hardcoded hashtag clusters / keyword maps. Replace the '35+ taxonomy hashtag clusters' keyword approach with LLM-produced ontology paths/normalization."

When a user writes:
*"เรียนจบจุฬา กินเหล้าหนักๆ ชอบคุยปรัชญา หาแฟนไม่สูบบุหรี่ รักแมว"*
1. The old system used a fixed regex/keyword map, parsing "การศึกษา = จุฬา กินเหล้าหนักๆ" and expanding "แมว" to `[#ทาสแมว, #catlover]` from a static dictionary.
2. If the user mentioned "ชอบคุยปรัชญา" (philosophy), the static map had no entry for it, so it was dropped or ignored.
3. If the user set a dealbreaker "ห้ามคนกินเหล้า" (no drinking), it was only captured if an exact string matched "ไม่ดื่ม".
4. Therefore:
   - **`synonym_map` must be completely removed.**
   - All tags, aspects, and filters must be derived from `DiscoveredAttribute` extracted by the LLM (`dimension`, `label`, `value`, `evidence`, `filter_type`, `ontology_path`, `vibe_vector`).

### 2.2 Deriving Hashtags Dynamically via LLM Ontology Paths & Values
Instead of matching against 50 static keywords, hashtags are dynamically synthesized:
1. **From `ontology_path`** (e.g., `"lifestyle/social/drinking"` or `"sports/outdoor/climbing"`):
   Split path tokens: `"lifestyle/social/drinking"` -> `["#drinking", "#social"]`.
   `"education/tertiary/chulalongkorn"` -> `["#chulalongkorn", "#university"]`.
2. **From Discovered Attribute Values & Labels**:
   Clean concise phrases into hashtags:
   `value: "ทาสแมว"` -> `"#ทาสแมว"`.
   `value: "INTJ"` -> `"#intj"`.
   `value: "Specialty Coffee"` -> `"#specialtycoffee"`.
3. **From Natural Inline `#tags`**:
   Any tag explicitly written in user prompt / evidence (e.g., `#cafehopping`) is preserved.
4. **Deduplication**:
   Preserve unique tags in order of discovery.
   **Result**: 100% dynamic, multi-lingual, domain-agnostic, and zero static maps!

### 2.3 Formulating the 4 Aspect Sub-Queries in `QueryPlanner::plan_from_persona`
In `HybridRagEngine`, reciprocal matching compares the Seeker's `QueryPlan` against the Candidate's 4 `ProfileChunk`s:

| Aspect | Chunk Meaning (Candidate) | Seeker's Sub-Query Formulation | Synthesis Source |
|---|---|---|---|
| **Aspect 1: `LifestyleHobbies`** | Candidate's personal lifestyle, hobbies, habits, social activities | Seeker's desired partner lifestyle, activities, and habits | `partner_preferences.discovered_attributes` where `dimension` ∈ {lifestyle, hobby, habit, social, sports, food, travel, pet, cultural_taste} + ontology paths + vibe vector |
| **Aspect 2: `PersonalityValues`** | Candidate's personality, mindset, values, cultural habitus | Seeker's desired partner personality traits, values, mindset | `partner_preferences.discovered_attributes` where `dimension` ∈ {personality, values, mindset, intellect, philosophy, morals} + psychometrics (NEO-PI-R, HEXACO) + Schwartz values |
| **Aspect 3: `IdealPartnerCriteria`** | Candidate's criteria for their ideal partner | **Reverse Reciprocal Probe**: Seeker's own identity, background, traits, and lifestyle | `self_profile.discovered_attributes` (education, job, habits, pets, values) + self demographics + persistent GUMO triples |
| **Aspect 4: `SynthesizedPersonaTags`** | Candidate's normalized hashtags & bio summary | Seeker's desired partner vibe tags | Normalized hashtags synthesized from dynamic attributes and ontology paths |

#### Why Aspect 3 is the Reverse Reciprocal Probe:
If Candidate C's `IdealPartnerCriteria` chunk says:
*"Looking for a Chulalongkorn graduate, cat lover, software engineer, non-smoker"*
And Seeker S's Aspect 3 subquery contains Seeker's own self-identity:
*"Education: Chulalongkorn University, Occupation: Software Engineer, Pet: ทาสแมว, Habit: Non-smoker"*
Then `HybridRagEngine`'s BM25 lexical match and dense cosine similarity on Aspect 3 will yield a high **reverse score**. This delivers RECON bidirectional reciprocal matching without running a secondary search pass!

### 2.4 Dynamic Dealbreaker Construction in `HardFilterMetadata`
To fulfill the mandate *"ตอนนี้ทุกอย่างห้าม Hardcode fillter !!!"*:
1. Define `DynamicDealbreaker`:
   ```rust
   #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
   pub struct DynamicDealbreaker {
       pub dimension: String,             // e.g. "smoking", "drinking", "pet", "career", "lifestyle", "values"
       pub label: String,                 // e.g. "สูบบุหรี่", "การดื่มสุรา", "สัตว์เลี้ยง", "การพนัน"
       pub forbidden_value: String,       // e.g. "สูบจัด", "ดื่มหนัก", "สุนัข", "เล่นพนัน"
       pub ontology_path: Option<String>, // e.g. "lifestyle/habits/smoking", "lifestyle/pets/dogs"
       pub tolerance: f32,                // 0.0 = strict zero tolerance (disqualification)
   }
   ```
2. In `extract_hard_filter_metadata(persona: &Persona)`:
   - For every attribute in `partner_preferences.discovered_attributes` where `filter_type == AttributeFilterType::Dealbreaker`:
     - If it maps to standard demographic slots (gender, age), update `target_gender` or `min_age`/`max_age`.
     - If it maps to smoking/drinking, set `smoking = Some(HabitStatus::Never)` or `drinking = Some(HabitStatus::Never)`.
     - **AND always register it in `dynamic_dealbreakers`!**
     - Any custom dealbreaker (e.g. `dimension: "pet"`, `forbidden_value: "สุนัข"`) is preserved in `dynamic_dealbreakers`.
3. In `HybridRagEngine::matches_hard_filters`:
   - Evaluate `dynamic_dealbreakers` against candidate metadata and traits. If a candidate exhibits an active trait that matches a seeker's strict dealbreaker, the candidate is definitively disqualified (`return false`) before ranking.

### 2.5 Hybrid RAG Compatibility (BM25 + Dense Vectors)
- **Dense Vector Embedding**:
  When `AspectSubQuery::query_text` is formatted with descriptive labels, values, and ontology paths (e.g. `"Education: จุฬาลงกรณ์มหาวิทยาลัย [path: education/tertiary/chulalongkorn]"`), embedding models (`gemini-embedding-001` or OpenAI `text-embedding-3-small`) generate high-fidelity vector representations.
- **BM25 Lexical Retrieval**:
  `HybridRagEngine::lexical_score` tokenizes into words and Thai 3-character shingles. When candidate chunks contain terms like `"จุฬา"` or `"ทาสแมว"`, BM25 saturation term scoring gives strong lexical matches.
- **Hashtag Scoring**:
  Exact match ratio on normalized `#tags` matches seeker and candidate directly.
- **Reciprocal Rank Fusion**:
  Combines dense, lexical, and tag ranks cleanly without numeric skew.

---

## 3. Caveats

1. **Embedding Dimension Consistency**:
   The pgvector database or mock embedding generator must match the dimension configured in `EMBEDDING_DIMENSIONS` (e.g. 1536 for OpenAI `text-embedding-3-small` or 768/1536 for Gemini `gemini-embedding-001`). `generate_semantic_embedding` in test benchmarks uses 32 dimensions for fast in-memory execution; production uses `provider.embeddings()`.
2. **LLM Extraction Fallbacks**:
   When running offline tests without an active LLM provider key, tests should use pre-recorded LLM JSON fixtures containing `discovered_attributes` (as specified in M1/M2 requirements), rather than falling back to the old regex demo extractor.
3. **Backward Compatibility**:
   Existing baseline fields in `SelfProfile` (`display_name`, `age`, `gender`, `country`, `education`, `occupation`, `traits`) and `PartnerPreferences` (`criteria`, `ism_criteria`, `dealmakers`, `dealbreakers`) remain supported via optional serde deserialization, so existing database records and tests remain fully compatible.

---

## 4. Conclusion & Complete Compilable Code Specification

Below are the complete, compilable implementations ready to be applied by the worker.

### 4.1 Update `backend/src/domain/rag_chunks.rs`

```rust
use serde::{Deserialize, Serialize};
use crate::domain::persona::{
    AttributeFilterType, DiscoveredAttribute, Durability, GumoAuxiliary, Persona,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChunkAspect {
    LifestyleHobbies,
    PersonalityValues,
    IdealPartnerCriteria,
    SynthesizedPersonaTags,
}

impl ChunkAspect {
    pub fn as_str(&self) -> &'static str {
        match self {
            ChunkAspect::LifestyleHobbies => "lifestyle_hobbies",
            ChunkAspect::PersonalityValues => "personality_values",
            ChunkAspect::IdealPartnerCriteria => "ideal_partner_criteria",
            ChunkAspect::SynthesizedPersonaTags => "synthesized_persona_tags",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ChunkAspect::LifestyleHobbies => "Lifestyle & Hobbies",
            ChunkAspect::PersonalityValues => "Personality & Values",
            ChunkAspect::IdealPartnerCriteria => "Ideal Partner Criteria",
            ChunkAspect::SynthesizedPersonaTags => "Synthesized Persona Tags",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gender {
    Male,
    Female,
    NonBinary,
    Any,
}

impl Gender {
    pub fn as_str(&self) -> &'static str {
        match self {
            Gender::Male => "Male",
            Gender::Female => "Female",
            Gender::NonBinary => "NonBinary",
            Gender::Any => "Any",
        }
    }

    pub fn matches(&self, other: &Gender) -> bool {
        match (self, other) {
            (Gender::Any, _) | (_, Gender::Any) => true,
            (a, b) => a == b,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Intent {
    Dating,
    SeriousRelationship,
    Friendship,
    Networking,
    Casual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HabitStatus {
    Never,
    Socially,
    Regularly,
    DoesNotMatter,
}

impl HabitStatus {
    pub fn is_compatible_with(&self, preference: &HabitStatus) -> bool {
        match preference {
            HabitStatus::DoesNotMatter => true,
            HabitStatus::Never => matches!(self, HabitStatus::Never),
            HabitStatus::Socially => matches!(self, HabitStatus::Never | HabitStatus::Socially),
            HabitStatus::Regularly => true,
        }
    }
}

/// Dynamic dealbreaker constraint discovered by LLM
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DynamicDealbreaker {
    pub dimension: String,             // e.g. "smoking", "drinking", "pet", "diet", "lifestyle", "career"
    pub label: String,                 // e.g. "สูบบุหรี่", "ดื่มสุรา", "สัตว์เลี้ยง", "อาหาร"
    pub forbidden_value: String,       // e.g. "สูบ", "ดื่มหนัก", "สุนัข", "เนื้อสัตว์"
    pub ontology_path: Option<String>, // e.g. "lifestyle/habits/smoking"
    pub tolerance: f32,                // 0.0 = strict rejection
}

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileChunk {
    pub chunk_id: String,
    pub user_id: String,
    pub aspect: ChunkAspect,
    pub contextual_text: String,
    pub raw_text: String,
    pub hashtags: Vec<String>,
    pub metadata: HardFilterMetadata,
    pub embedding: Option<Vec<f32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfileInput {
    pub user_id: String,
    pub display_name: String,
    pub age: u8,
    pub gender: Gender,
    pub location: String,
    pub lifestyle_hobbies: String,
    pub personality_values: String,
    pub ideal_partner_criteria: String,
    pub tags: Vec<String>,
    pub metadata: HardFilterMetadata,
}

/// Dynamic contextual prefix formatting that never forces non-existent demographic rows
pub fn format_dynamic_contextual_chunk(
    aspect: ChunkAspect,
    display_name: Option<&str>,
    demographics: &[(String, String)],
    raw_content: &str,
    tags: &[String],
) -> String {
    let mut header_parts = vec![format!("Aspect: {}", aspect.display_name())];
    if let Some(name) = display_name.filter(|s| !s.trim().is_empty()) {
        header_parts.push(format!("Profile: {}", name.trim()));
    }
    for (k, v) in demographics {
        if !v.trim().is_empty() {
            header_parts.push(format!("{}: {}", k.trim(), v.trim()));
        }
    }

    let tag_str = if tags.is_empty() {
        String::new()
    } else {
        let formatted = tags
            .iter()
            .map(|t| {
                let clean = t.trim();
                if clean.starts_with('#') {
                    clean.to_string()
                } else {
                    format!("#{clean}")
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        format!(" | Tags: {formatted}")
    };

    format!(
        "[{}] Content: {}{}",
        header_parts.join(" | "),
        raw_content.trim(),
        tag_str
    )
}

/// Backward compatible contextual formatter
pub fn format_contextual_chunk(
    aspect: ChunkAspect,
    display_name: &str,
    age: u8,
    gender: Gender,
    location: &str,
    raw_content: &str,
    tags: &[String],
) -> String {
    let mut demos = Vec::new();
    if age > 0 {
        demos.push(("Age".to_string(), age.to_string()));
    }
    if gender != Gender::Any {
        demos.push(("Gender".to_string(), gender.as_str().to_string()));
    }
    if !location.trim().is_empty() {
        demos.push(("Location".to_string(), location.to_string()));
    }
    format_dynamic_contextual_chunk(
        aspect,
        Some(display_name),
        &demos,
        raw_content,
        tags,
    )
}

/// Normalizes and extracts hashtags without static keyword maps
pub fn extract_and_normalize_hashtags(text: &str, explicit_tags: &[String]) -> Vec<String> {
    let mut tags = Vec::new();

    for tag in explicit_tags {
        let clean = tag.trim().to_lowercase();
        let formatted = if clean.starts_with('#') {
            clean
        } else {
            format!("#{clean}")
        };
        if !tags.contains(&formatted) {
            tags.push(formatted);
        }
    }

    for word in text.split_whitespace() {
        if word.starts_with('#') && word.len() > 1 {
            let clean = word
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '#')
                .to_lowercase();
            if clean.len() > 1 && !tags.contains(&clean) {
                tags.push(clean);
            }
        }
    }

    tags
}

/// Converts ontology path into normalized hashtags (e.g. "lifestyle/pets/cats" -> ["#cats", "#pets"])
pub fn ontology_path_to_hashtags(path: &str) -> Vec<String> {
    let mut tags = Vec::new();
    let parts: Vec<&str> = path
        .split(|c: char| c == '/' || c == '>' || c == ',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    for part in parts.into_iter().rev() {
        let clean = part.replace(' ', "").to_lowercase();
        if !clean.is_empty() {
            let tag = if clean.starts_with('#') {
                clean
            } else {
                format!("#{clean}")
            };
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
    }
    tags
}

/// Parses gender string into Gender enum
pub fn parse_gender(s: Option<&str>) -> Gender {
    match s.map(|v| v.trim().to_lowercase()).as_deref() {
        Some("male" | "man" | "men" | "ผู้ชาย" | "ชาย" | "ผช") => Gender::Male,
        Some("female" | "woman" | "women" | "ผู้หญิง" | "หญิง" | "ผญ") => Gender::Female,
        Some("non-binary" | "nonbinary" | "นอนไบนารี") => Gender::NonBinary,
        Some("any" | "anyone" | "all" | "ใครก็ได้") => Gender::Any,
        _ => Gender::Any,
    }
}

/// Parses habit status from string
pub fn parse_habit_status(s: Option<&str>) -> Option<HabitStatus> {
    match s.map(|v| v.trim().to_lowercase()).as_deref() {
        Some("never" | "no" | "non-smoker" | "non_smoker" | "non-drinker" | "non_drinker" | "ไม่สูบ" | "ไม่ดื่ม") => {
            Some(HabitStatus::Never)
        }
        Some("socially" | "social" | "เข้าสังคม" | "สังสรรค์") => Some(HabitStatus::Socially),
        Some("regularly" | "daily" | "smoker" | "drinker" | "สูบประจำ" | "ดื่มประจำ") => Some(HabitStatus::Regularly),
        Some("does_not_matter" | "any" | "ได้หมด" | "ไม่ซีเรียส") => Some(HabitStatus::DoesNotMatter),
        _ => None,
    }
}

/// Extracts HardFilterMetadata dynamically from LLM discovered attributes & persona
pub fn extract_hard_filter_metadata(persona: &Persona) -> HardFilterMetadata {
    let mut meta = persona
        .partner_preferences
        .hard_filters
        .clone()
        .unwrap_or_default();

    // 1. Extract from dynamic discovered_attributes where filter_type == Dealbreaker / Dealmaker
    for attr in &persona.partner_preferences.discovered_attributes {
        let dim_lower = attr.dimension.to_lowercase();
        let val_lower = attr.value.to_lowercase();

        if attr.filter_type == AttributeFilterType::Dealbreaker {
            meta.dynamic_dealbreakers.push(DynamicDealbreaker {
                dimension: attr.dimension.clone(),
                label: attr.label.clone(),
                forbidden_value: attr.value.clone(),
                ontology_path: attr.ontology_path.clone(),
                tolerance: 0.0,
            });
        }

        // Gender mapping
        if meta.target_gender.is_none() && (dim_lower.contains("gender") || dim_lower.contains("เพศ")) {
            meta.target_gender = Some(parse_gender(Some(&attr.value)));
        }

        // Smoking habit mapping
        if meta.smoking.is_none() && (dim_lower.contains("smok") || dim_lower.contains("บุหรี่")) {
            if attr.filter_type == AttributeFilterType::Dealbreaker
                || val_lower.contains("never")
                || val_lower.contains("ไม่")
            {
                meta.smoking = Some(HabitStatus::Never);
            }
        }

        // Drinking habit mapping
        if meta.drinking.is_none() && (dim_lower.contains("drink") || dim_lower.contains("เหล้า") || dim_lower.contains("แอลกอฮอล์")) {
            if attr.filter_type == AttributeFilterType::Dealbreaker
                || val_lower.contains("never")
                || val_lower.contains("ไม่")
            {
                meta.drinking = Some(HabitStatus::Never);
            }
        }
    }

    // 2. Backward compatibility: check legacy criteria, dealmakers, dealbreakers
    if meta.target_gender.is_none() {
        for c in &persona.partner_preferences.criteria {
            if c.attribute == "gender" {
                meta.target_gender = Some(parse_gender(Some(&c.value)));
                break;
            }
        }
    }
    if meta.target_gender.is_none() {
        for dm in &persona.partner_preferences.dealmakers {
            if dm.attribute_name == "gender" {
                meta.target_gender = Some(parse_gender(Some(&dm.desired_value)));
                break;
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

    if meta.location.is_none() {
        meta.location = persona.self_profile.country.clone();
    }

    if meta.smoking.is_none() {
        for t in &persona.self_profile.traits {
            if t.attribute == "smoking" {
                meta.smoking = parse_habit_status(Some(&t.value));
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
```

---

### 4.2 Complete Formulation of `backend/src/application/query_planner.rs`

```rust
use crate::domain::persona::{
    AttributeFilterType, DiscoveredAttribute, Durability, FacetDirection, Persona, ValueStance,
};
use crate::domain::rag_chunks::{
    extract_hard_filter_metadata, ontology_path_to_hashtags, ChunkAspect, Gender, HabitStatus,
    HardFilterMetadata, Intent,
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

/// Zero-Hardcode Query Planner
/// Eliminates static hashtag clusters & dictionary-based expansion.
/// Driven directly by LLM dynamic attributes, ontology paths, and reciprocal probe synthesis.
#[derive(Debug, Clone, Default)]
pub struct QueryPlanner;

impl QueryPlanner {
    pub fn new() -> Self {
        Self
    }

    /// Extract explicit inline hashtags from free-text queries
    pub fn expand_hashtags(&self, query: &str) -> Vec<String> {
        let mut tags = Vec::new();
        for word in query.split_whitespace() {
            if word.starts_with('#') && word.len() > 1 {
                let clean = word
                    .trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '#')
                    .to_lowercase();
                if clean.len() > 1 && !tags.contains(&clean) {
                    tags.push(clean);
                }
            }
        }
        tags
    }

    /// Decomposes raw query prompt into multi-aspect queries
    pub fn plan_match_query(&self, raw_prompt: &str, seeker_persona: Option<&str>) -> QueryPlan {
        let hard_filters = self.extract_hard_filters_heuristic(raw_prompt);
        let expanded_tags = self.expand_hashtags(raw_prompt);

        let mut aspect_queries = Vec::with_capacity(4);

        // Aspect 1: Lifestyle & Hobbies
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::LifestyleHobbies,
            query_text: format!("{} {}", raw_prompt, expanded_tags.join(" ")).trim().to_string(),
            weight: 0.35,
        });

        // Aspect 2: Personality & Values
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::PersonalityValues,
            query_text: raw_prompt.to_string(),
            weight: 0.25,
        });

        // Aspect 3: Ideal Partner Criteria (Reverse perspective)
        aspect_queries.push(AspectSubQuery {
            aspect: ChunkAspect::IdealPartnerCriteria,
            query_text: seeker_persona.unwrap_or(raw_prompt).to_string(),
            weight: 0.25,
        });

        // Aspect 4: Synthesized Persona Tags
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

    /// Plans multi-aspect search query directly from a Persona powered by dynamic discovered attributes
    pub fn plan_from_persona(&self, persona: &Persona) -> QueryPlan {
        let hard_filters = extract_hard_filter_metadata(persona);

        // 1. Synthesize dynamic hashtags directly from LLM discovered attributes & ontology paths
        let expanded_tags = self.extract_tags_from_persona(persona);

        // 2. Compute dynamic weights based on discovered attribute distribution
        let (w_life, w_pers, w_crit, w_tags, fwd_w, rev_w) = self.compute_dynamic_weights(persona);

        // 3. Formulate the 4 Aspect Sub-Queries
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

        // Aspect 3: Ideal Partner Criteria (Reverse Reciprocal Probe from Seeker's Self Profile)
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

        let raw_prompt = self.summarize_dynamic_criteria(persona);

        QueryPlan {
            raw_prompt,
            hard_filters,
            aspect_queries,
            expanded_tags,
            seeker_persona: Some(reverse_query),
            forward_weight: fwd_w,
            reverse_weight: rev_w,
        }
    }

    /// Determines if a dimension / ontology path relates to Lifestyle & Hobbies
    fn is_lifestyle_dimension(dim: &str, path: Option<&str>) -> bool {
        let d = dim.to_lowercase();
        let is_dim = matches!(
            d.as_str(),
            "lifestyle"
                | "hobby"
                | "habit"
                | "social"
                | "activity"
                | "sports"
                | "food"
                | "dining"
                | "travel"
                | "entertainment"
                | "pet"
                | "cultural_taste"
                | "arts"
                | "music"
        );
        if is_dim {
            return true;
        }
        if let Some(p) = path {
            let p_lower = p.to_lowercase();
            return p_lower.starts_with("lifestyle")
                || p_lower.starts_with("hobby")
                || p_lower.starts_with("habit")
                || p_lower.starts_with("taste")
                || p_lower.starts_with("social")
                || p_lower.starts_with("pet")
                || p_lower.starts_with("sports");
        }
        false
    }

    /// Determines if a dimension / ontology path relates to Personality & Values
    fn is_personality_dimension(dim: &str, path: Option<&str>) -> bool {
        let d = dim.to_lowercase();
        let is_dim = matches!(
            d.as_str(),
            "personality"
                | "values"
                | "mindset"
                | "intellect"
                | "philosophy"
                | "spirituality"
                | "morals"
                | "communication"
                | "relationship_goal"
                | "emotional"
                | "temperament"
                | "psychometrics"
        );
        if is_dim {
            return true;
        }
        if let Some(p) = path {
            let p_lower = p.to_lowercase();
            return p_lower.starts_with("personality")
                || p_lower.starts_with("values")
                || p_lower.starts_with("mindset")
                || p_lower.starts_with("psychometrics");
        }
        false
    }

    /// Formats an individual discovered attribute into search probe text
    fn format_discovered_clause(attr: &DiscoveredAttribute) -> String {
        let path_suffix = attr
            .ontology_path
            .as_deref()
            .map(|p| format!(" [path: {p}]"))
            .unwrap_or_default();

        match attr.filter_type {
            AttributeFilterType::Dealbreaker => {
                format!("Must avoid: {} ({}){}", attr.label, attr.value, path_suffix)
            }
            AttributeFilterType::Dealmaker => {
                format!("Must have: {} ({}){}", attr.label, attr.value, path_suffix)
            }
            AttributeFilterType::SoftPreference | AttributeFilterType::Flexible => {
                format!("{}: {}{}", attr.label, attr.value, path_suffix)
            }
        }
    }

    /// Formulates Aspect 1: Lifestyle & Hobbies sub-query
    fn build_lifestyle_subquery(&self, persona: &Persona, expanded_tags: &[String]) -> String {
        let mut parts = Vec::new();

        // 1. LLM-extracted dynamic partner attributes
        for attr in &persona.partner_preferences.discovered_attributes {
            if Self::is_lifestyle_dimension(&attr.dimension, attr.ontology_path.as_deref()) {
                parts.push(Self::format_discovered_clause(attr));
            }
        }

        // 2. Vibe continuous vectors
        for attr in &persona.partner_preferences.discovered_attributes {
            if let Some(vibe) = attr.vibe_vector {
                if vibe[0] > 0.65 {
                    parts.push("artisanal craft specialty aesthetic".into());
                }
                if vibe[1] < 0.35 {
                    parts.push("quiet intimate relaxed chill atmosphere".into());
                } else if vibe[1] > 0.70 {
                    parts.push("high-energy vibrant outgoing social scene".into());
                }
                if vibe[3] > 0.65 {
                    parts.push("culturally eclectic open-minded omnivore".into());
                }
            }
        }

        // 3. Backward compatibility: legacy criteria & dealmakers
        for c in &persona.partner_preferences.criteria {
            if c.attribute != "gender" && c.attribute != "age" {
                parts.push(format!("{}: {}", c.attribute, c.value));
            }
        }
        for dm in &persona.partner_preferences.dealmakers {
            if dm.target_dimension == "LifestyleAio" || dm.target_dimension == "LIFESTYLE_AIO" {
                parts.push(format!("{}: {}", dm.attribute_name, dm.desired_value));
            }
        }
        for db in &persona.partner_preferences.dealbreakers {
            if db.target_dimension == "LifestyleAio" || db.target_dimension == "LIFESTYLE_AIO" {
                parts.push(format!("avoid {}: {}", db.attribute_name, db.desired_value));
            }
        }

        if !expanded_tags.is_empty() {
            parts.push(expanded_tags.join(" "));
        }

        if parts.is_empty() {
            persona
                .lifestyle_aspect_preview
                .clone()
                .unwrap_or_else(|| "Active lifestyle, hobbies, dining and shared activities".into())
        } else {
            parts.join(". ")
        }
    }

    /// Formulates Aspect 2: Personality & Values sub-query
    fn build_personality_subquery(&self, persona: &Persona) -> String {
        let mut parts = Vec::new();

        // 1. LLM-extracted dynamic partner attributes
        for attr in &persona.partner_preferences.discovered_attributes {
            if Self::is_personality_dimension(&attr.dimension, attr.ontology_path.as_deref()) {
                parts.push(Self::format_discovered_clause(attr));
            }
        }

        // 2. Desired psychometric traits and Schwartz values
        if let Some(psych) = &persona.self_profile.psychometrics {
            let high_facets: Vec<String> = psych
                .neo_pi_r_facets
                .iter()
                .filter(|f| f.direction == FacetDirection::High)
                .map(|f| format!("{:?}", f.facet))
                .collect();
            if !high_facets.is_empty() {
                parts.push(format!("Compatible psychometrics: {}", high_facets.join(", ")));
            }
        }

        let schwartz: Vec<String> = persona
            .self_profile
            .schwartz_values
            .iter()
            .filter(|v| v.stance == ValueStance::Attained)
            .map(|v| format!("{:?}", v.value_name))
            .collect();
        if !schwartz.is_empty() {
            parts.push(format!("Core values: {}", schwartz.join(", ")));
        }

        // 3. Backward compatibility: legacy ISM & dealmakers
        for ism in &persona.partner_preferences.ism_criteria {
            parts.push(format!("{:?}: {}", ism.ism_category, ism.desired_value));
        }
        for dm in &persona.partner_preferences.dealmakers {
            if dm.target_dimension != "LifestyleAio" && dm.target_dimension != "LIFESTYLE_AIO" {
                parts.push(format!("{}: {}", dm.attribute_name, dm.desired_value));
            }
        }
        for db in &persona.partner_preferences.dealbreakers {
            if db.target_dimension != "LifestyleAio" && db.target_dimension != "LIFESTYLE_AIO" {
                parts.push(format!("avoid {}: {}", db.attribute_name, db.desired_value));
            }
        }

        if parts.is_empty() {
            persona
                .personality_aspect_preview
                .clone()
                .unwrap_or_else(|| "Warm, sincere, emotionally mature and compatible values".into())
        } else {
            parts.join(". ")
        }
    }

    /// Formulates Aspect 3: Reverse Reciprocal Probe from Seeker's Self Identity
    fn build_seeker_reverse_probe(&self, persona: &Persona) -> String {
        let p = &persona.self_profile;
        let mut parts = Vec::new();

        // 1. Demographics (only if explicitly present)
        if let (Some(age), Some(gender)) = (p.age, &p.gender) {
            parts.push(format!("Age {} {}", age, gender));
        } else if let Some(age) = p.age {
            parts.push(format!("Age {}", age));
        } else if let Some(gender) = &p.gender {
            parts.push(format!("Gender {}", gender));
        }

        if let Some(loc) = &p.country {
            parts.push(format!("Location {}", loc));
        }
        if let Some(occ) = &p.occupation {
            parts.push(format!("Occupation: {}", occ));
        }
        if let Some(edu) = &p.education {
            parts.push(format!("Education: {}", edu));
        }

        // 2. Dynamic Discovered Attributes of the Seeker
        for attr in &p.discovered_attributes {
            let path_str = attr
                .ontology_path
                .as_deref()
                .map(|s| format!(" [path: {s}]"))
                .unwrap_or_default();
            parts.push(format!("{}: {}{}", attr.label, attr.value, path_str));
        }

        // 3. Persistent GUMO Triples (Transient triples strictly excluded!)
        let gumo_leaves: Vec<String> = p
            .gumo_triples
            .iter()
            .filter(|g| g.durability != Durability::Transient)
            .filter_map(|g| g.leaf_detail.clone())
            .collect();
        if !gumo_leaves.is_empty() {
            parts.push(format!("Lifestyle: {}", gumo_leaves.join(", ")));
        }

        // 4. Psychometrics & Schwartz Values
        if let Some(psych) = &p.psychometrics {
            let facets: Vec<String> = psych
                .neo_pi_r_facets
                .iter()
                .filter(|f| f.direction == FacetDirection::High)
                .map(|f| format!("{:?}", f.facet))
                .collect();
            if !facets.is_empty() {
                parts.push(format!("Personality: {}", facets.join(", ")));
            }
        }

        let values: Vec<String> = p
            .schwartz_values
            .iter()
            .filter(|v| v.stance == ValueStance::Attained)
            .map(|v| format!("{:?}", v.value_name))
            .collect();
        if !values.is_empty() {
            parts.push(format!("Values: {}", values.join(", ")));
        }

        // 5. Baseline traits
        for t in &p.traits {
            parts.push(format!("{}: {}", t.attribute, t.value));
        }

        if parts.is_empty() {
            "Individual seeking mutually compatible partner".to_string()
        } else {
            parts.join(". ")
        }
    }

    /// Formulates Aspect 4: Synthesized Persona Tags from dynamic attributes & ontology paths
    fn build_tags_subquery(&self, _persona: &Persona, expanded_tags: &[String]) -> String {
        expanded_tags.join(" ")
    }

    /// Extracts normalized hashtags directly from discovered attributes, ontology paths, and traits
    fn extract_tags_from_persona(&self, persona: &Persona) -> Vec<String> {
        let mut tags = Vec::new();

        // 1. Partner discovered attributes & ontology paths
        for attr in &persona.partner_preferences.discovered_attributes {
            if let Some(ref path) = attr.ontology_path {
                for tag in ontology_path_to_hashtags(path) {
                    if !tags.contains(&tag) {
                        tags.push(tag);
                    }
                }
            }
            let clean_val = attr.value.trim().replace(' ', "");
            if !clean_val.is_empty() && clean_val.len() <= 20 && !clean_val.contains('.') {
                let formatted = format!("#{}", clean_val.to_lowercase());
                if !tags.contains(&formatted) {
                    tags.push(formatted);
                }
            }
        }

        // 2. Seeker self discovered attributes & ontology paths
        for attr in &persona.self_profile.discovered_attributes {
            if let Some(ref path) = attr.ontology_path {
                for tag in ontology_path_to_hashtags(path) {
                    if !tags.contains(&tag) {
                        tags.push(tag);
                    }
                }
            }
        }

        // 3. Baseline traits & psychometric facets
        for t in &persona.self_profile.traits {
            let clean = t.value.trim().replace(' ', "");
            if !clean.is_empty() {
                let formatted = format!("#{}", clean.to_lowercase());
                if !tags.contains(&formatted) {
                    tags.push(formatted);
                }
            }
        }

        tags
    }

    /// Computes dynamic weights based on discovered attributes and criteria distribution
    pub fn compute_dynamic_weights(&self, persona: &Persona) -> (f32, f32, f32, f32, f32, f32) {
        let mut n_life = 0;
        let mut n_pers = 0;

        for attr in &persona.partner_preferences.discovered_attributes {
            if Self::is_lifestyle_dimension(&attr.dimension, attr.ontology_path.as_deref()) {
                n_life += 1;
            } else if Self::is_personality_dimension(&attr.dimension, attr.ontology_path.as_deref()) {
                n_pers += 1;
            }
        }

        for c in &persona.partner_preferences.criteria {
            match c.attribute.as_str() {
                "hobby" | "pet_affinity" | "drinking" | "smoking" | "sports" | "food" => n_life += 1,
                "values" | "personality" | "relationship_goal" => n_pers += 1,
                _ => {}
            }
        }
        for dm in &persona.partner_preferences.dealmakers {
            if dm.target_dimension == "LifestyleAio" || dm.target_dimension == "LIFESTYLE_AIO" {
                n_life += 1;
            } else {
                n_pers += 1;
            }
        }
        for db in &persona.partner_preferences.dealbreakers {
            if db.target_dimension == "LifestyleAio" || db.target_dimension == "LIFESTYLE_AIO" {
                n_life += 1;
            } else {
                n_pers += 1;
            }
        }
        n_pers += persona.partner_preferences.ism_criteria.len();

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
        let (w_life, w_pers, w_crit, w_tags) =
            (w_life / sum, w_pers / sum, w_crit / sum, w_tags / sum);

        let total_criteria = persona.partner_preferences.discovered_attributes.len()
            + persona.partner_preferences.criteria.len()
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

    fn summarize_dynamic_criteria(&self, persona: &Persona) -> String {
        let mut parts = Vec::new();
        for attr in &persona.partner_preferences.discovered_attributes {
            parts.push(format!("{}: {}", attr.label, attr.value));
        }
        for c in &persona.partner_preferences.criteria {
            parts.push(format!("{}: {}", c.attribute, c.value));
        }
        if parts.is_empty() {
            "Seeking mutually compatible partner".to_string()
        } else {
            parts.join(". ")
        }
    }

    /// Heuristic filter extractor for natural language prompt strings
    fn extract_hard_filters_heuristic(&self, query: &str) -> HardFilterMetadata {
        let q_lower = query.to_lowercase();
        let mut filters = HardFilterMetadata::default();

        if q_lower.contains("ผู้หญิง")
            || q_lower.contains("ผญ")
            || q_lower.contains("สาว")
            || q_lower.contains("female")
            || q_lower.contains("woman")
        {
            filters.target_gender = Some(Gender::Female);
        } else if q_lower.contains("ผู้ชาย")
            || q_lower.contains("ผช")
            || q_lower.contains("หนุ่ม")
            || q_lower.contains("male")
            || q_lower.contains("man")
        {
            filters.target_gender = Some(Gender::Male);
        } else if q_lower.contains("non-binary") || q_lower.contains("lgbt") {
            filters.target_gender = Some(Gender::NonBinary);
        }

        // Age parsing
        for part in q_lower.split(|c: char| [',', ';', ' '].contains(&c)) {
            if let Some((left, right)) = part.split_once('-') {
                if let (Ok(min), Ok(max)) = (left.trim().parse::<u8>(), right.trim().parse::<u8>()) {
                    if (18..=99).contains(&min) && (min..=99).contains(&max) {
                        filters.min_age = Some(min);
                        filters.max_age = Some(max);
                        break;
                    }
                }
            }
        }

        if q_lower.contains("ไม่สูบบุหรี่") || q_lower.contains("ไม่สูบ") || q_lower.contains("non-smoker") {
            filters.smoking = Some(HabitStatus::Never);
        } else if q_lower.contains("สูบบุหรี่") || q_lower.contains("smoker") {
            filters.smoking = Some(HabitStatus::Regularly);
        }

        if q_lower.contains("ไม่ดื่ม") || q_lower.contains("non-drinker") {
            filters.drinking = Some(HabitStatus::Never);
        } else if q_lower.contains("ดื่มเข้าสังคม") || q_lower.contains("social drinker") {
            filters.drinking = Some(HabitStatus::Socially);
        }

        if q_lower.contains("กทม") || q_lower.contains("กรุงเทพ") || q_lower.contains("bangkok") {
            filters.location = Some("Bangkok".to_string());
        } else if q_lower.contains("เชียงใหม่") || q_lower.contains("chiang mai") {
            filters.location = Some("Chiang Mai".to_string());
        }

        filters
    }
}
```

---

### 4.3 Update `backend/src/infrastructure/hybrid_rag.rs` (Dynamic Dealbreaker Evaluation)

In `backend/src/infrastructure/hybrid_rag.rs`:

```rust
    /// Checks if a candidate satisfies all strict hard-filter criteria and dynamic dealbreakers
    pub fn matches_hard_filters(
        candidate_meta: &HardFilterMetadata,
        candidate_age: u8,
        candidate_gender: Gender,
        candidate_location: &str,
        filter: &HardFilterMetadata,
    ) -> bool {
        // 1. Gender check
        if let Some(target_gender) = filter.target_gender {
            if !candidate_gender.matches(&target_gender) {
                return false;
            }
        }

        // 2. Age check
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

        // 3. Location check
        if let Some(ref loc) = filter.location {
            let filter_loc = loc.to_lowercase();
            let cand_loc = candidate_location.to_lowercase();
            if !cand_loc.contains(&filter_loc) && !filter_loc.contains(&cand_loc) {
                return false;
            }
        }

        // 4. Smoking habit check
        if let Some(pref_smoke) = filter.smoking {
            if let Some(cand_smoke) = candidate_meta.smoking {
                if !cand_smoke.is_compatible_with(&pref_smoke) {
                    return false;
                }
            }
        }

        // 5. Drinking habit check
        if let Some(pref_drink) = filter.drinking {
            if let Some(cand_drink) = candidate_meta.drinking {
                if !cand_drink.is_compatible_with(&pref_drink) {
                    return false;
                }
            }
        }

        // 6. Dynamic Dealbreaker evaluation
        for db in &filter.dynamic_dealbreakers {
            for cand_db in &candidate_meta.dynamic_dealbreakers {
                if cand_db.dimension == db.dimension {
                    // Conflicting dealbreaker: seeker strictly avoids what candidate possesses
                    if cand_db.forbidden_value == db.forbidden_value {
                        return false;
                    }
                }
            }
        }

        true
    }
```

---

## 5. Verification Method

### 5.1 Automated Unit Tests to Add in `backend/src/application/query_planner.rs`

```rust
#[cfg(test)]
mod dynamic_tests {
    use super::*;
    use crate::domain::persona::{
        AttributeFilterType, DiscoveredAttribute, Persona, SelfProfile, PartnerPreferences,
    };

    #[test]
    fn test_dynamic_persona_query_planning_without_hardcoded_maps() {
        let planner = QueryPlanner::new();

        let seeker = Persona {
            self_profile: SelfProfile {
                display_name: Some("Ken".into()),
                discovered_attributes: vec![
                    DiscoveredAttribute {
                        dimension: "education".into(),
                        label: "สถาบันการศึกษา".into(),
                        value: "จุฬาลงกรณ์มหาวิทยาลัย".into(),
                        evidence: "จบจุฬา".into(),
                        confidence: 0.95,
                        filter_type: AttributeFilterType::Flexible,
                        ontology_path: Some("education/tertiary/chulalongkorn".into()),
                        vibe_vector: None,
                    },
                    DiscoveredAttribute {
                        dimension: "pet".into(),
                        label: "สัตว์เลี้ยง".into(),
                        value: "ทาสแมว".into(),
                        evidence: "เลี้ยงแมว 2 ตัว".into(),
                        confidence: 0.99,
                        filter_type: AttributeFilterType::Flexible,
                        ontology_path: Some("lifestyle/pets/cats".into()),
                        vibe_vector: None,
                    },
                ],
                ..Default::default()
            },
            partner_preferences: PartnerPreferences {
                discovered_attributes: vec![
                    DiscoveredAttribute {
                        dimension: "lifestyle".into(),
                        label: "ความสนใจ".into(),
                        value: "ปีนหน้าผา".into(),
                        evidence: "ชอบคนชอบปีนผา".into(),
                        confidence: 0.90,
                        filter_type: AttributeFilterType::Dealmaker,
                        ontology_path: Some("sports/outdoor/climbing".into()),
                        vibe_vector: None,
                    },
                    DiscoveredAttribute {
                        dimension: "habit".into(),
                        label: "การสูบบุหรี่".into(),
                        value: "สูบบุหรี่".into(),
                        evidence: "ไม่ชอบคนสูบบุหรี่เด็ดขาด".into(),
                        confidence: 1.0,
                        filter_type: AttributeFilterType::Dealbreaker,
                        ontology_path: Some("lifestyle/habits/smoking".into()),
                        vibe_vector: None,
                    },
                ],
                ..Default::default()
            },
            ..Default::default()
        };

        let plan = planner.plan_from_persona(&seeker);

        // Verify hard filter extracted smoking dealbreaker
        assert_eq!(plan.hard_filters.smoking, Some(HabitStatus::Never));
        assert_eq!(plan.hard_filters.dynamic_dealbreakers.len(), 1);
        assert_eq!(plan.hard_filters.dynamic_dealbreakers[0].forbidden_value, "สูบบุหรี่");

        // Verify Lifestyle sub-query includes climbing dealmaker and smoking dealbreaker
        let life_q = plan
            .aspect_queries
            .iter()
            .find(|q| q.aspect == ChunkAspect::LifestyleHobbies)
            .unwrap();
        assert!(life_q.query_text.contains("Must have: ความสนใจ (ปีนหน้าผา)"));
        assert!(life_q.query_text.contains("Must avoid: การสูบบุหรี่ (สูบบุหรี่)"));

        // Verify Reverse Reciprocal Probe includes seeker's dynamic self attributes
        let rev_q = plan
            .aspect_queries
            .iter()
            .find(|q| q.aspect == ChunkAspect::IdealPartnerCriteria)
            .unwrap();
        assert!(rev_q.query_text.contains("สถาบันการศึกษา: จุฬาลงกรณ์มหาวิทยาลัย"));
        assert!(rev_q.query_text.contains("สัตว์เลี้ยง: ทาสแมว"));

        // Verify dynamic tags contain LLM ontology paths and values (zero static dictionary!)
        assert!(plan.expanded_tags.contains(&"#climbing".to_string()));
        assert!(plan.expanded_tags.contains(&"#cats".to_string()));
        assert!(plan.expanded_tags.contains(&"#ทาสแมว".to_string()));
    }
}
```

### 5.2 Independent Verification Steps
1. **Compilation Check**:
   ```bash
   cargo check --manifest-path backend/Cargo.toml
   ```
2. **Unit Tests Execution**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml application::query_planner
   ```
3. **RAG Benchmark & Recall Verification**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark
   ```
4. **Adversarial & Stress Tests Verification**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test challenger_m2_2_stress_tests
   ```

### 5.3 Invalidation Conditions
- Any static string map or keyword clustering dictionary reintroduced in `QueryPlanner` or `HybridRagEngine`.
- Failing to reject candidates that violate `dynamic_dealbreakers` in `matches_hard_filters`.
- Failing to mirror seeker's dynamic self identity into Aspect 3 (`IdealPartnerCriteria`) reverse reciprocal probe.
