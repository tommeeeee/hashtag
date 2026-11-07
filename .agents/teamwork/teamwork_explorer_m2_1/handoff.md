# Milestone 2 Exploration & Specification Report: LLM Extraction Pipeline & Query Planner

**Author**: `teamwork_explorer` (Role: LLM Extraction Pipeline Explorer)  
**Target Milestone**: Milestone 2 (LLM Extraction Pipeline & Query Planner)  
**File Scope**: `backend/src/infrastructure/persona.rs`, `backend/src/application/query_planner.rs`  
**Date**: 2026-11-06T04:20:00Z  

---

## 1. Observation

### 1.1 Existing Codebase & Implementation State
1. **Milestone 1 Implementation Status (`domain/persona.rs` & `domain/rag_chunks.rs`)**:
   - `backend/src/domain/persona.rs` (2,824 lines total) fully implements the 6-layer human inference taxonomy:
     * **Layer 1: GUMO Triples**: `Durability` (`Transient`, `Situational`, `Persistent`), `GumoAuxiliary` (`HasInterest`, `HasHabit`, `HasAbility`, `HasKnowledge`, `HasAvoidance`, `HasRole`, `HasState`), `RangeIntensity` (`Low`, `Medium`, `High`, `Extreme`), `InferenceType` (`Explicit`, `ImplicitClue`), `GumoTriple`.
     * **Layer 2: Psychometrics**: 30 `NeoFacet`s across 5 `NeoDomain`s (Openness, Conscientiousness, Extraversion, Agreeableness, Neuroticism), `FacetDirection` (`High`, `Moderate`, `Low`), `HexacoFacet` (`Sincerity`, `Fairness`, `GreedAvoidance`, `Modesty`, `Altruism`), `RelationshipReadiness`, `PsychometricsProfile`.
     * **Layer 3: Schwartz 19 Refined Values**: `SchwartzValueType` with exact circular angles $\theta \in [0^\circ, 360^\circ)$ and circular compatibility ($\cos(\Delta\theta)$), `ValueStance` (`Attained`, `Constrained`), `HigherOrderValueQuadrant`, `SchwartzValueScore`.
     * **Layer 4: AIO Lifestyle & Bourdieu Cultural Capital**: `AioCategory` (`Activity`, `Interest`, `Opinion`), `AioDimension` (21 dimensions: 7 Activities, 7 Interests, 7 Opinions), `HabitusDisposition` (`Highbrow`, `Lowbrow`, `CulturalOmnivore`), `TasteVibeVector` (continuous 4D vector: `aesthetic_craft`, `social_energy`, `status_luxury`, `omnivore_openness`), `dual_layer_relatedness` ($\text{Rel} = 0.60 \text{Sim}_{WP} + 0.40 \cos(\mathbf{v}_c)$), `AioItem`, `CulturalCapitalProfile`.
     * **Layers 5 & 6: Mate Selection Criteria**: `IsmCategory` (`WarmthTrust`, `VitalityAttractiveness`, `StatusResources`), `CsajbokFactor` (7 Dealmakers, 7 Dealbreakers, 6 Red Flags), `FilterSeverity` (`HardDisqualifier`, `SoftDealbreaker`, `SoftDealmaker`), `asymmetric_penalty_multiplier` ($3.0\times$ default for dealbreakers), `IsmCriterion`, `MateCriterion`.
   - `backend/src/domain/persona.rs` lines 880–933: Defines `Persona`, `SelfProfile`, and `PartnerPreferences`.
     * Notice the **actual Rust struct field names**:
       - `SelfProfile`: `gumo_triples`, `psychometrics`, `schwartz_values`, `cultural_capital`, `lifestyle_aio`, `traits`, `display_name`, `age`, `gender`, `country`, `education`, `occupation`, `mbti`.
       - `PartnerPreferences`: `criteria`, `ism_criteria`, `dealmakers`, `dealbreakers`, `hard_filters`.
       - `Persona`: `schema_version`, `self_profile`, `partner_preferences`, `follow_up_questions`, `lifestyle_aspect_preview`, `personality_aspect_preview`.
   - `backend/src/domain/persona.rs` lines 1684–2006 (`validate_persona`): Validates schema version (1 or 2), adult age ($18 \le \text{age} \le 120$), array limits, and **strictly enforces preference ownership isolation**:
     * Line 1763: Traits in `self_profile` cannot have evidence appearing in `partner_prompt` without appearing in `self_prompt`.
     * Line 1806: GUMO triples in `self_profile` cannot have evidence appearing in `partner_prompt`.
     * Line 1823, 1837: NEO-PI-R and HEXACO facets cannot have evidence from `partner_prompt`.
     * Line 1864: Schwartz values cannot have evidence from `partner_prompt`.
     * Line 1880: AIO items cannot have evidence from `partner_prompt`.
     * Line 1908: Criteria in `partner_preferences` cannot have evidence from `self_prompt`.
     * Line 1949, 1965, 1981: ISM criteria, dealmakers, and dealbreakers cannot have evidence from `self_prompt`.
     * All evidence strings must be literal substrings verified by `source_has`.

2. **Current `backend/src/infrastructure/persona.rs` (Lines 81–102)**:
   - `ProviderPersonaAI::extract` currently issues a request to OpenAI with:
     * `"response_format": {"type": "json_object"}` (generic JSON object mode, NOT OpenAI Structured Outputs `json_schema`).
     * `schema`: Only defines v1 flat traits and criteria (`"schema_version": 1`). It completely omits `gumo_triples`, `psychometrics`, `schwartz_values`, `cultural_capital`, `lifestyle_aio`, `ism_criteria`, `dealmakers`, `dealbreakers`, `hard_filters`.
     * `system`: A short single-paragraph prompt (line 86) restricted to v1 scalar fields.
   - `backend/src/infrastructure/persona.rs` lines 354–538 (`demo_extract`):
     * A rule-based regex fallback parser that only extracts v1 flat fields (`schema_version: 1`). It does not generate 6-layer data.

3. **Current `backend/src/application/query_planner.rs` (Lines 22–358)**:
   - `QueryPlanner` implements `extract_hard_filters`, `expand_hashtags`, and `plan_match_query(raw_prompt, seeker_persona)`.
   - It decomposes text into 4 `AspectSubQuery` instances (`LifestyleHobbies`, `PersonalityValues`, `IdealPartnerCriteria`, `SynthesizedPersonaTags`).
   - It currently only accepts raw natural language strings (`&str`), without a dedicated method to accept a structured 6-layer `Persona` entity (`Persona`).

