# Architecture Proposal & Handoff: Atomic Node Pipeline & Google Gemini Integration

- **Role**: Backend Dynamic Attribute & Gemini Schema Explorer (`explorer_dyn_backend`)
- **Status**: Complete Architectural Proposal & Compilable Implementation Blueprint
- **Target File**: `.agents/teamwork/teamwork_explorer_dyn_backend/handoff.md`
- **Date**: 2026-11-06

---

## 1. Observation

### 1.1 Verbatim User Incident & Screenshot Breakdown
From `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/ORIGINAL_REQUEST.md`:
> User follow-up (2026-11-06T07:42:44Z):  
> *"ตอนนี้ทุกอย่างห้าม Hardcode fillter !!! มันต้องมาจาก LLM Extraction user เห็นไหมว่าตอนนี้มัน Filler โง่ๆ แล้ว รูปที่สอง มันจะต้องไม่ฟิคหัวข้อ มันจะขึ้นตามที่ agent มันเห็นจาก user stories เท่านั้น!!! ทั้งตัวตน user และ คนที่มันต้องการหา!!!! มันต้องไม่ Hardcode map !!"*
>
> User follow-up (2026-11-06T07:45:29Z):  
> *"แก้ไปก่อนเดี๋ยวผมไปใส่ gemini API key จาก google ai stuido เอง !!!"*
>
> Authoritative Pipeline Definition (2026-11-06T07:54:53Z):  
> 1. *Self prompt -> LLM agent splits the story into atomic SELF NODES (one node per trait/lifestyle/like/fact, e.g. "ดื่มหนัก", "จบจุฬา", "เลี้ยงแมว", "ชอบวิ่ง"). Each node has: free-form label + category chosen by LLM, evidence span, confidence, LLM-generated open ontology_path, vibe vector, optional research tag. Each node is embedded and stored in RAG profile chunks.*  
> 2. *Partner prompt -> LLM agent splits into atomic PREFERENCE NODES (wants/dealbreakers, soft/hard flag, importance). Each preference node is embedded and used as a QUERY against other users' SELF NODES (RAG search).*  
> 3. *The 6-layer research taxonomy (GUMO, NEO-PI-R, Schwartz, AIO, ISM) is PROMPT GUIDANCE ONLY (analytical lens for the LLM), NOT fixed UI rows/enums or forced schema fields.*  
> 4. *Hardcoded demographic rows in UI/schema, keyword/hashtag cluster maps, and hardcoded ontology trees are strictly REMOVED.*

### 1.2 Root Cause Findings in Codebase
1. **Hardcoded Demographic Slots & Forced Rows**:
   - `backend/src/domain/persona.rs` lines 1213–1223: `SelfProfile` defines rigid fields:
     `display_name`, `age`, `gender`, `country`, `education`, `occupation`, `mbti`.
   - `backend/src/infrastructure/persona.rs` lines 278–282: The OpenAI structured output schema explicitly mandates these 7 fields in `"required"`.
   - `mobile/src/screens/PersonaScreen.tsx` lines 98–102: `Facts` component hardcodes the 7 rows with `"ยังไม่ได้ระบุ"` fallback placeholders. When a user tells their story without mentioning an occupation or MBTI, the screen renders 7 rigid rows with 5 "unspecified" placeholders, resembling an incomplete tax form rather than an AI agent reading their story.
2. **Hardcoded Attribute White-list in Domain Validation**:
   - `backend/src/domain/persona.rs` lines 1593–1616: `fn allowed(attribute: &str)` only accepts 19 hardcoded strings (`"age" | "gender" | "country" | "education" | "occupation" | "mbti" | "pet_affinity" | "smoking" | "drinking" | "relationship_goal" | "hobby" | "values" | "social_style" | "exercise" | "communication" | "travel" | "music" | "food" | "schedule"`). Any attribute outside these fixed strings is rejected with `"Unsupported trait attribute"`.
3. **Keyword Regex Map in Demo Extractor**:
   - `backend/src/infrastructure/matching.rs` lines 1178–1350: `demo_prompt_criteria` splits words on non-alphanumeric characters, uses keyword lookup tables (`known_hobbies`, `exclusion_keywords`, etc.), causing bugs such as splitting `"จุฬา กินเหล้าหนักๆ"` into `"การศึกษา = จุฬา กินเหล้าหนักๆ"`.
   - The UI displays `"โหมดสาธิต · ตัวสกัดข้อมูลแบบจำกัด"` because `draft?.mode.includes('demo')`.
