//! Evidence ownership, normalization and schema validation.
use super::*;
pub(super) fn allowed(attribute: &str) -> bool {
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
        || lower.contains("caste")
        || lower.contains("medical")
        || lower.contains("disease")
        || lower.contains("sexual_orientation")
    {
        return false;
    }
    true
}
pub(super) fn clean(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Gender is a closed identity enum that must gate eligibility by exact canonical equality.
/// The extractor sometimes emits a concrete gender requirement as a discovered
/// dealbreaker/dealmaker instead of a hard criterion. That path scores gender with fuzzy
/// semantic similarity (embeddings rate "female"~"male" as related) and only penalizes a
/// mismatch instead of excluding, so opposite-gender candidates leak through and the
/// retrieval gender filter never engages. Promote a concrete male/female/non-binary
/// requirement into a hard criterion so the exact-equality gate and the gender pool filter
/// both apply. This honors the user's stated requirement; a flexible/"any" gender stays
/// unconstrained. Idempotent: an existing gender criterion wins and duplicate gender nodes
/// are dropped so they cannot fuzzy-match alongside the hard gate.
pub fn promote_gender_requirement(prefs: &mut PartnerPreferences) {
    let is_gender = |a: &DiscoveredAttribute| {
        a.dimension.eq_ignore_ascii_case("gender")
            || a.label.eq_ignore_ascii_case("gender")
            || a.label.eq_ignore_ascii_case("เพศ")
            || a.label.eq_ignore_ascii_case("เพศที่มองหา")
    };
    if prefs
        .criteria
        .iter()
        .any(|c| c.attribute.eq_ignore_ascii_case("gender"))
    {
        prefs.discovered_attributes.retain(|a| !is_gender(a));
        return;
    }
    let mut promoted: Option<Criterion> = None;
    prefs.discovered_attributes.retain(|a| {
        if !is_gender(a) {
            return true;
        }
        let canonical = normalize_value("gender", &a.value);
        let concrete = matches!(canonical.as_str(), "male" | "female" | "non-binary");
        let requirement = matches!(
            a.filter_type,
            AttributeFilterType::Dealbreaker | AttributeFilterType::Dealmaker
        );
        if concrete && requirement && promoted.is_none() {
            promoted = Some(Criterion {
                attribute: "gender".into(),
                value: canonical,
                kind: "hard".into(),
                weight: 1.0,
                evidence: a.evidence.clone(),
                ..Default::default()
            });
            return false;
        }
        true
    });
    if let Some(c) = promoted {
        prefs.criteria.push(c);
    }
}

/// A small auditable alias set, not an inferred psychological or social classification.
pub fn normalize_value(attribute: &str, value: &str) -> String {
    let v = clean(value);
    match (attribute, v.as_str()) {
        (
            "gender",
            "woman"
            | "women"
            | "female"
            | "girl"
            | "girls"
            | "lady"
            | "ladies"
            | "ผู้หญิง"
            | "หญิง"
            | "ผญ"
            | "สาว"
            | "สาวๆ",
        ) => "female".into(),
        (
            "gender",
            "man" | "men" | "male" | "guy" | "guys" | "boy" | "boys" | "ผู้ชาย" | "ชาย" | "ผช"
            | "หนุ่ม" | "หนุ่มๆ",
        ) => "male".into(),
        ("gender", "nonbinary" | "non binary" | "นอนไบนารี") => {
            "non-binary".into()
        }
        ("country", "ไทย" | "ประเทศไทย" | "thailand" | "thai") => {
            "thailand".into()
        }
        ("country", "ญี่ปุ่น" | "ประเทศญี่ปุ่น" | "japan") => {
            "japan".into()
        }
        ("country", "สิงคโปร์" | "singapore") => "singapore".into(),
        ("country", "usa" | "us" | "america" | "united states" | "อเมริกา" | "สหรัฐอเมริกา") => {
            "united states".into()
        }
        (
            "smoking",
            "no"
            | "never"
            | "non-smoker"
            | "nonsmoker"
            | "non smoker"
            | "ไม่สูบ"
            | "ไม่สูบบุหรี่"
            | "ไม่เอาคนสูบบุหรี่"
            | "ไม่เอาคนสูบ"
            | "no smokers",
        ) => "never".into(),
        ("smoking", "yes" | "smoker" | "สูบบุหรี่" | "สูบ") => "yes".into(),
        ("drinking", "no" | "never" | "ไม่ดื่ม" | "ไม่ดื่มเหล้า" | "ไม่ดื่มแอลกอฮอล์" | "sober") => {
            "never".into()
        }
        (
            "relationship_goal",
            "serious" | "long term" | "long-term" | "จริงจัง" | "ความสัมพันธ์จริงจัง",
        ) => "long_term".into(),
        (_, "cat" | "cats" | "แมว" | "รักแมว" | "เลี้ยงแมว" | "cat lover" | "love cats") => {
            "cat".into()
        }
        (_, "dog" | "dogs" | "หมา" | "สุนัข" | "รักหมา" | "เลี้ยงหมา" | "dog lover" | "love dogs") => {
            "dog".into()
        }
        (_, "pets" | "pet" | "animals" | "สัตว์เลี้ยง" | "รักสัตว์" | "pet lover") => {
            "pets".into()
        }
        (_, "wine" | "ไวน์" | "ดื่มไวน์") => "wine".into(),
        (_, "beer" | "เบียร์" | "ดื่มเบียร์") => "beer".into(),
        (_, "craft beer" | "คราฟต์เบียร์" | "craft ipa") => {
            "craft_beer".into()
        }
        (_, "natural wine" | "ไวน์ธรรมชาติ") => "natural_wine".into(),
        (
            _,
            "liquor"
            | "เหล้า"
            | "กินเหล้า"
            | "ดื่มเหล้า"
            | "ดื่มแอลกอฮอล์"
            | "spirits"
            | "whiskey"
            | "whisky"
            | "alcohol",
        ) => "alcohol_general".into(),
        (_, "coffee" | "กาแฟ" | "กาแฟดริป" | "drip coffee") => {
            "coffee".into()
        }
        (_, "running" | "run" | "วิ่ง" | "วิ่งมาราธอน") => {
            "running".into()
        }
        (_, "gym" | "weight training" | "เวท" | "เข้ายิม" | "ยิม") => {
            "gym".into()
        }
        (_, "sports" | "sport" | "exercise" | "กีฬา" | "เล่นกีฬา" | "ออกกำลังกาย") => {
            "sports".into()
        }
        (_, "hiking" | "เดินป่า") => "hiking".into(),
        (_, "reading" | "อ่านหนังสือ") => "reading".into(),
        (_, "cooking" | "ทำอาหาร") => "cooking".into(),
        _ => v,
    }
}
/// Paths are server-owned. LLM-provided graph paths never affect scores.
pub fn ontology_path(value: &str) -> Vec<String> {
    let parts: &[&str] = match normalize_value("hobby", value).as_str() {
        "pets" => &["Lifestyle", "PetsAndNature", "CompanionAnimals"],
        "cat" => &["Lifestyle", "PetsAndNature", "CompanionAnimals", "Cat"],
        "dog" => &["Lifestyle", "PetsAndNature", "CompanionAnimals", "Dog"],
        "wine" => &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol", "Wine"],
        "natural_wine" => &[
            "Lifestyle",
            "FoodAndDining",
            "Beverages",
            "Alcohol",
            "Wine",
            "NaturalWine",
        ],
        "beer" => &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol", "Beer"],
        "craft_beer" => &[
            "Lifestyle",
            "FoodAndDining",
            "Beverages",
            "Alcohol",
            "Beer",
            "CraftBeer",
        ],
        "alcohol_general" => &["Lifestyle", "FoodAndDining", "Beverages", "Alcohol"],
        "coffee" => &[
            "Lifestyle",
            "FoodAndDining",
            "Beverages",
            "NonAlcohol",
            "Coffee",
        ],
        "cooking" => &["Lifestyle", "FoodAndDining", "Cooking"],
        "sports" => &["Lifestyle", "Sports"],
        "running" => &["Lifestyle", "Sports", "Endurance", "Running"],
        "gym" => &["Lifestyle", "Sports", "Strength", "Gym"],
        "hiking" => &["Lifestyle", "TravelAndOutdoors", "Nature", "Hiking"],
        "reading" => &["Lifestyle", "HomeAndIntellectual", "Reading"],
        _ => &[],
    };
    parts.iter().map(|s| (*s).into()).collect()
}
pub fn wu_palmer(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let depth = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    if depth <= 1 {
        return 0.0;
    }
    2.0 * depth as f64 / (a.len() + b.len()) as f64
}

/// Dual-Layer Relatedness: 0.60 * Sim_WP(path_a, path_b) + 0.40 * cos(v_A, v_B)
pub fn dual_layer_relatedness(
    path_a: &[String],
    vibe_a: Option<&TasteVibeVector>,
    path_b: &[String],
    vibe_b: Option<&TasteVibeVector>,
    alpha: Option<f64>,
) -> f64 {
    let wp = wu_palmer(path_a, path_b);
    match (vibe_a, vibe_b) {
        (Some(va), Some(vb)) => TasteVibeVector::dual_layer_relatedness(wp, va, vb, alpha),
        _ => wp,
    }
}

pub fn source_has(source: &str, fragment: &str) -> bool {
    let source = source.to_lowercase();
    let fragment = fragment.trim().to_lowercase();
    if fragment.is_empty() {
        return false;
    }
    source.match_indices(&fragment).any(|(start, _)| {
        let end = start + fragment.len();
        // English tokens require boundaries (male must not match female).
        let left_ok = !fragment
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
            || start == 0
            || !source[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric());
        let right_ok = !fragment
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric())
            || end == source.len()
            || !source[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric());
        left_ok && right_ok
    })
}
/// Whether a value/quote pair can be checked without a translation model.
pub fn lexically_grounded(attribute: &str, value: &str, evidence: &str) -> bool {
    value_supported(attribute, value, evidence, &LexicalMatcher)
}
pub(super) fn value_supported(
    attribute: &str,
    value: &str,
    evidence: &str,
    matcher: &dyn SemanticMatcher,
) -> bool {
    let value = value.strip_prefix("avoid:").unwrap_or(value);
    if scalar_supported(attribute, value, evidence) {
        return true;
    }
    if source_has(evidence, value) || source_has(value, evidence) {
        return true;
    }
    let ev_clean = clean(evidence);
    let val_clean = clean(value);
    if lexical_similarity(&ev_clean, &val_clean) >= 0.6 {
        return true;
    }
    let ev_words: Vec<&str> = ev_clean
        .split_whitespace()
        .filter(|w| w.len() >= 3)
        .collect();
    let val_words: Vec<&str> = val_clean
        .split_whitespace()
        .filter(|w| w.len() >= 3)
        .collect();
    if ev_words.iter().any(|ew| {
        val_words
            .iter()
            .any(|vw| ew == vw || ew.contains(vw) || vw.contains(ew))
    }) {
        return true;
    }
    // Open-vocabulary grounding through the semantic matcher (dense multilingual
    // embeddings fused with lexical overlap), never a fixed synonym table. The
    // extractor emits canonical English values against verbatim source evidence
    // ("baking" vs "ชอบทำขนม", "anime" vs "อนิเมะ"); only a cross-language model
    // can ground that generally, which is why a hardcoded alias list cannot work.
    // Evidence ownership is already enforced above, so 0.5 accepts genuine
    // translation pairs while still rejecting values unrelated to the quote.
    matcher.similarity(&val_clean, &ev_clean) >= 0.5
}
pub(super) fn scalar_supported(attribute: &str, value: &str, source: &str) -> bool {
    if source_has(source, value) {
        return true;
    }
    // Alias normalization is allowed only when a literal equivalent occurs in this input.
    let aliases: &[&str] = match attribute {
        "gender" => &[
            "female",
            "woman",
            "women",
            "girl",
            "girls",
            "lady",
            "ladies",
            "male",
            "man",
            "men",
            "guy",
            "guys",
            "boy",
            "boys",
            "ผู้หญิง",
            "ผู้ชาย",
            "หญิง",
            "ชาย",
            "ผญ",
            "ผช",
            "สาว",
            "สาวๆ",
            "หนุ่ม",
            "หนุ่มๆ",
            "non-binary",
            "นอนไบนารี",
        ],
        "country" => &[
            "Thailand",
            "ไทย",
            "ประเทศไทย",
            "Japan",
            "ญี่ปุ่น",
            "Singapore",
            "สิงคโปร์",
            "United States",
            "USA",
            "อเมริกา",
        ],
        _ => &[],
    };
    aliases.iter().any(|a| {
        source_has(source, a) && normalize_value(attribute, a) == normalize_value(attribute, value)
    })
}
pub(super) fn contains_age(source: &str, age: u32) -> bool {
    let age = age.to_string();
    source
        .split(|c: char| !c.is_ascii_digit())
        .any(|word| word == age)
}
/// Reject fabricated evidence/ownership rather than silently accepting provider output.
/// Pure lexical grounding by default; production injects a dense-backed matcher so
/// cross-language trait values are grounded semantically rather than by alias list.
pub fn validate_persona(
    persona: &mut Persona,
    self_prompt: &str,
    partner_prompt: &str,
) -> Result<(), String> {
    validate_persona_with_matcher(persona, self_prompt, partner_prompt, &LexicalMatcher)
}