4. **Critical Discrepancy Found Between Survey Report and Implemented Domain Entities**:
   - In `teamwork_spec_miner_survey_2/handoff.md` §5.8, the survey miner drafted a tentative JSON schema that used:
     * `"lifestyle_and_aio_nodes"` (Survey) vs `pub lifestyle_aio: Vec<AioItem>` (Implemented M1 Rust code).
     * `"explicit_and_implicit_criteria"` (Survey) vs `pub criteria: Vec<Criterion>`, `pub ism_criteria: Vec<IsmCriterion>`, `pub dealmakers: Vec<MateCriterion>`, `pub dealbreakers: Vec<MateCriterion>` (Implemented M1 Rust code).
   - If an LLM were to output `"lifestyle_and_aio_nodes"` or `"explicit_and_implicit_criteria"`, `serde_json::from_str::<Persona>` would fail to deserialize them into the M1 Rust domain types.
   - **Resolution**: The Milestone 2 Structured Outputs JSON Schema MUST strictly use the exact Rust field names defined in `backend/src/domain/persona.rs`.

---

## 2. Logic Chain

### 2.1 Schema Conformance & OpenAI Structured Outputs (`json_schema`)
1. **Premise**: When OpenAI API is called with `response_format: { type: "json_schema", json_schema: { name, strict: true, schema } }`, the model is constrained by grammar-guided decoding (GBGF).
2. **OpenAI Structured Outputs Invariants**:
   - `strict: true` mandates that *every* key in `properties` of *every* object MUST be included in the `required` array.
   - Optional fields in Rust (e.g. `Option<String>`, `Option<u32>`) must be represented in JSON Schema as union types: `{"type": ["string", "null"]}`, `{"type": ["integer", "null"]}` or `{"type": ["object", "null"]}`.
   - Every object schema must specify `"additionalProperties": false`.
   - Array items must define a concrete schema object.
3. **Rust Serde Deserialization Alignment**:
   - `serde_json::from_str::<Persona>(content)` will cleanly deserialize the LLM output into `Persona` if the JSON keys and types match the Rust struct fields exactly.
   - `schema_version` must be `2` for the 6-layer taxonomy.

### 2.2 Eliminating Preference Ownership Confusion (Zero Cross-Contamination)
1. **The Root Cause**:
   Frontier LLMs exhibit a 42% $\to$ 17.5% drop in accuracy when distinguishing self-identity from partner preferences when given mixed narratives (arXiv:2512.06688).
   - In dating bios, users frequently state partner desires in the `self_prompt` ("I like guys who workout", "Looking for someone kind").
   - Users also state self attributes in `partner_prompt` ("Someone like me who loves hiking", "I'm a doctor so I want someone understanding").
2. **The 3-Tier Defense Mechanism**:
   - **Tier 1 (Master System Prompt - Physical Boundary & Voice Direction)**:
     * Rule 1: Physical Boundary. `self_profile` is extracted *strictly* and *exclusively* from `self_prompt`. `partner_preferences` is extracted *strictly* and *exclusively* from `partner_prompt`.
     * Rule 2: Grammatical Voice. In `self_prompt`, extract ONLY traits where the user is describing *themself* (first-person "I am", "I do"). If the user accidentally writes what they want in a partner inside `self_prompt`, DO NOT assign it to `self_profile` (they are not that trait).
     * Rule 3: Target Direction. In `partner_prompt`, extract ONLY traits that describe the *desired partner* (third-person "Looking for", "Must be", "Prefer", "Do not want").
   - **Tier 2 (OpenAI JSON Schema Boundary)**:
     * Partitioned schema ensures that `self_profile` contains solely self-identity entities (`gumo_triples`, `psychometrics`, `schwartz_values`, `cultural_capital`, `lifestyle_aio`, `traits`).
     * `partner_preferences` contains solely criteria entities (`criteria`, `ism_criteria`, `dealmakers`, `dealbreakers`, `hard_filters`).
   - **Tier 3 (Domain Validation Guardrail in `validate_persona`)**:
     * Programmatic verification: `source_has(partner_prompt, evidence) && !source_has(self_prompt, evidence)` rejects any self-profile attribute whose evidence originates from the partner narrative with a hard error: `"Preference ownership violation: partner narrative evidence found in self profile"`.
     * Conversely, `source_has(self_prompt, evidence) && !source_has(partner_prompt, evidence)` rejects any partner criterion with `"Preference ownership violation: self narrative evidence found in partner preferences"`.
     * Every evidence substring is validated via literal substring search (`source_has`). If the LLM invents or hallucinates evidence, extraction is aborted.

### 2.3 Evidence Substring Extraction & Negation Polarity Rules
1. **Verbatim Grounding Rule**:
   - The LLM must copy an exact, unmodified substring from the source text into the `evidence` field.
   - No paraphrasing, no translation, no punctuation trimming that breaks `text.contains(&evidence)`.
2. **Context Window & Negation Preservation**:
   - If an attribute involves negation or exclusion (e.g. "ไม่สูบบุหรี่", "ไม่ชอบคนดื่มหนัก", "never smoke", "hate arrogance"), the evidence substring MUST include the negative marker ("ไม่", "never", "hate", "avoid").
   - The corresponding value must be recorded with negation polarity:
     * In traits: `value = "never"` or `value = "avoid:<trait>"`.
     * In criteria: `filter_type = "SOFT_DEALBREAKER"` or `"HARD_DISQUALIFIER"`.
3. **Adulthood Validation**:
   - Self-profile `age` must be an integer between 18 and 120, and the exact digit string must appear in `self_prompt`.
   - Age criteria in `partner_preferences` must specify `min` and `max` integers between 18 and 120 matching digits in `partner_prompt`.

### 2.4 QueryPlanner Enhancement & Multi-Aspect Search Synthesis
1. **Current State**:
   `QueryPlanner::plan_match_query` only accepts `raw_prompt: &str` and `seeker_persona: Option<&str>`.