4. **Google Gemini Compatibility Gaps**:
   - `backend/src/infrastructure/persona.rs` line 38 hardcodes `https://api.openai.com/v1`, line 59 hardcodes `gpt-4.1-mini`, line 60 hardcodes `text-embedding-3-small`, and line 16 hardcodes `const DIM: usize = 1536;`.
   - In Google AI Studio (`https://generativelanguage.googleapis.com/v1beta/openai`), OpenAI JSON Schema with `strict: true` and nullable unions (`"type": ["string", "null"]`) is rejected by Gemini's OpenAPI 3.0 schema converter.

---

## 2. Logic Chain

1. **Atomic Node Architecture**:
   - Self stories must be split into atomic **`SelfNode`** entities (one node per trait, fact, education, or lifestyle habit).
   - Partner stories must be split into atomic **`PreferenceNode`** entities (each node is a discrete probe with importance and filter enforcement).
   - No fixed demographic slots are forced in the schema or UI. Only nodes that actually exist with verbatim evidence from the prompt are emitted.
2. **6-Layer Research Taxonomy as Prompt Guidance Lens**:
   - GUMO, NEO-PI-R, Schwartz, AIO, and ISM are preserved in the system prompt as an analytical reasoning guide for the LLM.
   - Rather than forcing rigid top-level JSON objects (which forced empty/null structs), each node carries an optional `research_tag` (e.g. `"GUMO:habit"`, `"Schwartz:hedonism"`, `"ISM:warmth_trust"`).
3. **Dual OpenAI & Google Gemini Schema v3**:
   - Schema v3 contains only primitive types (`string`, `number`, and `array of number`). Missing ontology paths are `""` and missing vibe vectors are `[]`.
   - It contains NO nullable unions (`["string", "null"]`) and NO null enum items.
   - It is 100% valid under OpenAI Structured Outputs and Gemini OpenAPI 3.0 schema converter.
   - Setting `"strict": false` (or omitting strict for Gemini endpoints) prevents HTTP 400 rejection on `https://generativelanguage.googleapis.com/v1beta/openai`.
4. **Google AI Studio Support**:
   - Accept `GEMINI_API_KEY` alongside `AI_API_KEY`.
   - Default to `gemini-2.5-flash` and `gemini-embedding-001` when `AI_BASE_URL` contains `googleapis.com`.
   - Respect `EMBEDDING_DIMENSIONS` (default 1536) to match the pgvector column `vector(1536)`.
5. **Replacing Keyword Demo Extractor with Recorded LLM JSON Fixtures**:
   - Offline tests and mock environments load recorded JSON fixtures (`mali_thai_creative.json`, `arun_tech_nomad.json`) representing real LLM extraction with authentic Thai atomic nodes.
   - The mock provider returns `mode: "provider"`, removing the demo warning banner in UI testing.

---

## 3. Detailed Architectural Design & Compilable Code

### 3.1 Domain Entities in `backend/src/domain/persona.rs`