pub fn validate_persona_with_matcher(
    persona: &mut Persona,
    self_prompt: &str,
    partner_prompt: &str,
    matcher: &dyn SemanticMatcher,
) -> Result<(), String> {
    if let Some(analysis) = &persona.analysis {
        if analysis.self_summary.trim().is_empty()
            || analysis.self_summary.chars().count() > 2500
            || analysis.partner_summary.chars().count() > 2500
            || analysis.personality_observations.len() > 8
            || analysis.unknowns.len() > 12
            || (partner_prompt.trim().is_empty() && !analysis.partner_summary.trim().is_empty())
        {
            return Err("Invalid or unbounded persona summary".into());
        }
        for observation in &analysis.personality_observations {
            if observation.trait_key.trim().is_empty()
                || observation.trait_key.len() > 100
                || observation.interpretation.trim().is_empty()
                || observation.interpretation.chars().count() > 1000
                || observation.alternative_explanation.chars().count() > 1000
                || !matches!(observation.basis.as_str(), "explicit" | "inferred")
                || !matches!(observation.uncertainty.as_str(), "low" | "medium" | "high")
                || observation.evidence.is_empty()
                || observation.evidence.len() > 4
                || observation.evidence.iter().any(|quote| {
                    quote.trim().is_empty()
                        || quote.chars().count() > 600
                        || !self_prompt.contains(quote)
                })
            {
                return Err(
                    "Personality observations require bounded self-story evidence and uncertainty"
                        .into(),
                );
            }
        }
    }
    if !(1..=3).contains(&persona.schema_version) {
        return Err("Unsupported persona schema version".into());
    }
    if self_prompt.trim().is_empty()
        || self_prompt.chars().count() > 6000
        || partner_prompt.chars().count() > 6000
    {
        return Err("Both narratives must contain 1–6000 characters".into());
    }
    if partner_prompt.trim().is_empty()
        && (!persona.partner_preferences.criteria.is_empty()
            || !persona.partner_preferences.discovered_attributes.is_empty()
            || !persona.partner_preferences.ism_criteria.is_empty()
            || !persona.partner_preferences.dealmakers.is_empty()
            || !persona.partner_preferences.dealbreakers.is_empty()
            || persona
                .partner_preferences
                .hard_filters
                .as_ref()
                .is_some_and(|f| {
                    f.target_gender.is_some()
                        || f.min_age.is_some()
                        || f.max_age.is_some()
                        || f.location.is_some()
                        || f.smoking.is_some()
                        || f.drinking.is_some()
                        || f.intent.is_some()
                }))
    {
        return Err("Missing partner story must not create invented preferences".into());
    }
    if persona.self_profile.traits.len() > 64
        || persona.self_profile.gumo_triples.len() > 64
        || persona.self_profile.schwartz_values.len() > 32
        || persona.self_profile.lifestyle_aio.len() > 64
        || persona.partner_preferences.criteria.len() > 32
        || persona.partner_preferences.ism_criteria.len() > 32
        || persona.partner_preferences.dealmakers.len() > 32
        || persona.partner_preferences.dealbreakers.len() > 32
        || persona.follow_up_questions.len() > 2
    {
        return Err("Extraction exceeded bounded profile limits".into());
    }
    if let Some(age) = persona.self_profile.age {
        if !(18..=120).contains(&age) || !contains_age(self_prompt, age) {
            return Err("Age must be explicitly stated in the self narrative and be 18–120".into());
        }
    }
    let p = &mut persona.self_profile;
    for (attribute, value) in [
        ("display_name", &mut p.display_name),
        ("gender", &mut p.gender),
        ("country", &mut p.country),
        ("education", &mut p.education),
        ("occupation", &mut p.occupation),
        ("mbti", &mut p.mbti),
    ] {
        if let Some(text) = value {
            if text.trim().is_empty()
                || text.chars().count() > 200
                || !scalar_supported(attribute, text, self_prompt)
            {
                return Err(format!(
                    "{attribute} needs literal evidence from the self narrative"
                ));
            }
            *text = if matches!(attribute, "gender" | "country") {
                normalize_value(attribute, text)
            } else {
                text.trim().to_owned()
            };
            if attribute == "mbti" {
                *text = text.to_uppercase();
                let letters: Vec<char> = text.chars().collect();
                if letters.len() != 4
                    || !"IE".contains(letters[0])
                    || !"NS".contains(letters[1])
                    || !"FT".contains(letters[2])
                    || !"JP".contains(letters[3])
                {
                    return Err("MBTI must be a self-reported four-letter type".into());
                }
            }
        }
    }
    // Open-ended discovered attributes validation (Self)
    for attr in &p.discovered_attributes {
        if !allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension))
        {
            return Err("Prohibited sensitive or inferred attribute".into());
        }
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

    for t in &mut p.traits {
        t.attribute = clean(&t.attribute);
        if !allowed(&t.attribute) {
            return Err("Unsupported trait attribute".into());
        }
        if source_has(partner_prompt, &t.evidence) && !source_has(self_prompt, &t.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        if t.value.trim().is_empty()
            || t.value.chars().count() > 200
            || !source_has(self_prompt, &t.evidence)
            || !t.confidence.is_finite()
            || !(0.0..=1.0).contains(&t.confidence)
        {
            return Err(
                "Trait requires bounded confidence and evidence owned by the self narrative".into(),
            );
        }
        if t.evidence.chars().count() > 600 {
            return Err("Trait evidence is too long".into());
        }
        if !value_supported(&t.attribute, &t.value, &t.evidence, matcher) {
            return Err("Trait value needs explicit support in its quoted evidence".into());
        }
        // Prevent canonical positive tags from being assigned to obvious explicit negation.
        let ev = clean(&t.evidence);
        let negative = [
            "ไม่ชอบ",
            "ไม่รัก",
            "ไม่เลี้ยง",
            "เกลียด",
            "do not like",
            "don't like",
            "dislike",
            "hate ",
            "not a fan",
        ]
        .iter()
        .any(|s| ev.contains(s));
        if negative && !t.value.starts_with("avoid:") {
            return Err("Negated traits must preserve avoid: polarity".into());
        }
        // Keep the evidence-backed literal value. Validation runs again downstream
        // (extract use case), so rewriting it to a canonical tag here would leave a
        // value the demo grounding oracle cannot re-support against the same quote.
        // Scoring canonicalizes both sides itself; ontology paths stay server-owned.
        t.ontology_path = ontology_path(&t.value);
    }

    // Layer 1: GUMO Triples Validation
    for g in &p.gumo_triples {
        if source_has(partner_prompt, &g.evidence) && !source_has(self_prompt, &g.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        if !source_has(self_prompt, &g.evidence) {
            return Err("GUMO triple requires evidence owned by the self narrative".into());
        }
        if g.evidence.chars().count() > 600 {
            return Err("GUMO triple evidence is too long".into());
        }
        if !g.confidence.is_finite() || !(0.0..=1.0).contains(&g.confidence) {
            return Err("GUMO triple confidence must be between 0.0 and 1.0".into());
        }
    }

    // Layer 2: Psychometrics Validation
    if let Some(ref psych) = p.psychometrics {
        for f in &psych.neo_pi_r_facets {
            if source_has(partner_prompt, &f.evidence) && !source_has(self_prompt, &f.evidence) {
                return Err("Preference ownership violation: partner narrative evidence found in self profile".into());
            }
            if !source_has(self_prompt, &f.evidence) {
                return Err("NEO facet requires evidence owned by the self narrative".into());
            }
            if f.evidence.chars().count() > 600 {
                return Err("NEO facet evidence is too long".into());
            }
            if !f.confidence.is_finite() || !(0.0..=1.0).contains(&f.confidence) {
                return Err("NEO facet confidence must be between 0.0 and 1.0".into());
            }
        }
        for h in &psych.hexaco_honesty_humility {
            if source_has(partner_prompt, &h.evidence) && !source_has(self_prompt, &h.evidence) {
                return Err("Preference ownership violation: partner narrative evidence found in self profile".into());
            }
            if !source_has(self_prompt, &h.evidence) {
                return Err("HEXACO facet requires evidence owned by the self narrative".into());
            }
            if h.evidence.chars().count() > 600 {
                return Err("HEXACO facet evidence is too long".into());
            }
            if !h.confidence.is_finite() || !(0.0..=1.0).contains(&h.confidence) {
                return Err("HEXACO facet confidence must be between 0.0 and 1.0".into());
            }
        }
        if let Some(ref readiness) = psych.relationship_readiness {
            if let Some(ref ev) = readiness.evidence {
                if source_has(partner_prompt, ev) && !source_has(self_prompt, ev) {
                    return Err("Preference ownership violation: partner narrative evidence found in self profile".into());
                }
                if !source_has(self_prompt, ev) {
                    return Err(
                        "Relationship readiness requires evidence owned by the self narrative"
                            .into(),
                    );
                }
            }
        }
    }

    // Layer 3: Schwartz Values Validation
    for v in &p.schwartz_values {
        if source_has(partner_prompt, &v.evidence) && !source_has(self_prompt, &v.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        if !source_has(self_prompt, &v.evidence) {
            return Err("Schwartz value requires evidence owned by the self narrative".into());
        }
        if v.evidence.chars().count() > 600 {
            return Err("Schwartz value evidence is too long".into());
        }
        if !v.confidence.is_finite() || !(0.0..=1.0).contains(&v.confidence) {
            return Err("Schwartz value confidence must be between 0.0 and 1.0".into());
        }
    }

    // Layer 4: AIO Lifestyle Validation
    for a in &mut p.lifestyle_aio {
        if source_has(partner_prompt, &a.evidence) && !source_has(self_prompt, &a.evidence) {
            return Err(
                "Preference ownership violation: partner narrative evidence found in self profile"
                    .into(),
            );
        }
        if !source_has(self_prompt, &a.evidence) {
            return Err("AIO item requires evidence owned by the self narrative".into());
        }
        if a.evidence.chars().count() > 600 {
            return Err("AIO item evidence is too long".into());
        }
        if a.ontology_path.is_empty() {
            a.ontology_path = ontology_path(&a.raw_mention);
        }
    }

    // Open-ended discovered attributes validation (Partner)
    for attr in &persona.partner_preferences.discovered_attributes {
        if !allowed(&attr.label) || (!attr.dimension.trim().is_empty() && !allowed(&attr.dimension))
        {
            return Err("Prohibited sensitive or inferred attribute".into());
        }
        if source_has(self_prompt, &attr.evidence) && !source_has(partner_prompt, &attr.evidence) {
            return Err(
                "Preference ownership violation: self narrative evidence found in partner preferences"
                    .into(),
            );
        }
        if !attr.evidence.is_empty() && !source_has(partner_prompt, &attr.evidence) {
            return Err(
                "Criteria require allowed attributes, finite weights and evidence owned by the partner narrative".into(),
            );
        }
        if attr.evidence.chars().count() > 600 {
            return Err("Criterion evidence is too long".into());
        }
        if !attr.confidence.is_finite() || !(0.0..=1.0).contains(&attr.confidence) {
            return Err(
                "Criteria require allowed attributes, finite weights and evidence owned by the partner narrative".into(),
            );
        }
        if attr.value.trim().is_empty() || attr.label.trim().is_empty() {
            return Err("Discovered attribute requires non-empty label and value".into());
        }
    }

    // Baseline Partner Criteria Validation
    for c in &mut persona.partner_preferences.criteria {
        c.attribute = clean(&c.attribute);
        c.kind = clean(&c.kind);
        if !allowed(&c.attribute)
            || !matches!(c.kind.as_str(), "hard" | "soft")
            || !c.weight.is_finite()
            || c.weight <= 0.0
            || c.weight > 1.0
            || c.evidence.chars().count() > 600
            || c.value.chars().count() > 200
        {
            return Err("Criteria require allowed attributes, finite weights and evidence owned by the partner narrative".into());
        }
        if source_has(self_prompt, &c.evidence) && !source_has(partner_prompt, &c.evidence) {
            return Err("Preference ownership violation: self narrative evidence found in partner preferences".into());
        }
        if !source_has(partner_prompt, &c.evidence) {
            return Err("Criteria require allowed attributes, finite weights and evidence owned by the partner narrative".into());
        }
        if c.value.trim().is_empty() && c.min.is_none() && c.max.is_none() {
            return Err("Criterion needs a value or numeric range".into());
        }
        if c.min.is_some_and(|x| !x.is_finite())
            || c.max.is_some_and(|x| !x.is_finite())
            || matches!((c.min,c.max),(Some(a),Some(b)) if a>b)
        {
            return Err("Invalid criterion range".into());
        }
        if c.attribute != "age" && (c.min.is_some() || c.max.is_some()) {
            return Err("Only explicit age ranges are supported".into());
        }
        if c.attribute == "age" {
            for bound in [c.min, c.max].into_iter().flatten() {
                if !(18.0..=120.0).contains(&bound)
                    || bound.fract() != 0.0
                    || !contains_age(partner_prompt, bound as u32)
                {
                    return Err(
                        "Age constraints must be explicit integers between 18 and 120".into(),
                    );
                }
            }
        }
        if c.min.is_none()
            && c.max.is_none()
            && !value_supported(&c.attribute, &c.value, &c.evidence, matcher)
        {
            return Err("Preference value needs explicit support in its quoted evidence".into());
        }
        // Preserve the grounded literal (see trait note): search re-validates these
        // preferences, and scoring canonicalizes desired/observed values itself.
    }

    // Layers 5 & 6: ISM Criteria Validation
    for ism in &persona.partner_preferences.ism_criteria {
        if source_has(self_prompt, &ism.evidence) && !source_has(partner_prompt, &ism.evidence) {
            return Err("Preference ownership violation: self narrative evidence found in partner preferences".into());
        }
        if !source_has(partner_prompt, &ism.evidence) {
            return Err("ISM criterion requires evidence owned by the partner narrative".into());
        }
        if ism.evidence.chars().count() > 600 {
            return Err("ISM criterion evidence is too long".into());
        }
        if !ism.importance_weight.is_finite() || ism.importance_weight <= 0.0 {
            return Err("ISM criterion importance weight must be positive".into());
        }
    }

    // Dealmakers Validation
    for dm in &persona.partner_preferences.dealmakers {
        if source_has(self_prompt, &dm.evidence) && !source_has(partner_prompt, &dm.evidence) {
            return Err("Preference ownership violation: self narrative evidence found in partner preferences".into());
        }
        if !source_has(partner_prompt, &dm.evidence) {
            return Err("Dealmaker requires evidence owned by the partner narrative".into());
        }
        if dm.evidence.chars().count() > 600 {
            return Err("Dealmaker evidence is too long".into());
        }
        if !dm.importance_weight.is_finite() || dm.importance_weight <= 0.0 {
            return Err("Dealmaker importance weight must be positive".into());
        }
    }

    // Dealbreakers Validation
    for db in &persona.partner_preferences.dealbreakers {
        if source_has(self_prompt, &db.evidence) && !source_has(partner_prompt, &db.evidence) {
            return Err("Preference ownership violation: self narrative evidence found in partner preferences".into());
        }
        if !source_has(partner_prompt, &db.evidence) {
            return Err("Dealbreaker requires evidence owned by the partner narrative".into());
        }
        if db.evidence.chars().count() > 600 {
            return Err("Dealbreaker evidence is too long".into());
        }
        if !db.importance_weight.is_finite() || db.importance_weight <= 0.0 {
            return Err("Dealbreaker importance weight must be positive".into());
        }
        if !db.asymmetric_penalty_multiplier.is_finite() || db.asymmetric_penalty_multiplier <= 0.0
        {
            return Err("Dealbreaker asymmetric penalty multiplier must be positive".into());
        }
    }

    if persona
        .follow_up_questions
        .iter()
        .any(|q| q.trim().is_empty() || q.chars().count() > 300)
    {
        return Err("Follow-up questions must be short".into());
    }
    Ok(())
}