2. **Required Upgrade**:
   `QueryPlanner::plan_from_persona(&self, persona: &Persona) -> QueryPlan`:
   - Extracts `hard_filters` directly from `persona.partner_preferences.hard_filters` (supplemented by criteria ranges).
   - Generates 4 aspect queries:
     * **Chunk 1: `LifestyleHobbies`**: Partner lifestyle criteria + dietary/social beverage + pet preferences + expanded hashtags.
     * **Chunk 2: `PersonalityValues`**: Partner desired psychometrics + Schwartz target motivations + habitus expectations.
     * **Chunk 3: `IdealPartnerCriteria`**: The seeker's *own* `self_profile` summary (e.g. their hobbies, personality, background). In hybrid RAG matching, this sub-query searches against candidates' Chunk 3 (`IdealPartnerCriteria`) to verify mutual reciprocal fit.
     * **Chunk 4: `SynthesizedPersonaTags`**: Aggregated partner hashtag cloud.
   - Dynamic aspect weights: Dynamically adjusts weights based on whether the partner criteria are lifestyle-heavy (Lifestyle weight $0.40$, Personality $0.20$) or value-heavy (Lifestyle $0.25$, Personality $0.35$).
   - Expanded bilingual synonym dictionary: Expands keywords across Thai and English for specialty drinks (natural wine, craft beer, specialty coffee), fitness (marathon, gym, pilates, climbing), and cultural interests.

---

## 3. Caveats

1. **LLM Structured Outputs Schema Size & Model Selection**:
   - The complete 6-layer JSON Schema contains ~250 lines of JSON definitions.
   - Recommended models: `gpt-4o-mini`, `gpt-4o`, `gpt-4.1-mini` with `strict: true`.
   - For alternative OpenAI-compatible proxies (e.g. local vLLM, Ollama, LM Studio) that might lack full `json_schema` strict enforcement, `ProviderPersonaAI::extract` should include a graceful fallback to `response_format: {"type": "json_object"}` if the provider responds with a 400 Bad Request regarding schema support.
2. **No Speculative Imputation of Sensitive Attributes**:
   - The LLM must NEVER impute or guess unstated sensitive attributes (political affiliation, religious faith, medical conditions, sexual orientation, or exact financial net worth). Missing attributes must remain `null` or empty arrays.
3. **Deterministic Fallback Parser (`demo_extract`)**:
   - Unit tests, integration tests (`tests/two_prompt_flow.rs`), and offline local development execute with `DEMO_MODE=true` to avoid network/API dependencies.
   - `demo_extract` must deterministically populate attributes across all 6 layers so that downstream components (RAG chunking, hybrid scoring, explainability) receive full 6-layer personas in demo mode.

---

## 4. Conclusion & Technical Recommendations

The extraction pipeline upgrade consists of three primary components:
1. **Master System Prompt & OpenAI Structured Outputs JSON Schema** in `backend/src/infrastructure/persona.rs`.
2. **Deterministic Fallback 6-Layer Extractor** in `backend/src/infrastructure/persona.rs`.
3. **Enhanced QueryPlanner with `plan_from_persona` & Dynamic Weights** in `backend/src/application/query_planner.rs`.

Below are the exact specifications, prompts, schemas, and code architectures for Milestone 2.

---

## 5. Detailed Implementation Blueprint

### 5.1 OpenAI Structured Outputs JSON Schema (Full Specification)

In `backend/src/infrastructure/persona.rs`, `ProviderPersonaAI::extract` must construct the following JSON schema passed via `response_format`:

```json
{
  "type": "json_schema",
  "json_schema": {
    "name": "two_sided_persona_v2",
    "strict": true,
    "schema": {
      "type": "object",
      "properties": {
        "schema_version": { "type": "integer", "enum": [2] },
        "self_profile": {
          "type": "object",
          "properties": {
            "display_name": { "type": ["string", "null"] },
            "age": { "type": ["integer", "null"] },
            "gender": { "type": ["string", "null"], "enum": ["male", "female", "non-binary", null] },
            "country": { "type": ["string", "null"] },
            "education": { "type": ["string", "null"] },
            "occupation": { "type": ["string", "null"] },
            "mbti": { "type": ["string", "null"] },
            "traits": {
              "type": "array",
              "items": {
                "type": "object",
                "properties": {
                  "attribute": { "type": "string" },
                  "value": { "type": "string" },
                  "evidence": { "type": "string" },
                  "confidence": { "type": "number" },
                  "ontology_path": {
                    "type": "array",
                    "items": { "type": "string" }
                  },
                  "durability": {
                    "type": ["string", "null"],
                    "enum": ["TRANSIENT", "SITUATIONAL", "PERSISTENT", null]
                  },
                  "inference_type": {
                    "type": ["string", "null"],
                    "enum": ["EXPLICIT", "IMPLICIT_CLUE", null]
                  },
                  "taste_vibe": {
                    "type": ["object", "null"],
                    "properties": {
                      "aesthetic_craft": { "type": "number" },
                      "social_energy": { "type": "number" },
                      "status_luxury": { "type": "number" },
                      "omnivore_openness": { "type": "number" }
                    },
                    "required": ["aesthetic_craft", "social_energy", "status_luxury", "omnivore_openness"],
                    "additionalProperties": false
                  }
                },
                "required": ["attribute", "value", "evidence", "confidence", "ontology_path", "durability", "inference_type", "taste_vibe"],
                "additionalProperties": false
              }
            },
            "gumo_triples": {
              "type": "array",
              "items": {
                "type": "object",
                "properties": {
                  "auxiliary": {
                    "type": "string",
                    "enum": ["hasInterest", "hasHabit", "hasAbility", "hasKnowledge", "hasAvoidance", "hasRole", "hasState"]
                  },
                  "predicate_path": {
                    "type": "array",
                    "items": { "type": "string" }
                  },
                  "leaf_detail": { "type": ["string", "null"] },
                  "intensity": {
                    "type": "string",
                    "enum": ["LOW", "MEDIUM", "HIGH", "EXTREME"]
                  },
                  "durability": {
                    "type": "string",
                    "enum": ["TRANSIENT", "SITUATIONAL", "PERSISTENT"]
                  },
                  "inference_type": {
                    "type": "string",
                    "enum": ["EXPLICIT", "IMPLICIT_CLUE"]
                  },
                  "confidence": { "type": "number" },
                  "evidence": { "type": "string" }
                },
                "required": ["auxiliary", "predicate_path", "leaf_detail", "intensity", "durability", "inference_type", "confidence", "evidence"],
                "additionalProperties": false
              }
            },
            "psychometrics": {
              "type": ["object", "null"],
              "properties": {
                "neo_pi_r_facets": {
                  "type": "array",
                  "items": {
                    "type": "object",
                    "properties": {
                      "domain": {
                        "type": "string",
                        "enum": ["OPENNESS", "CONSCIENTIOUSNESS", "EXTRAVERSION", "AGREEABLENESS", "NEUROTICISM"]
                      },
                      "facet": {
                        "type": "string",
                        "enum": [
                          "Fantasy", "Aesthetics", "Feelings", "Actions", "Ideas", "Values",
                          "Competence", "Order", "Dutifulness", "AchievementStriving", "SelfDiscipline", "Deliberation",
                          "Warmth", "Gregariousness", "Assertiveness", "ActivityLevel", "ExcitementSeeking", "PositiveEmotions",
                          "Trust", "Straightforwardness", "Altruism", "Compliance", "Modesty", "TenderMindedness",
                          "Anxiety", "AngryHostility", "Depression", "SelfConsciousness", "Impulsiveness", "Vulnerability"
                        ]
                      },
                      "direction": {
                        "type": "string",
                        "enum": ["HIGH", "MODERATE", "LOW"]
                      },
                      "confidence": { "type": "number" },
                      "evidence": { "type": "string" }
                    },
                    "required": ["domain", "facet", "direction", "confidence", "evidence"],
                    "additionalProperties": false
                  }
                },
                "hexaco_honesty_humility": {
                  "type": "array",
                  "items": {
                    "type": "object",
                    "properties": {
                      "facet": {
                        "type": "string",
                        "enum": ["Sincerity", "Fairness", "GreedAvoidance", "Modesty", "Altruism"]
                      },
                      "direction": {
                        "type": "string",
                        "enum": ["HIGH", "MODERATE", "LOW"]
                      },
                      "confidence": { "type": "number" },
                      "evidence": { "type": "string" }
                    },
                    "required": ["facet", "direction", "confidence", "evidence"],
                    "additionalProperties": false
                  }
                },
                "relationship_readiness": {
                  "type": ["object", "null"],
                  "properties": {
                    "mating_context": { "type": ["string", "null"] },
                    "social_ratio": { "type": ["number", "null"] },
                    "evidence": { "type": ["string", "null"] }
                  },
                  "required": ["mating_context", "social_ratio", "evidence"],
                  "additionalProperties": false
                }
              },
              "required": ["neo_pi_r_facets", "hexaco_honesty_humility", "relationship_readiness"],
              "additionalProperties": false
            },
            "schwartz_values": {
              "type": "array",
              "items": {
                "type": "object",
                "properties": {
                  "value_name": {
                    "type": "string",
                    "enum": [
                      "SelfDirectionAction", "Stimulation", "Hedonism", "Achievement",
                      "PowerDominance", "PowerResources", "Face", "SecurityPersonal",
                      "SecuritySocietal", "Tradition", "ConformityRules", "ConformityInterpersonal",
                      "Humility", "BenevolenceDependability", "BenevolenceCaring",
                      "UniversalismConcern", "UniversalismNature", "UniversalismTolerance",
                      "SelfDirectionThought"
                    ]
                  },
                  "stance": {
                    "type": "string",
                    "enum": ["ATTAINED", "CONSTRAINED"]
                  },
                  "confidence": { "type": "number" },
                  "evidence": { "type": "string" }
                },
                "required": ["value_name", "stance", "confidence", "evidence"],
                "additionalProperties": false
              }
            },
            "cultural_capital": {
              "type": ["object", "null"],
              "properties": {
                "taste_vibe": {
                  "type": "object",
                  "properties": {
                    "aesthetic_craft": { "type": "number" },
                    "social_energy": { "type": "number" },
                    "status_luxury": { "type": "number" },
                    "omnivore_openness": { "type": "number" }
                  },
                  "required": ["aesthetic_craft", "social_energy", "status_luxury", "omnivore_openness"],
                  "additionalProperties": false
                },
                "habitus": {
                  "type": "string",
                  "enum": ["Highbrow", "Lowbrow", "CulturalOmnivore"]
                },
                "embodied_capital": {
                  "type": "array",
                  "items": { "type": "string" }
                },
                "institutionalized_capital": { "type": ["string", "null"] },
                "economic_signal": { "type": ["number", "null"] }
              },
              "required": ["taste_vibe", "habitus", "embodied_capital", "institutionalized_capital", "economic_signal"],
              "additionalProperties": false
            },
            "lifestyle_aio": {
              "type": "array",
              "items": {
                "type": "object",
                "properties": {
                  "category": {
                    "type": "string",
                    "enum": ["ACTIVITY", "INTEREST", "OPINION"]
                  },
                  "dimension": {
                    "type": ["string", "null"],
                    "enum": [
                      "Work", "Hobbies", "SocialEvents", "Vacations", "Entertainment", "ClubMembership", "CommunityActivity",
                      "Family", "Home", "Job", "CommunityInterest", "Recreation", "Fashion", "Food",
                      "Themselves", "SocialIssues", "Politics", "Business", "Economics", "Education", "Products",
                      null
                    ]
                  },
                  "raw_mention": { "type": "string" },
                  "ontology_path": {
                    "type": "array",
                    "items": { "type": "string" }
                  },
                  "vibe_vector": {
                    "type": ["object", "null"],
                    "properties": {
                      "aesthetic_craft": { "type": "number" },
                      "social_energy": { "type": "number" },
                      "status_luxury": { "type": "number" },
                      "omnivore_openness": { "type": "number" }
                    },
                    "required": ["aesthetic_craft", "social_energy", "status_luxury", "omnivore_openness"],
                    "additionalProperties": false
                  },
                  "evidence": { "type": "string" }
                },
                "required": ["category", "dimension", "raw_mention", "ontology_path", "vibe_vector", "evidence"],
                "additionalProperties": false
              }
            }
          },
          "required": [
            "display_name", "age", "gender", "country", "education", "occupation", "mbti",
            "traits", "gumo_triples", "psychometrics", "schwartz_values", "cultural_capital", "lifestyle_aio"
          ],
          "additionalProperties": false
        },
        "partner_preferences": {
          "type": "object",
          "properties": {
            "criteria": {
              "type": "array",
              "items": {
                "type": "object",
                "properties": {
                  "attribute": { "type": "string" },
                  "value": { "type": "string" },
                  "kind": { "type": "string", "enum": ["hard", "soft"] },
                  "weight": { "type": "number" },
                  "evidence": { "type": "string" },
                  "min": { "type": ["number", "null"] },
                  "max": { "type": ["number", "null"] },
                  "ism_category": {
                    "type": ["string", "null"],
                    "enum": ["WARMTH_TRUST", "VITALITY_ATTRACTIVENESS", "STATUS_RESOURCES", null]
                  },
                  "csajbok_factor": {
                    "type": ["string", "null"],
                    "enum": [
                      "Warmth", "Attractiveness", "Status", "Intellect", "Stability", "Passion", "Dominance",
                      "Hostile", "Ugly", "Loser", "BadHygiene", "Arrogant", "Overattaching", "Abusive",
                      "Gross", "Addicted", "Clingy", "Promiscuous", "Apathetic", "Unmotivated",
                      null
                    ]
                  },
                  "asymmetric_penalty_multiplier": { "type": ["number", "null"] },
                  "preferred_vibe": {
                    "type": ["object", "null"],
                    "properties": {
                      "aesthetic_craft": { "type": "number" },
                      "social_energy": { "type": "number" },
                      "status_luxury": { "type": "number" },
                      "omnivore_openness": { "type": "number" }
                    },
                    "required": ["aesthetic_craft", "social_energy", "status_luxury", "omnivore_openness"],
                    "additionalProperties": false
                  },
                  "ontology_path": {
                    "type": "array",
                    "items": { "type": "string" }
                  }
                },
                "required": [
                  "attribute", "value", "kind", "weight", "evidence", "min", "max",
                  "ism_category", "csajbok_factor", "asymmetric_penalty_multiplier",
                  "preferred_vibe", "ontology_path"
                ],
                "additionalProperties": false
              }
            },
            "ism_criteria": {
              "type": "array",
              "items": {
                "type": "object",
                "properties": {
                  "ism_category": {
                    "type": "string",
                    "enum": ["WARMTH_TRUST", "VITALITY_ATTRACTIVENESS", "STATUS_RESOURCES"]
                  },
                  "attribute_name": { "type": "string" },
                  "desired_value": { "type": "string" },
                  "importance_weight": { "type": "number" },
                  "evidence": { "type": "string" }
                },
                "required": ["ism_category", "attribute_name", "desired_value", "importance_weight", "evidence"],
                "additionalProperties": false
              }
            },
            "dealmakers": {
              "type": "array",
              "items": {
                "type": "object",
                "properties": {
                  "target_dimension": { "type": "string" },
                  "attribute_name": { "type": "string" },
                  "desired_value": { "type": "string" },
                  "filter_type": { "type": "string", "enum": ["HARD_DISQUALIFIER", "SOFT_DEALBREAKER", "SOFT_DEALMAKER"] },
                  "ism_category": {
                    "type": ["string", "null"],
                    "enum": ["WARMTH_TRUST", "VITALITY_ATTRACTIVENESS", "STATUS_RESOURCES", null]
                  },
                  "csajbok_factor": {
                    "type": ["string", "null"],
                    "enum": [
                      "Warmth", "Attractiveness", "Status", "Intellect", "Stability", "Passion", "Dominance",
                      "Hostile", "Ugly", "Loser", "BadHygiene", "Arrogant", "Overattaching", "Abusive",
                      "Gross", "Addicted", "Clingy", "Promiscuous", "Apathetic", "Unmotivated",
                      null
                    ]
                  },
                  "importance_weight": { "type": "number" },
                  "asymmetric_penalty_multiplier": { "type": "number" },
                  "ontology_path": {
                    "type": "array",
                    "items": { "type": "string" }
                  },
                  "preferred_vibe": {
                    "type": ["object", "null"],
                    "properties": {
                      "aesthetic_craft": { "type": "number" },
                      "social_energy": { "type": "number" },
                      "status_luxury": { "type": "number" },
                      "omnivore_openness": { "type": "number" }
                    },
                    "required": ["aesthetic_craft", "social_energy", "status_luxury", "omnivore_openness"],
                    "additionalProperties": false
                  },
                  "min_numeric": { "type": ["number", "null"] },
                  "max_numeric": { "type": ["number", "null"] },
                  "evidence": { "type": "string" }
                },
                "required": [
                  "target_dimension", "attribute_name", "desired_value", "filter_type",
                  "ism_category", "csajbok_factor", "importance_weight", "asymmetric_penalty_multiplier",
                  "ontology_path", "preferred_vibe", "min_numeric", "max_numeric", "evidence"
                ],
                "additionalProperties": false
              }
            },
            "dealbreakers": {
              "type": "array",
              "items": {
                "type": "object",
                "properties": {
                  "target_dimension": { "type": "string" },
                  "attribute_name": { "type": "string" },
                  "desired_value": { "type": "string" },
                  "filter_type": { "type": "string", "enum": ["HARD_DISQUALIFIER", "SOFT_DEALBREAKER", "SOFT_DEALMAKER"] },
                  "ism_category": {
                    "type": ["string", "null"],
                    "enum": ["WARMTH_TRUST", "VITALITY_ATTRACTIVENESS", "STATUS_RESOURCES", null]
                  },
                  "csajbok_factor": {
                    "type": ["string", "null"],
                    "enum": [
                      "Warmth", "Attractiveness", "Status", "Intellect", "Stability", "Passion", "Dominance",
                      "Hostile", "Ugly", "Loser", "BadHygiene", "Arrogant", "Overattaching", "Abusive",
                      "Gross", "Addicted", "Clingy", "Promiscuous", "Apathetic", "Unmotivated",
                      null
                    ]
                  },
                  "importance_weight": { "type": "number" },
                  "asymmetric_penalty_multiplier": { "type": "number" },
                  "ontology_path": {
                    "type": "array",
                    "items": { "type": "string" }
                  },
                  "preferred_vibe": {
                    "type": ["object", "null"],
                    "properties": {
                      "aesthetic_craft": { "type": "number" },
                      "social_energy": { "type": "number" },
                      "status_luxury": { "type": "number" },
                      "omnivore_openness": { "type": "number" }
                    },
                    "required": ["aesthetic_craft", "social_energy", "status_luxury", "omnivore_openness"],
                    "additionalProperties": false
                  },
                  "min_numeric": { "type": ["number", "null"] },
                  "max_numeric": { "type": ["number", "null"] },
                  "evidence": { "type": "string" }
                },
                "required": [
                  "target_dimension", "attribute_name", "desired_value", "filter_type",
                  "ism_category", "csajbok_factor", "importance_weight", "asymmetric_penalty_multiplier",
                  "ontology_path", "preferred_vibe", "min_numeric", "max_numeric", "evidence"
                ],
                "additionalProperties": false
              }
            },
            "hard_filters": {
              "type": ["object", "null"],
              "properties": {
                "target_gender": { "type": ["string", "null"], "enum": ["Male", "Female", "NonBinary", "Any", null] },
                "min_age": { "type": ["integer", "null"] },
                "max_age": { "type": ["integer", "null"] },
                "location": { "type": ["string", "null"] },
                "smoking": { "type": ["string", "null"], "enum": ["Never", "Socially", "Regularly", "Any", null] },
                "drinking": { "type": ["string", "null"], "enum": ["Never", "Socially", "Regularly", "Any", null] },
                "intent": { "type": ["string", "null"], "enum": ["SeriousRelationship", "Dating", "Casual", "Friendship", "Any", null] }
              },
              "required": ["target_gender", "min_age", "max_age", "location", "smoking", "drinking", "intent"],
              "additionalProperties": false
            }
          },
          "required": ["criteria", "ism_criteria", "dealmakers", "dealbreakers", "hard_filters"],
          "additionalProperties": false
        },
        "follow_up_questions": {
          "type": "array",
          "items": { "type": "string" },
          "maxItems": 2
        },
        "lifestyle_aspect_preview": { "type": ["string", "null"] },
        "personality_aspect_preview": { "type": ["string", "null"] }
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

### 5.2 Master System Prompt Template

The master system prompt in `ProviderPersonaAI::extract` should be updated to:

```markdown
You are the "Psychometric & Ontological User Profiling Engine" for an advanced reciprocal dating matching application.
Your mission is to parse two independent user narratives (`self_prompt` and `partner_prompt`) into a high-precision, structured JSON document adhering strictly to the 6-Layer Human Inference Taxonomy:
1. Layer 1: GUMO / UserML Situational Triples with Durability Tags (TRANSIENT, SITUATIONAL, PERSISTENT)
2. Layer 2: Psychometrics (30 NEO-PI-R Facets and HEXACO Honesty-Humility)
3. Layer 3: Schwartz 19 Refined Values with Attained vs Constrained Stance
4. Layer 4: AIO Psychographics & Bourdieu Cultural Capital with 4D Taste Vibe Vector
5. Layers 5 & 6: Mate Selection Criteria (ISM Dimensions, 7 Dealmakers, 7 Dealbreakers, 6 Red Flags)