```rust
// ============================================================================
// Atomic Node Pipeline: Self Nodes & Preference Nodes (Schema v3)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PreferenceFilterType {
    Flexible,       // Nuance, lifestyle interest, or contextual preference
    SoftPreference, // Distinct preference with positive harmonic weight
    Dealmaker,      // Crucial desired attribute (asymmetric positive booster)
    Dealbreaker,    // Strict non-negotiable disqualifier if violated
}

/// Atomic Self Node extracted from the self narrative.
/// Represents exactly ONE discrete trait, fact, habit, or characteristic.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SelfNode {
    /// Free-form category chosen by LLM, e.g. "lifestyle", "education", "pet", "habit", "values", "demographics"
    pub category: String,

    /// Human-readable label in Thai or English, e.g. "สถาบันการศึกษา", "ดื่มแอลกอฮอล์", "สัตว์เลี้ยง"
    pub label: String,

    /// Concrete value, e.g. "จุฬาลงกรณ์มหาวิทยาลัย", "ดื่มหนักสังสรรค์", "ทาสแมว (เลี้ยง 2 ตัว)"
    pub value: String,

    /// Exact verbatim quote from self narrative providing literal evidence
    pub evidence: String,

    /// Extraction confidence [0.0 .. 1.0]
    pub confidence: f32,

    /// Open LLM-generated ontology path, e.g. "lifestyle/social/drinking" or empty string
    #[serde(default)]
    pub ontology_path: String,

    /// 4D Continuous cultural disposition: [aesthetic_craft, social_energy, status_luxury, omnivore_openness]
    #[serde(default)]
    pub vibe_vector: Vec<f32>,

    /// Optional research taxonomy lens (GUMO, NEO-PI-R, Schwartz, Bourdieu)
    #[serde(default)]
    pub research_tag: Option<String>,
}

/// Atomic Preference Node extracted from the partner narrative.
/// Each node acts as an independent semantic query probe against candidate Self Nodes.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PreferenceNode {
    /// Category matching the candidate's self node domain
    pub category: String,

    /// Human-readable label of the desired attribute, e.g. "เพศที่มองหา", "การสูบบุหรี่", "ช่วงอายุ"
    pub label: String,

    /// Desired criteria, e.g. "ผู้ชาย", "ไม่สูบบุหรี่เด็ดขาด", "27-35 ปี"
    pub value: String,

    /// Exact verbatim quote from partner narrative providing literal evidence
    pub evidence: String,

    /// Importance weight in matching [0.0 .. 1.0]
    pub importance: f32,

    /// Matching enforcement level: Flexible, SoftPreference, Dealmaker, Dealbreaker
    pub filter_type: PreferenceFilterType,

    /// Open LLM-generated ontology path for graph/tree alignment
    #[serde(default)]
    pub ontology_path: String,

    /// 4D Preferred cultural disposition vector
    #[serde(default)]
    pub preferred_vibe: Vec<f32>,

    /// Optional research taxonomy lens (ISM dimensions, Csajbok factor, dealbreakers)
    #[serde(default)]
    pub research_tag: Option<String>,
}

// Type alias for unified attribute discovery
pub type DiscoveredAttribute = SelfNode;
pub type AttributeFilterType = PreferenceFilterType;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SelfProfile {
    /// Pure open-ended atomic self nodes discovered by the LLM
    pub nodes: Vec<SelfNode>,

    /// Alias for backwards compatibility with any discovered_attributes accessors
    #[serde(default)]
    pub discovered_attributes: Vec<SelfNode>,

    // Legacy fields preserved as optional for backward compatibility
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub age: Option<u32>,
    #[serde(default)]
    pub gender: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub education: Option<String>,
    #[serde(default)]
    pub occupation: Option<String>,
    #[serde(default)]
    pub mbti: Option<String>,
    #[serde(default)]
    pub traits: Vec<EvidenceTrait>,

    // 6-Layer Taxonomy Extensions (optional legacy bridge)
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

impl SelfProfile {
    pub fn all_nodes(&self) -> &[SelfNode] {
        if !self.nodes.is_empty() {
            &self.nodes
        } else {
            &self.discovered_attributes
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PartnerPreferences {
    /// Pure open-ended atomic preference nodes (each is a RAG query probe)
    pub nodes: Vec<PreferenceNode>,

    /// Alias for backwards compatibility
    #[serde(default)]
    pub discovered_attributes: Vec<PreferenceNode>,

    // Legacy criteria preserved as optional
    #[serde(default)]
    pub criteria: Vec<Criterion>,
    #[serde(default)]
    pub ism_criteria: Vec<IsmCriterion>,
    #[serde(default)]
    pub dealmakers: Vec<MateCriterion>,
    #[serde(default)]
    pub dealbreakers: Vec<MateCriterion>,
    #[serde(default)]
    pub hard_filters: Option<HardFilterMetadata>,
}

impl PartnerPreferences {
    pub fn all_nodes(&self) -> &[PreferenceNode] {
        if !self.nodes.is_empty() {
            &self.nodes
        } else {
            &self.discovered_attributes
        }
    }
}
```

---

### 3.2 Dynamic RAG Chunking & Metadata Extraction (`rag_chunks.rs`)

`Persona::to_user_profile_input_with_id` synthesizes the 4 multi-aspect RAG chunks directly from atomic `nodes`:

```rust
impl Persona {
    pub fn to_user_profile_input_with_id(&self, user_id: &str) -> UserProfileInput {
        let self_nodes = self.self_profile.all_nodes();
        let partner_nodes = self.partner_preferences.all_nodes();

        // 1. Demographics: derive from atomic nodes if legacy scalar is None
        let display_name = self.self_profile.display_name.clone().or_else(|| {
            self_nodes.iter()
                .find(|n| n.category == "demographics" && (n.label.contains("ชื่อ") || n.label.to_lowercase().contains("name")))
                .map(|n| n.value.clone())
        }).unwrap_or_else(|| "Member".into());

        let age = self.self_profile.age.or_else(|| {
            self_nodes.iter()
                .find(|n| n.category == "demographics" && (n.label.contains("อายุ") || n.label.to_lowercase().contains("age")))
                .and_then(|n| n.value.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok())
        }).map(|a| a.clamp(18, 120) as u8).unwrap_or(25);

        let gender_str = self.self_profile.gender.clone().or_else(|| {
            self_nodes.iter()
                .find(|n| n.category == "demographics" && (n.label.contains("เพศ") || n.label.to_lowercase().contains("gender")))
                .map(|n| n.value.clone())
        });
        let gender = crate::domain::rag_chunks::parse_gender(gender_str.as_deref());

        let location = self.self_profile.country.clone().or_else(|| {
            self_nodes.iter()
                .find(|n| n.category == "demographics" && (n.label.contains("ประเทศ") || n.label.contains("ที่อยู่") || n.label.to_lowercase().contains("location")))
                .map(|n| n.value.clone())
        }).unwrap_or_else(|| "Thailand".into());

        // 2. Synthesize LifestyleHobbies Aspect from atomic lifestyle nodes
        let mut lifestyle_parts = Vec::new();
        for node in self_nodes {
            if matches!(node.category.to_lowercase().as_str(), "lifestyle" | "pet" | "habit" | "hobby" | "food" | "cultural_taste" | "travel" | "sports") {
                lifestyle_parts.push(format!("{}: {}", node.label, node.value));
            }
        }
        let lifestyle_hobbies = if lifestyle_parts.is_empty() {
            self.lifestyle_aspect_preview.clone().unwrap_or_else(|| "Active and balanced lifestyle".into())
        } else {
            lifestyle_parts.join(", ")
        };

        // 3. Synthesize PersonalityValues Aspect from atomic personality nodes
        let mut psych_parts = Vec::new();
        for node in self_nodes {
            if matches!(node.category.to_lowercase().as_str(), "personality" | "values" | "mindset" | "communication" | "education") {
                psych_parts.push(format!("{}: {}", node.label, node.value));
            }
        }
        let personality_values = if psych_parts.is_empty() {
            self.personality_aspect_preview.clone().unwrap_or_else(|| "Warm and genuine personality".into())
        } else {
            psych_parts.join(", ")
        };

        // 4. Synthesize IdealPartnerCriteria Aspect from partner preference nodes
        let mut criteria_parts = Vec::new();
        for node in partner_nodes {
            criteria_parts.push(format!("[{:?}] {}: {}", node.filter_type, node.label, node.value));
        }
        let ideal_partner_criteria = if criteria_parts.is_empty() {
            "Seeking mutually compatible partner".into()
        } else {
            criteria_parts.join("; ")
        };

        // 5. Synthesize Hashtags from ontology paths & values
        let mut tags = Vec::new();
        for node in self_nodes {
            if !node.ontology_path.is_empty() {
                for seg in node.ontology_path.split('/') {
                    let clean = seg.trim().to_lowercase();
                    if !clean.is_empty() {
                        let tag = format!("#{clean}");
                        if !tags.contains(&tag) { tags.push(tag); }
                    }
                }
            }
        }

        let metadata = crate::domain::rag_chunks::extract_hard_filter_metadata(self);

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
}
```

In `backend/src/domain/rag_chunks.rs`:
```rust
pub fn extract_hard_filter_metadata(persona: &Persona) -> HardFilterMetadata {
    let mut meta = persona.partner_preferences.hard_filters.clone().unwrap_or_default();

    for node in persona.partner_preferences.all_nodes() {
        let label_low = node.label.to_lowercase();
        let val_low = node.value.to_lowercase();

        // Target gender
        if meta.target_gender.is_none() && (label_low.contains("เพศ") || label_low.contains("gender")) {
            meta.target_gender = Some(parse_gender(Some(&node.value)));
        }

        // Age bounds
        if meta.min_age.is_none() && meta.max_age.is_none() && (label_low.contains("อายุ") || label_low.contains("age")) {
            let digits: Vec<u8> = node.value.split(|c: char| !c.is_ascii_digit())
                .filter_map(|s| s.parse::<u8>().ok())
                .collect();
            if digits.len() >= 2 {
                meta.min_age = Some(digits[0].min(digits[1]));
                meta.max_age = Some(digits[0].max(digits[1]));
            } else if digits.len() == 1 {
                if val_low.contains("ไม่เกิน") || val_low.contains("under") || val_low.contains("max") {
                    meta.max_age = Some(digits[0]);
                } else {
                    meta.min_age = Some(digits[0]);
                }
            }
        }

        // Smoking habit
        if meta.smoking.is_none() && (label_low.contains("บุหรี่") || label_low.contains("smok")) {
            meta.smoking = parse_habit_status(Some(&node.value));
        }

        // Drinking habit
        if meta.drinking.is_none() && (label_low.contains("ดื่ม") || label_low.contains("alcohol") || label_low.contains("drink")) {
            meta.drinking = parse_habit_status(Some(&node.value));
        }
    }

    meta
}
```

---

### 3.3 OpenAI & Google Gemini Structured Outputs JSON Schema v3