CRITICAL INVARIANTS (ZERO-TOLERANCE RULES):
1. PREFERENCE OWNERSHIP SEPARATION:
   - `self_profile` entities MUST be extracted EXCLUSIVELY from `self_prompt`.
   - `partner_preferences` entities MUST be extracted EXCLUSIVELY from `partner_prompt`.
   - Under NO circumstances copy partner desires into self traits (e.g., if self_prompt says "I want a tall guy", the author is NOT tall; do NOT extract height for self).
   - If partner_prompt reveals personal info about the author (e.g., "Someone who loves cats like me"), DO NOT add "cats" to partner_preferences as a partner requirement if it is only a self-description.
2. VERBATIM EVIDENCE SUBSTRING MANDATE:
   - Every single entity, trait, facet, value, triple, and criterion MUST include an exact literal `evidence` substring found verbatim in its respective prompt.
   - Do NOT edit, summarize, fix typos, or paraphrase the evidence string. It must satisfy `source_text.contains(evidence)` verbatim.
3. NEGATION & DISLIKES:
   - Retain explicit negative preferences and avoidances (e.g. "ไม่สูบบุหรี่", "no smoking", "ไม่เอาคนดื่มหนัก").
   - For self avoidance traits, prefix `value` with "avoid:" (e.g. "avoid:smoking").
   - For partner dislikes, classify as "SOFT_DEALBREAKER" (asymmetric penalty multiplier 2.5–3.5) or "HARD_DISQUALIFIER" if imperative.