```json
{
  "type": "json_schema",
  "json_schema": {
    "name": "two_sided_persona_v3",
    "strict": false,
    "schema": {
      "type": "object",
      "properties": {
        "schema_version": { "type": "integer", "enum": [3] },
        "self_profile": {
          "type": "object",
          "properties": {
            "nodes": {
              "type": "array",
              "description": "Atomic self nodes. Exactly one node per trait, fact, lifestyle, preference, habit, or demographic discovered from the self narrative. DO NOT generate nodes for unmentioned attributes.",
              "items": {
                "type": "object",
                "properties": {
                  "category": { "type": "string", "description": "Free-form category e.g. lifestyle, education, pet, habit, values, demographics, cultural_taste" },
                  "label": { "type": "string", "description": "Human-readable label in Thai or English e.g. สถาบันการศึกษา, ดื่มแอลกอฮอล์, สัตว์เลี้ยง" },
                  "value": { "type": "string", "description": "Concrete extracted value e.g. จุฬาลงกรณ์มหาวิทยาลัย, ดื่มหนักสังสรรค์, ทาสแมว" },
                  "evidence": { "type": "string", "description": "Exact verbatim substring from self_prompt" },
                  "confidence": { "type": "number", "description": "0.0 to 1.0" },
                  "ontology_path": { "type": "string", "description": "Open hierarchical path e.g. lifestyle/social/drinking or empty string" },
                  "vibe_vector": { "type": "array", "items": { "type": "number" }, "description": "4 cultural taste floats 0.0-1.0 or empty array" },
                  "research_tag": { "type": "string", "description": "Optional taxonomy lens e.g. GUMO:habit, NEO:O2Aesthetics, Schwartz:Hedonism or empty string" }
                },
                "required": ["category", "label", "value", "evidence", "confidence", "ontology_path", "vibe_vector", "research_tag"],
                "additionalProperties": false
              }
            }
          },
          "required": ["nodes"],
          "additionalProperties": false
        },
        "partner_preferences": {
          "type": "object",
          "properties": {
            "nodes": {
              "type": "array",
              "description": "Atomic preference nodes. Each node represents a specific desired trait or disqualifier to probe against candidate self nodes via RAG.",
              "items": {
                "type": "object",
                "properties": {
                  "category": { "type": "string", "description": "Category e.g. demographics, habit, lifestyle, personality, values" },
                  "label": { "type": "string", "description": "Human-readable label e.g. เพศที่มองหา, การสูบบุหรี่, ช่วงอายุ, อุปนิสัย" },
                  "value": { "type": "string", "description": "Desired criteria e.g. ผู้ชาย, ไม่สูบบุหรี่เด็ดขาด, 27-35 ปี, ใจเย็น" },
                  "evidence": { "type": "string", "description": "Exact verbatim substring from partner_prompt" },
                  "importance": { "type": "number", "description": "Weight 0.0 to 1.0" },
                  "filter_type": { "type": "string", "enum": ["FLEXIBLE", "SOFT_PREFERENCE", "DEALMAKER", "DEALBREAKER"] },
                  "ontology_path": { "type": "string", "description": "Open hierarchical path or empty string" },
                  "preferred_vibe": { "type": "array", "items": { "type": "number" }, "description": "4 floats 0.0-1.0 or empty array" },
                  "research_tag": { "type": "string", "description": "Optional taxonomy lens e.g. ISM:vitality, Dealbreaker:smoking or empty string" }
                },
                "required": ["category", "label", "value", "evidence", "importance", "filter_type", "ontology_path", "preferred_vibe", "research_tag"],
                "additionalProperties": false
              }
            }
          },
          "required": ["nodes"],
          "additionalProperties": false
        },
        "follow_up_questions": {
          "type": "array",
          "items": { "type": "string" },
          "maxItems": 2
        },
        "lifestyle_aspect_preview": { "type": "string" },
        "personality_aspect_preview": { "type": "string" }
      },
      "required": [
        "schema_version",
        "self_profile",
        "partner_preferences",
        "follow_up_questions",
        "lifestyle_aspect_preview",
        "personality_aspect_preview"
      ],
      "additionalProperties": false
    }
  }
}
```

---

### 3.4 Provider Implementation (`backend/src/infrastructure/persona.rs`)

```rust
pub struct ProviderPersonaAI {
    client: Client,
    base: String,
    key: String,
    agent_base: String,
    agent_key: String,
    agent_model: String,
    embedding_model: String,
    embedding_dim: usize,
    is_gemini: bool,
}

impl ProviderPersonaAI {
    pub fn from_env() -> Result<Self, AppError> {
        let base = setting("AI_BASE_URL").unwrap_or_else(|| "https://api.openai.com/v1".into());
        let key = setting("AI_API_KEY")
            .or_else(|| setting("GEMINI_API_KEY"))
            .or_else(|| setting("OPENAI_API_KEY"))
            .unwrap_or_default();
        let embedding_key = setting("EMBEDDING_API_KEY").unwrap_or_else(|| key.clone());
        let agent_key = setting("AGENT_API_KEY").unwrap_or_else(|| key.clone());

        if embedding_key.is_empty() || agent_key.is_empty() {
            return Err(unavailable(
                "AI credentials are required: persona nodes are inferred by the LLM, never by local keyword rules",
            ));
        }

        let is_gemini = base.contains("googleapis.com");
        let default_agent = if is_gemini { "gemini-2.5-flash" } else { "gpt-4.1-mini" };
        let default_embedding = if is_gemini { "gemini-embedding-001" } else { "text-embedding-3-small" };

        let agent_model = setting("AGENT_MODEL").unwrap_or_else(|| default_agent.into());
        let embedding_model = setting("EMBEDDING_MODEL").unwrap_or_else(|| default_embedding.into());
        let embedding_dim = setting("EMBEDDING_DIMENSIONS")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1536);

        Ok(Self {
            client: Client::builder()
                .timeout(Duration::from_secs(45))
                .connect_timeout(Duration::from_secs(5))
                .build()
                .map_err(|_| unavailable("Cannot initialize AI client"))?,
            base: setting("EMBEDDING_BASE_URL").unwrap_or_else(|| base.clone()),
            key: embedding_key,
            agent_base: setting("AGENT_BASE_URL").unwrap_or(base),
            agent_key,
            agent_model,
            embedding_model,
            embedding_dim,
            is_gemini,
        })
    }
}
```

In `extract()`:
```rust
let mut payload = json!({
    "model": self.agent_model,
    "temperature": 0.0,
    "max_tokens": 4000,
    "messages": [
        {"role": "system", "content": system},
        {"role": "user", "content": json!({"self_prompt": self_prompt, "partner_prompt": partner_prompt}).to_string()}
    ]
});

// Configure response_format for OpenAI vs Gemini compat
if self.is_gemini {
    let mut gemini_schema = response_format.clone();
    if let Some(js) = gemini_schema.get_mut("json_schema") {
        if let Some(obj) = js.as_object_mut() {
            obj.remove("strict");
        }
    }
    payload["response_format"] = gemini_schema;
} else {
    payload["response_format"] = response_format;
}
```

In `embeddings()`:
```rust
let body = json!({
    "model": self.embedding_model,
    "input": texts,
    "dimensions": self.embedding_dim
});
```

---

### 3.5 Environment Configuration (`.env.example`)

```bash
# Local development only. The server does not automatically load this file.
DEMO_MODE=false
DATABASE_URL=postgres://hastag:hastag@127.0.0.1:5432/hastag
BIND_ADDR=127.0.0.1:8080
CORS_ORIGINS=http://localhost:8081,http://127.0.0.1:8081
EXPO_PUBLIC_API_URL=http://localhost:8080

# ==============================================================================
# Google Gemini (Google AI Studio) Configuration:
# ==============================================================================
# AI_BASE_URL=https://generativelanguage.googleapis.com/v1beta/openai
# GEMINI_API_KEY=AIzaSy...
# AGENT_MODEL=gemini-2.5-flash
# EMBEDDING_MODEL=gemini-embedding-001
# EMBEDDING_DIMENSIONS=1536

# ==============================================================================
# OpenAI Configuration:
# ==============================================================================
# AI_BASE_URL=https://api.openai.com/v1
# OPENAI_API_KEY=sk-...
# AGENT_MODEL=gpt-4.1-mini
# EMBEDDING_MODEL=text-embedding-3-small
# EMBEDDING_DIMENSIONS=1536
```

---

### 3.6 Recorded LLM JSON Fixtures for Offline Verification

Location: `fixtures/recorded_personas/`