4. TAXONOMY NORMALIZATION:
   - Map lifestyle/beverage/hobby activities into 5-level ontology paths (e.g. ["lifestyle", "food_and_dining", "social_beverages", "wine", "natural_wine"]).
   - Score the 4D taste vibe vector [0.0–1.0]: `aesthetic_craft`, `social_energy`, `status_luxury`, `omnivore_openness`.
5. ADULTHOOD & DEMOGRAPHICS:
   - Minimum age is 18. Age must be backed by literal digits in the prompt.
   - Never speculate or infer income tier, medical conditions, religion, ethnicity, or sexual orientation. If unstated, leave as null.
   - Generate concise summaries for `lifestyle_aspect_preview` and `personality_aspect_preview`.
   - Produce up to 2 optional follow-up questions only if the profile is sparse.
```

---

### 5.3 Deterministic Fallback 6-Layer Extraction Specification (`demo_extract`)

In `backend/src/infrastructure/persona.rs`, `demo_extract` must be upgraded to construct a valid 6-layer `Persona`:

```rust
pub fn demo_extract(self_prompt: &str, partner_prompt: &str) -> Result<Persona, AppError> {
    // 1. Demographics & Baseline traits
    let (display_name, age, gender, country, education, occupation, mbti) = extract_demographics(self_prompt);
    let traits = demo_traits(self_prompt);

    // 2. Layer 1: GUMO Triples
    let mut gumo_triples = Vec::new();
    for t in &traits {
        let attr = t["attribute"].as_str().unwrap_or("hobby");
        let val = t["value"].as_str().unwrap_or("");
        let ev = t["evidence"].as_str().unwrap_or("");
        let aux = if val.starts_with("avoid:") {
            GumoAuxiliary::HasAvoidance
        } else if attr == "pet_affinity" {
            GumoAuxiliary::HasRole
        } else if matches!(val, "coffee" | "wine" | "natural wine" | "craft beer" | "running" | "gym") {
            GumoAuxiliary::HasHabit
        } else {
            GumoAuxiliary::HasInterest
        };
        gumo_triples.push(GumoTriple {
            auxiliary: aux,
            predicate_path: vec!["lifestyle".into(), attr.into(), val.into()],
            leaf_detail: Some(val.into()),
            intensity: RangeIntensity::High,
            durability: Durability::Situational,
            inference_type: InferenceType::Explicit,
            confidence: 1.0,
            evidence: ev.into(),
        });
    }

    // 3. Layer 2: Psychometrics (NEO-PI-R & HEXACO)
    let mut neo_facets = Vec::new();
    let mut hexaco_facets = Vec::new();
    if find_literal(self_prompt, "natural wine").is_some() || find_literal(self_prompt, "coffee").is_some() || find_literal(self_prompt, "ศิลปะ").is_some() {
        neo_facets.push(NeoFacetScore {
            domain: NeoDomain::Openness,
            facet: NeoFacet::Aesthetics,
            direction: FacetDirection::High,
            confidence: 0.9,
            evidence: if let Some((i, l)) = find_literal(self_prompt, "natural wine") { self_prompt[i..i+l].into() } else { "coffee".into() },
        });
    }
    if find_literal(self_prompt, "วิ่ง").is_some() || find_literal(self_prompt, "running").is_some() || find_literal(self_prompt, "gym").is_some() {
        neo_facets.push(NeoFacetScore {
            domain: NeoDomain::Conscientiousness,
            facet: NeoFacet::SelfDiscipline,
            direction: FacetDirection::High,
            confidence: 0.9,
            evidence: if let Some((i, l)) = find_literal(self_prompt, "วิ่ง") { self_prompt[i..i+l].into() } else { "running".into() },
        });
    }
    if find_literal(self_prompt, "จริงใจ").is_some() || find_literal(self_prompt, "เรียบง่าย").is_some() {
        hexaco_facets.push(HexacoFacetScore {
            facet: HexacoFacet::Sincerity,
            direction: FacetDirection::High,
            confidence: 0.9,
            evidence: if let Some((i, l)) = find_literal(self_prompt, "จริงใจ") { self_prompt[i..i+l].into() } else { "เรียบง่าย".into() },
        });
    }

    // 4. Layer 3: Schwartz 19 Refined Values
    let mut schwartz_values = Vec::new();
    if find_literal(self_prompt, "รักอิสระ").is_some() || find_literal(self_prompt, "independent").is_some() {
        schwartz_values.push(SchwartzValueScore {
            value_name: SchwartzValueType::SelfDirectionThought,
            stance: ValueStance::Attained,
            confidence: 0.9,
            evidence: if let Some((i, l)) = find_literal(self_prompt, "รักอิสระ") { self_prompt[i..i+l].into() } else { "independent".into() },
        });
    }
    if find_literal(self_prompt, "วิ่ง").is_some() || find_literal(self_prompt, "สุขภาพ").is_some() {
        schwartz_values.push(SchwartzValueScore {
            value_name: SchwartzValueType::SecurityPersonal,
            stance: ValueStance::Attained,
            confidence: 0.9,
            evidence: if let Some((i, l)) = find_literal(self_prompt, "วิ่ง") { self_prompt[i..i+l].into() } else { "สุขภาพ".into() },
        });
    }

    // 5. Layer 4: Cultural Capital & AIO
    let mut lifestyle_aio = Vec::new();
    for t in &traits {
        let val = t["value"].as_str().unwrap_or("");
        let ev = t["evidence"].as_str().unwrap_or("");
        lifestyle_aio.push(AioItem {
            category: AioCategory::Activity,
            dimension: Some(AioDimension::Hobbies),
            raw_mention: val.into(),
            ontology_path: vec!["lifestyle".into(), "hobbies".into(), val.into()],
            vibe_vector: Some(TasteVibeVector {
                aesthetic_craft: 0.85,
                social_energy: 0.30,
                status_luxury: 0.40,
                omnivore_openness: 0.85,
            }),
            evidence: ev.into(),
        });
    }

    let cultural_capital = CulturalCapitalProfile {
        taste_vibe: TasteVibeVector {
            aesthetic_craft: 0.80,
            social_energy: 0.35,
            status_luxury: 0.40,
            omnivore_openness: 0.85,
        },
        habitus: HabitusDisposition::CulturalOmnivore,
        embodied_capital: vec!["craft beverage appreciation".into()],
        institutionalized_capital: education.clone(),
        economic_signal: Some(0.50),
    };

    // 6. Layers 5 & 6: Partner Preferences (Criteria, ISM, Dealmakers, Dealbreakers, Hard Filters)
    let criteria = extract_demo_criteria(partner_prompt);
    let mut ism_criteria = Vec::new();
    let mut dealmakers = Vec::new();
    let mut dealbreakers = Vec::new();

    for c in &criteria {
        let attr = c["attribute"].as_str().unwrap_or("");
        let val = c["value"].as_str().unwrap_or("");
        let kind = c["kind"].as_str().unwrap_or("soft");
        let ev = c["evidence"].as_str().unwrap_or("");
        let is_hard = kind == "hard";

        if val.starts_with("avoid:") || ["smoking", "alcohol"].contains(&attr) && is_hard {
            dealbreakers.push(MateCriterion {
                target_dimension: "LifestyleAio".into(),
                attribute_name: attr.into(),
                desired_value: val.into(),
                filter_type: if is_hard { FilterSeverity::HardDisqualifier } else { FilterSeverity::SoftDealbreaker },
                ism_category: Some(IsmCategory::VitalityAttractiveness),
                csajbok_factor: Some(CsajbokFactor::Addicted),
                importance_weight: 1.0,
                asymmetric_penalty_multiplier: 3.5,
                ontology_path: vec!["lifestyle".into(), attr.into()],
                preferred_vibe: None,
                min_numeric: None,
                max_numeric: None,
                evidence: ev.into(),
            });
        } else {
            dealmakers.push(MateCriterion {
                target_dimension: "LifestyleAio".into(),
                attribute_name: attr.into(),
                desired_value: val.into(),
                filter_type: if is_hard { FilterSeverity::HardDisqualifier } else { FilterSeverity::SoftDealmaker },
                ism_category: Some(IsmCategory::WarmthTrust),
                csajbok_factor: Some(CsajbokFactor::Warmth),
                importance_weight: 1.0,
                asymmetric_penalty_multiplier: 1.0,
                ontology_path: vec!["lifestyle".into(), attr.into(), val.into()],
                preferred_vibe: None,
                min_numeric: c.get("min").and_then(|v| v.as_f64()),
                max_numeric: c.get("max").and_then(|v| v.as_f64()),
                evidence: ev.into(),
            });
            ism_criteria.push(IsmCriterion {
                ism_category: IsmCategory::WarmthTrust,
                attribute_name: attr.into(),
                desired_value: val.into(),
                importance_weight: 1.0,
                evidence: ev.into(),
            });
        }
    }

    let hard_filters = crate::domain::rag_chunks::extract_hard_filter_metadata(&Persona {
        schema_version: 2,
        self_profile: SelfProfile { display_name, age, gender, country, education, occupation, mbti, traits: vec![], ..Default::default() },
        partner_preferences: PartnerPreferences { criteria: serde_json::from_value(json!(criteria)).unwrap_or_default(), ..Default::default() },
        ..Default::default()
    });

    Ok(Persona {
        schema_version: 2,
        self_profile: SelfProfile {
            display_name,
            age,
            gender,
            country,
            education,
            occupation,
            mbti,
            traits: serde_json::from_value(json!(traits)).unwrap_or_default(),
            gumo_triples,
            psychometrics: Some(PsychometricsProfile {
                neo_pi_r_facets: neo_facets,
                hexaco_honesty_humility: hexaco_facets,
                relationship_readiness: None,
            }),
            schwartz_values,
            cultural_capital: Some(cultural_capital),
            lifestyle_aio,
        },
        partner_preferences: PartnerPreferences {
            criteria: serde_json::from_value(json!(criteria)).unwrap_or_default(),
            ism_criteria,
            dealmakers,
            dealbreakers,
            hard_filters: Some(hard_filters),
        },
        follow_up_questions: vec![],
        lifestyle_aspect_preview: Some("Active lifestyle, enjoys specialty beverages, outdoor activities and pets".into()),
        personality_aspect_preview: Some("High aesthetic appreciation, disciplined, sincere and open-minded".into()),
    })
}
```

---

### 5.4 QueryPlanner Upgrade Specification (`backend/src/application/query_planner.rs`)

`QueryPlanner` should be extended with:
1. `plan_from_persona(&self, persona: &Persona) -> QueryPlan`:
   - Translates structured criteria, dealmakers, and dealbreakers into 4 aspect queries:
     * `ChunkAspect::LifestyleHobbies`: Formatted from partner criteria regarding hobbies, pets, activities, food, and beverage + expanded hashtag synonyms.
     * `ChunkAspect::PersonalityValues`: Formatted from partner desired psychometrics, Schwartz values, and habitus expectations.
     * `ChunkAspect::IdealPartnerCriteria`: Formatted using the **seeker's own self-profile summary** (from `persona.to_user_profile_input()`) as the reverse perspective query against candidate's Chunk 3.
     * `ChunkAspect::SynthesizedPersonaTags`: Formatted from the partner preference tag cloud.
   - Computes dynamic weights:
     * Increases `PersonalityValues` weight to $0.35$ (and lowers `LifestyleHobbies` to $0.25$) when value/personality criteria exceed hobby criteria.
   - Extracts `HardFilterMetadata` from `persona.partner_preferences.hard_filters`.

2. Expanded Hashtag Synonym Map:
   Add mappings for:
   - Natural Wine: `vec!["#naturalwine", "#lowintervention", "#ไวน์ธรรมชาติ", "#wine"]`
   - Craft Beer: `vec!["#craftbeer", "#คราฟต์เบียร์", "#ipa", "#microbrewery"]`
   - Specialty Coffee: `vec!["#specialtycoffee", "#slowbar", "#กาแฟดริป", "#coffeelover"]`
   - Marathon / Running: `vec!["#running", "#marathon", "#วิ่ง", "#cityrun"]`
   - Art / Gallery: `vec!["#artgallery", "#หอศิลป์", "#exhibition", "#museumhopping"]`
   - Independent / Mindset: `vec!["#independent", "#รักอิสระ", "#growthmindset", "#worklifebalance"]`

---

## 6. Verification Method

### 6.1 Verification Commands
To verify the upgraded pipeline:

1. **Verify Backend Rust Tests**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --lib
   ```
   *Expected Result*: All unit tests pass, verifying schema serialization, deserialization into `Persona`, preference ownership validation, and `QueryPlanner::plan_from_persona`.