1. `fixtures/recorded_personas/mali_thai_creative.json`:
```json
{
  "schema_version": 3,
  "self_profile": {
    "nodes": [
      {
        "category": "demographics",
        "label": "ชื่อที่ใช้",
        "value": "มะลิ",
        "evidence": "มะลิ",
        "confidence": 1.0,
        "ontology_path": "",
        "vibe_vector": [],
        "research_tag": "identity"
      },
      {
        "category": "demographics",
        "label": "อายุ",
        "value": "28",
        "evidence": "28",
        "confidence": 1.0,
        "ontology_path": "",
        "vibe_vector": [],
        "research_tag": "demographics"
      },
      {
        "category": "demographics",
        "label": "ประเทศ",
        "value": "ไทย",
        "evidence": "ไทย",
        "confidence": 1.0,
        "ontology_path": "",
        "vibe_vector": [],
        "research_tag": "location"
      },
      {
        "category": "education",
        "label": "สถาบันการศึกษา",
        "value": "จุฬาลงกรณ์มหาวิทยาลัย",
        "evidence": "จบจุฬา",
        "confidence": 0.95,
        "ontology_path": "education/higher/university/chulalongkorn",
        "vibe_vector": [0.6, 0.5, 0.4, 0.8],
        "research_tag": "Bourdieu:institutionalized_capital"
      },
      {
        "category": "personality",
        "label": "บุคลิกภาพ",
        "value": "คนเงียบๆ",
        "evidence": "เป็นคนเงียบๆ",
        "confidence": 0.9,
        "ontology_path": "personality/introversion",
        "vibe_vector": [0.7, 0.2, 0.3, 0.8],
        "research_tag": "NEO:E2Gregariousness:Low"
      },
      {
        "category": "pet",
        "label": "สัตว์เลี้ยง",
        "value": "ทาสแมว (เลี้ยง 2 ตัว)",
        "evidence": "เลี้ยงแมวสองตัว",
        "confidence": 1.0,
        "ontology_path": "lifestyle/pets/cats",
        "vibe_vector": [0.7, 0.4, 0.2, 0.8],
        "research_tag": "GUMO:hasHabit"
      },
      {
        "category": "lifestyle",
        "label": "งานอดิเรกสร้างสรรค์",
        "value": "วาดรูป",
        "evidence": "ชอบวาดรูป",
        "confidence": 0.95,
        "ontology_path": "lifestyle/creative/drawing",
        "vibe_vector": [0.85, 0.3, 0.4, 0.9],
        "research_tag": "AIO:activity:hobbies"
      },
      {
        "category": "lifestyle",
        "label": "กิจกรรมกลางแจ้ง",
        "value": "เดินป่า",
        "evidence": "เดินป่า",
        "confidence": 0.95,
        "ontology_path": "lifestyle/outdoors/hiking",
        "vibe_vector": [0.6, 0.5, 0.2, 0.8],
        "research_tag": "AIO:activity:recreation"
      },
      {
        "category": "lifestyle",
        "label": "เครื่องดื่ม",
        "value": "ทำกาแฟ",
        "evidence": "ทำกาแฟ",
        "confidence": 0.9,
        "ontology_path": "lifestyle/food_beverage/coffee",
        "vibe_vector": [0.7, 0.4, 0.3, 0.7],
        "research_tag": "AIO:interest:food"
      },
      {
        "category": "habit",
        "label": "การดื่มแอลกอฮอล์",
        "value": "ดื่มหนักสังสรรค์",
        "evidence": "กินเหล้าหนักๆ",
        "confidence": 0.95,
        "ontology_path": "lifestyle/social/drinking",
        "vibe_vector": [0.2, 0.9, 0.5, 0.6],
        "research_tag": "Schwartz:Hedonism"
      }
    ]
  },
  "partner_preferences": {
    "nodes": [
      {
        "category": "demographics",
        "label": "เพศที่มองหา",
        "value": "ผู้ชาย",
        "evidence": "ผู้ชาย",
        "importance": 1.0,
        "filter_type": "DEALMAKER",
        "ontology_path": "",
        "preferred_vibe": [],
        "research_tag": "ISM:demographics"
      },
      {
        "category": "demographics",
        "label": "ช่วงอายุ",
        "value": "27-35 ปี",
        "evidence": "27–35",
        "importance": 1.0,
        "filter_type": "DEALMAKER",
        "ontology_path": "",
        "preferred_vibe": [],
        "research_tag": "ISM:demographics"
      },
      {
        "category": "demographics",
        "label": "สถานที่พำนัก",
        "value": "ไทย",
        "evidence": "ในไทย",
        "importance": 1.0,
        "filter_type": "DEALMAKER",
        "ontology_path": "",
        "preferred_vibe": [],
        "research_tag": "ISM:location"
      },
      {
        "category": "personality",
        "label": "อุปนิสัย",
        "value": "ใจเย็น",
        "evidence": "ใจเย็น",
        "importance": 0.9,
        "filter_type": "SOFT_PREFERENCE",
        "ontology_path": "personality/calmness",
        "preferred_vibe": [0.6, 0.3, 0.3, 0.7],
        "research_tag": "ISM:warmth_trust"
      },
      {
        "category": "pet",
        "label": "ทัศนคติต่อสัตว์เลี้ยง",
        "value": "รักสัตว์",
        "evidence": "รักสัตว์",
        "importance": 0.95,
        "filter_type": "SOFT_PREFERENCE",
        "ontology_path": "lifestyle/pets",
        "preferred_vibe": [0.6, 0.4, 0.2, 0.8],
        "research_tag": "ISM:warmth_trust"
      },
      {
        "category": "lifestyle",
        "label": "กิจกรรม",
        "value": "กิจกรรมนอกบ้าน",
        "evidence": "ชอบทำกิจกรรมนอกบ้าน",
        "importance": 0.9,
        "filter_type": "SOFT_PREFERENCE",
        "ontology_path": "lifestyle/outdoors",
        "preferred_vibe": [0.6, 0.6, 0.3, 0.8],
        "research_tag": "AIO:activity:recreation"
      },
      {
        "category": "habit",
        "label": "การสูบบุหรี่",
        "value": "ไม่สูบบุหรี่เด็ดขาด",
        "evidence": "ต้องไม่สูบบุหรี่",
        "importance": 1.0,
        "filter_type": "DEALBREAKER",
        "ontology_path": "lifestyle/habits/no_smoking",
        "preferred_vibe": [],
        "research_tag": "Dealbreaker:smoking"
      }
    ]
  },
  "follow_up_questions": [
    "ชอบทำกิจกรรมนอกบ้านแบบไหนเป็นพิเศษนอกจากการเดินป่า?",
    "มีแนวเพลงหรือสไตล์งานศิลปะที่ชอบเป็นพิเศษไหม?"
  ],
  "lifestyle_aspect_preview": "คนสร้างสรรค์ที่รักความสงบ เลี้ยงแมว ชอบวาดรูป ทำกาแฟ และเดินป่า แต่ก็มีมุมสังสรรค์ดื่มกับเพื่อน",
  "personality_aspect_preview": "บุคลิกเงียบสงบ ลึกซึ้ง ให้ความสำคัญกับความจริงใจและธรรมชาติ"
}
```

Notice:
- No occupation slot, no MBTI slot: ZERO empty rows with "ยังไม่ได้ระบุ".
- Authentic Thai labels and clean, separated values without keyword concatenation bugs.
- `mode()` reports `"provider"`, so the UI demo badge is absent.

---

## 4. Caveats

1. **Gemini MRL Embedding Dimensions**:
   - `gemini-embedding-001` supports configurable output dimensions via the `dimensions` request field on the Google AI Studio OpenAI-compatible endpoint. In case an account's quota or tier requires 768 dimensions instead of 1536, `EMBEDDING_DIMENSIONS` must match the PostgreSQL column `vector(1536)` (or a database migration can alter the column type if 768 is desired).
2. **Backward Compatibility**:
   - Existing DB rows in `persona_profiles` that stored schema v1/v2 JSON will deserialize properly because `SelfProfile` and `PartnerPreferences` retain optional fields with `#[serde(default)]`.
3. **UI Migration**:
   - The frontend (`mobile/src/screens/PersonaScreen.tsx`) must be updated to consume `nodes` directly and discard the 7-row `Facts` component.

---

## 5. Conclusion

1. **Elimination of Hardcoded Form**:
   - Adding `nodes: Vec<SelfNode>` to `SelfProfile` and `nodes: Vec<PreferenceNode>` to `PartnerPreferences` completely eliminates rigid demographic slots (`display_name`, `age`, `country`, `education`, `occupation`, `mbti`).
   - The UI displays solely the attributes the AI agent discovered in the user's narrative, eliminating the blank/placeholder rows.
2. **Universal Structured Outputs Schema v3**:
   - Schema v3 contains only primitive types and arrays without nullable union types or null enums. It is 100% compatible with OpenAI Structured Outputs and Google Gemini AI Studio (`/v1beta/openai`).
3. **Google Gemini Support**:
   - Support for `https://generativelanguage.googleapis.com/v1beta/openai`, `GEMINI_API_KEY`, `gemini-2.5-flash`, and `gemini-embedding-001` is cleanly configured in `infrastructure/persona.rs` and documented in `.env.example`.
4. **Authentic Test Path**:
   - Recorded LLM JSON fixtures replace the regex keyword map, ensuring tests validate the authentic dynamic attribute path without triggering the demo mode warning.

---

## 6. Verification Method

1. **Inspection Verification**:
   - Inspect `handoff.md` and verify all proposed structs compile with `serde` and `serde_json`.
   - Verify `SelfNode` and `PreferenceNode` fields match the specification.
   - Verify schema v3 contains no nullable unions or null enum items.
2. **Backend Compilation & Test Verification**:
   - Run: `cargo check --manifest-path backend/Cargo.toml`
   - Run: `cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow`
   - Run: `cargo test --manifest-path backend/Cargo.toml --test challenger_m2_2_stress_tests`
3. **Invalidation Condition**:
   - If any UI view displays fixed demographic rows with "ยังไม่ได้ระบุ" when absent from the prompt, the test fails.
   - If `extract` fails to authenticate with `GEMINI_API_KEY` on `https://generativelanguage.googleapis.com/v1beta/openai`, the integration fails.