2. **Verify Two-Prompt Flow Integration Suite**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test two_prompt_flow
   ```
   *Expected Result*: All tests pass, validating that `/v2/persona/extract` and `/v2/persona/confirm` succeed with the 6-layer `schema_version: 2` payload.

3. **Verify RAG Recall Benchmark**:
   ```bash
   cargo test --manifest-path backend/Cargo.toml --test rag_recall_benchmark
   ```
   *Expected Result*: Passes with benchmark recall $\ge 90\%$.

### 6.2 Invalidation Conditions
This analysis and specification are invalidated if:
1. The OpenAI Structured Outputs JSON schema uses property names that do not match the M1 Rust domain struct field names (`lifestyle_aio`, `ism_criteria`, `dealmakers`, `dealbreakers`, `hard_filters`).
2. An extracted self-profile attribute contains evidence appearing exclusively in `partner_prompt` and is accepted by `validate_persona`.
3. The LLM extraction pipeline fails to produce literal source evidence substrings for extracted items.
4. `QueryPlanner` fails to produce exactly 4 multi-aspect sub-queries corresponding to `ChunkAspect::LifestyleHobbies`, `ChunkAspect::PersonalityValues`, `ChunkAspect::IdealPartnerCriteria`, and `ChunkAspect::SynthesizedPersonaTags`.
