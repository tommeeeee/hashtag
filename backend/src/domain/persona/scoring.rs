//! Reciprocal scoring and transparent score components.
use super::validation::*;
use super::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScoreComponent {
    pub direction: String,
    pub attribute: String,
    pub desired: String,
    pub actual: Option<String>,
    pub status: String,
    pub score: f64,
    pub weight: f64,
    pub evidence: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScoreThresholds {
    pub primary: f64,
    pub also_like: f64,
}
impl Default for ScoreThresholds {
    fn default() -> Self {
        Self {
            primary: 70.0,
            also_like: 40.0,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PairScore {
    pub match_percent: f64,
    pub forward_percent: f64,
    pub reverse_percent: f64,
    pub coverage: f64,
    pub reason: String,
    pub components: Vec<ScoreComponent>,
    pub thresholds: ScoreThresholds,
    pub tier: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ExplanationEntry {
    pub label: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MatchExplanation {
    pub summary: String,
    pub score_note: String,
    pub shared: Vec<ExplanationEntry>,
    pub you_to_them: Vec<ExplanationEntry>,
    pub them_to_you: Vec<ExplanationEntry>,
    pub differences: Vec<ExplanationEntry>,
    pub unknowns: Vec<ExplanationEntry>,
    pub birth_chart: Option<ExplanationEntry>,
}

const SCORE_NOTE: &str = "The score combines both people's stated preferences and evidence found in their profiles. It is a ranking heuristic, not a probability of relationship success.";

fn explanation_label(attribute: &str) -> String {
    let lower = attribute.trim().to_lowercase();
    match lower.as_str() {
        "education" | "university" | "college" | "community" => "Education".into(),
        "occupation" | "career" | "job" => "Work".into(),
        "country" | "location" | "city" => "Location".into(),
        "hobby" => "Interests".into(),
        "pet_affinity" => "Pets".into(),
        "exercise" => "Lifestyle".into(),
        "drinking" => "Lifestyle".into(),
        "food" => "Food".into(),
        "travel" => "Travel".into(),
        "music" => "Music".into(),
        "age" => "Age".into(),
        "gender" => "Gender".into(),
        "mbti" => "Personality".into(),
        "smoking" => "Lifestyle".into(),
        _ => attribute.trim().to_string(),
    }
}

fn title_case(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Attributes whose stated values are part of the public profile and can be named in
/// viewer-facing explanations. Anything else stays at category level.
fn publicly_nameable(attribute: &str) -> bool {
    matches!(
        attribute.trim().to_lowercase().as_str(),
        "education"
            | "university"
            | "college"
            | "community"
            | "occupation"
            | "career"
            | "job"
            | "country"
            | "location"
            | "city"
            | "age"
            | "gender"
            | "mbti"
    )
}

/// Deterministic, evidence-only explanation derived from the score components.
/// Reciprocal direction (`them_to_you`) is summarized at category level so the other
/// person's private preferences are never exposed; the viewer's own direction may name
/// values only when the attribute is part of the public profile.
pub fn build_match_explanation(
    score: &PairScore,
    has_reverse: bool,
    shared: &[serde_json::Value],
) -> MatchExplanation {
    const MAX_ENTRIES: usize = 4;
    let mut you_to_them = Vec::new();
    let mut them_to_you = Vec::new();
    let mut differences = Vec::new();
    let mut unknowns = Vec::new();
    let mut seen_unknown = std::collections::HashSet::new();

    let positive: Vec<&ScoreComponent> = score
        .components
        .iter()
        .filter(|c| c.score > 0.0 && matches!(c.status.as_str(), "matched" | "related"))
        .collect();

    for c in &positive {
        let label = explanation_label(&c.attribute);
        match c.direction.as_str() {
            "you_to_them" => {
                let text = match (c.actual.as_deref(), publicly_nameable(&c.attribute)) {
                    (Some(actual), true) if !actual.trim().is_empty() => format!(
                        "You're looking for {} in {} — their profile shows {}.",
                        c.desired.trim(),
                        label.to_lowercase(),
                        actual.trim()
                    ),
                    _ => format!(
                        "You're looking for {} — their profile points the same way.",
                        label.to_lowercase()
                    ),
                };
                you_to_them.push(ExplanationEntry { label, text });
            }
            "them_to_you" => {
                them_to_you.push(ExplanationEntry {
                    label: label.clone(),
                    text: format!(
                        "You match what they're looking for in {}.",
                        label.to_lowercase()
                    ),
                });
            }
            _ => {}
        }
        if you_to_them.len() + them_to_you.len() >= MAX_ENTRIES * 2 {
            break;
        }
    }
    you_to_them.truncate(MAX_ENTRIES);
    them_to_you.truncate(MAX_ENTRIES);

    for c in score
        .components
        .iter()
        .filter(|c| c.direction == "you_to_them" && c.status == "conflicting")
        .take(3)
    {
        let label = explanation_label(&c.attribute);
        differences.push(ExplanationEntry {
            label: label.clone(),
            text: format!(
                "They differ from what you're looking for in {}.",
                label.to_lowercase()
            ),
        });
    }

    for c in score.components.iter().filter(|c| c.status == "missing") {
        let label = explanation_label(&c.attribute);
        if seen_unknown.insert(label.clone()) {
            unknowns.push(ExplanationEntry {
                label: label.clone(),
                text: format!("No information yet about {}.", label.to_lowercase()),
            });
            if unknowns.len() >= MAX_ENTRIES {
                break;
            }
        }
    }
    if !has_reverse {
        unknowns.push(ExplanationEntry {
            label: "Their preferences".into(),
            text: "They haven't shared their own preferences yet, so reciprocal fit is unknown."
                .into(),
        });
    }

    let shared_entries: Vec<ExplanationEntry> = shared
        .iter()
        .filter_map(|item| {
            let kind = item.get("kind")?.as_str()?;
            let attribute = item
                .get("attribute")
                .and_then(|v| v.as_str())
                .unwrap_or(kind);
            let value = item.get("value")?.as_str()?;
            let label = match kind {
                "education" => "Education".into(),
                "occupation" => "Work".into(),
                "country" => "Location".into(),
                "trait" => explanation_label(attribute),
                "interest" => "Interests".into(),
                "mbti" => "Personality".into(),
                _ => title_case(kind),
            };
            Some(ExplanationEntry {
                label,
                text: format!("You both mention {}.", value.trim()),
            })
        })
        .take(MAX_ENTRIES)
        .collect();

    let total_positive = you_to_them.len() + them_to_you.len();
    let summary = if total_positive == 0 && shared_entries.is_empty() {
        "Not enough shared evidence to explain this pairing yet — the score reflects only what both of you have stated.".into()
    } else if shared_entries.is_empty() {
        format!(
            "Evidence-backed overlap in {} area{} you both care about.",
            total_positive,
            if total_positive == 1 { "" } else { "s" }
        )
    } else {
        let top = shared_entries
            .first()
            .map(|e| e.label.clone())
            .unwrap_or_default();
        format!(
            "You two have {} shared point{} of overlap, starting with {}.",
            shared_entries.len(),
            if shared_entries.len() == 1 { "" } else { "s" },
            top
        )
    };

    MatchExplanation {
        summary,
        score_note: SCORE_NOTE.into(),
        shared: shared_entries,
        you_to_them,
        them_to_you,
        differences,
        unknowns,
        birth_chart: None,
    }
}

/// Redacts the other person's private preferences from a serialized public score.
/// The reciprocal (`them_to_you`) direction may reveal category-level alignment only;
/// the desired value and its supporting evidence belong to the other user and must never
/// leave the service through search responses, agent replies, or stored history snapshots.
pub fn redact_private_preferences(value: &mut serde_json::Value) {
    // Dynamic preference labels are private free text too. Remove the whole reverse
    // component; nulling desired/evidence alone still exposes its attribute and derived prose.
    if let Some(components) = value.get_mut("components").and_then(|c| c.as_array_mut()) {
        components.retain(|c| c["direction"].as_str() == Some("you_to_them"));
    }
    value["reason"] = serde_json::json!("Alignment with stated profile evidence; this is not a probability of relationship success.");
    let own_unknowns: Vec<serde_json::Value> = value["components"].as_array().into_iter().flatten()
        .filter(|c| c["status"] == "missing")
        .take(4)
        .map(|c| {
            let label = explanation_label(c["attribute"].as_str().unwrap_or("Profile information"));
            serde_json::json!({"text":format!("No information yet about {}.", label.to_lowercase()),"label":label})
        }).collect();
    if let Some(explanation) = value
        .get_mut("match_explanation")
        .and_then(|e| e.as_object_mut())
    {
        explanation.insert("them_to_you".into(), serde_json::json!([]));
        explanation.insert("unknowns".into(), serde_json::json!(own_unknowns));
        explanation.insert(
            "summary".into(),
            serde_json::json!(
                "Alignment with your stated criteria from available profile evidence."
            ),
        );
    }
}

pub fn redact_private_chart(value: &mut serde_json::Value) {
    if value["reason"].as_str().is_some_and(chart_label) {
        value["reason"] = serde_json::json!(
            "Alignment with stated profile evidence; this is not a probability of relationship success."
        );
    }
    redact_private_chart_fields(value);
}

fn chart_label(value: &str) -> bool {
    let normalized = value
        .chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    [
        "birthchart",
        "natalchart",
        "astrology",
        "zodiac",
        "horoscope",
        "โหราศาสตร์",
        "ราศี",
    ]
    .iter()
    .any(|marker| normalized.contains(marker))
}

fn redact_private_chart_fields(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(object) => {
            object.retain(|key, _| !chart_label(key));
            let chart_entry = ["dimension", "attribute", "kind", "label"]
                .iter()
                .filter_map(|key| object.get(*key).and_then(serde_json::Value::as_str))
                .any(chart_label);
            if chart_entry {
                object.clear();
                return;
            }
            for value in object.values_mut() {
                redact_private_chart_fields(value);
            }
        }
        serde_json::Value::Array(items) => {
            items.retain_mut(|item| {
                redact_private_chart_fields(item);
                !item.is_null() && item.as_object().is_none_or(|object| !object.is_empty())
            });
        }
        _ => {}
    }
}

/// Why a pair was excluded from matching. Callers can surface honest exclusion
/// counts (unknown hard requirement vs. observed conflict) instead of silently
/// dropping candidates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairExclusion {
    InvalidCriteria,
    UnknownHardRequirement,
    HardConflict,
    DealbreakerViolation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppearanceAxis {
    FaceArchetype,
    SkinTone,
    BodyBuild,
}

fn appearance_axis(attribute: &str) -> Option<AppearanceAxis> {
    let key = attribute.trim().to_lowercase().replace([' ', '-'], "_");
    match key.as_str() {
        "face_archetype" => Some(AppearanceAxis::FaceArchetype),
        "skin_tone" => Some(AppearanceAxis::SkinTone),
        "body_build" => Some(AppearanceAxis::BodyBuild),
        _ => None,
    }
}

#[derive(Clone)]
struct Actual {
    value: String,
    confidence: f64,
    evidence: Option<String>,
    vibe: Option<TasteVibeVector>,
}
fn actual_values(p: &SelfProfile, attribute: &str) -> Vec<Actual> {
    let attr_clean = attribute.trim().to_lowercase();
    let query_axis = appearance_axis(attribute);
    // Legacy/extractor parent categories must still see typed physical evidence.
    // The semantic matcher decides whether the observed value supports the request.
    let generic_appearance = matches!(attr_clean.as_str(), "appearance" | "attraction");
    let scalar = match attr_clean.as_str() {
        "age" => p.age.map(|x| x.to_string()),
        "gender" => p.gender.clone(),
        "country" | "location" | "city" => p.country.clone(),
        "education" | "university" | "college" | "community" => p.education.clone(),
        "occupation" | "career" | "job" => p.occupation.clone(),
        "mbti" => p.mbti.clone(),
        _ => None,
    };
    if let Some(value) = scalar {
        return vec![Actual {
            value,
            confidence: 1.0,
            evidence: None,
            vibe: None,
        }];
    }
    let mut results: Vec<Actual> = p
        .traits
        .iter()
        .filter(|t| {
            let t_attr = t.attribute.to_lowercase();
            let direct_match = t_attr == attr_clean
                || t_attr.contains(&attr_clean)
                || attr_clean.contains(&t_attr)
                || (attr_clean.starts_with("pet") && t_attr.ends_with("_affinity"))
                || (attr_clean.contains("cat") && t_attr.contains("cat"))
                || (attr_clean.contains("dog") && t_attr.contains("dog"))
                || (attr_clean == "exercise" && (t_attr == "running" || t_attr == "workout"));
            let axis_match = query_axis.is_some()
                && (appearance_axis(&t_attr) == query_axis || t_attr == "appearance");
            let parent_match = generic_appearance
                && (appearance_axis(&t_attr).is_some() || t_attr == "appearance");
            (direct_match || axis_match || parent_match)
                && t.confidence.is_finite()
                && t.confidence > 0.0
        })
        .map(|t| Actual {
            value: t.value.clone(),
            confidence: t.confidence.clamp(0.0, 1.0),
            evidence: Some(t.evidence.clone()),
            vibe: t.taste_vibe.clone(),
        })
        .collect();
    for a in &p.discovered_attributes {
        let direct_match = a.dimension.eq_ignore_ascii_case(attribute)
            || a.label.eq_ignore_ascii_case(attribute)
            || a.dimension.to_lowercase().contains(&attr_clean)
            || a.label.to_lowercase().contains(&attr_clean)
            || attr_clean.contains(&a.label.to_lowercase());
        let axis_match = query_axis.is_some()
            && (appearance_axis(&a.dimension) == query_axis
                || appearance_axis(&a.label) == query_axis
                || a.dimension.eq_ignore_ascii_case("appearance")
                || a.label.eq_ignore_ascii_case("appearance"));
        let parent_match = generic_appearance
            && (appearance_axis(&a.dimension).is_some()
                || appearance_axis(&a.label).is_some()
                || a.dimension.eq_ignore_ascii_case("appearance"));
        if (direct_match || axis_match || parent_match)
            && a.confidence.is_finite()
            && a.confidence > 0.0
        {
            results.push(Actual {
                value: a.value.clone(),
                confidence: a.confidence.clamp(0.0, 1.0),
                evidence: Some(a.evidence.clone()),
                vibe: a.vibe_vector.as_ref().map(|v| TasteVibeVector {
                    aesthetic_craft: v.get(0).copied().unwrap_or(0.5) as f64,
                    social_energy: v.get(1).copied().unwrap_or(0.5) as f64,
                    status_luxury: v.get(2).copied().unwrap_or(0.5) as f64,
                    omnivore_openness: v.get(3).copied().unwrap_or(0.5) as f64,
                }),
            });
        }
    }
    // Photo-derived evidence is offered for any non-scalar spec and semantic similarity
    // decides relevance — no attribute-name hardcoding decides what a "visual" query is.
    // The race classifier is noisy (FairFace has no Thai class), so archetypes carry the
    // REAL classifier confidence, not 1.0. Below the hard-requirement threshold they can
    // only act as soft hints: they never satisfy a hard spec and never trigger a veto.
    let race_conf = p.visual_confidence.unwrap_or(1.0).clamp(0.0, 1.0);
    // Text self-description is authoritative appearance evidence; when present it must
    // dominate the photo guess, so the race-derived signal is further downweighted.
    let has_text_appearance = p
        .discovered_attributes
        .iter()
        .any(|a| a.dimension.eq_ignore_ascii_case("appearance") && a.confidence > 0.0)
        || p.traits
            .iter()
            .any(|t| t.attribute.eq_ignore_ascii_case("appearance") && t.confidence > 0.0);
    let text_factor = if has_text_appearance { 0.5 } else { 1.0 };
    let arch_conf = (race_conf * text_factor).clamp(0.0, 1.0);
    if !matches!(
        query_axis,
        Some(AppearanceAxis::SkinTone) | Some(AppearanceAxis::BodyBuild)
    ) {
        for arch in &p.visual_archetypes {
            results.push(Actual {
                value: arch.clone(),
                confidence: arch_conf,
                evidence: Some(arch.clone()),
                vibe: None,
            });
        }
        if let Some(ref sum) = p.visual_summary {
            results.push(Actual {
                value: sum.clone(),
                confidence: (0.9 * race_conf * text_factor).clamp(0.0, 1.0),
                evidence: Some(sum.clone()),
                vibe: None,
            });
        }
    }
    // Pixel-measured skin tone is an independent, more reliable signal than race for the
    // fair (ตี๋/หมวย) vs tan (เข้ม/น้ำผึ้ง) axis; it keeps its own measurement confidence.
    if !matches!(
        query_axis,
        Some(AppearanceAxis::FaceArchetype) | Some(AppearanceAxis::BodyBuild)
    ) {
        if let Some(ref tone) = p.visual_skin_tone {
            results.push(Actual {
                value: tone.clone(),
                confidence: p.visual_skin_confidence.unwrap_or(0.8).clamp(0.0, 1.0),
                evidence: Some(format!("pixel-measured skin tone: {tone}")),
                vibe: None,
            });
        }
    }
    results
}
/// The closed, pixel-measured skin-tone axis. Like gender/age this is a typed
/// attribute with a fixed canonical value set produced by our own segmenter, not an
/// open-ended text field — so it is matched structurally instead of via the dense
/// embedding floor (which conflates ผิวขาว with a face archetype like สาวหมวย).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SkinTone {
    Fair,
    WarmTan,
    DeepTan,
}

impl SkinTone {
    const ALL: [SkinTone; 3] = [SkinTone::Fair, SkinTone::WarmTan, SkinTone::DeepTan];
    fn canonical(self) -> &'static str {
        match self {
            SkinTone::Fair => "fair",
            SkinTone::WarmTan => "warm_tan",
            SkinTone::DeepTan => "deep_tan",
        }
    }
    fn from_canonical(v: &str) -> Option<SkinTone> {
        let v = clean(v);
        SkinTone::ALL.into_iter().find(|t| t.canonical() == v)
    }
}

/// Canonicalize a skin-tone spec/evidence value onto the closed enum. Exact canonical
/// strings match directly; anything else (e.g. Thai ผิวขาว/ผิวแทน/ผิวเข้ม) is mapped by
/// the semantic matcher to the closest canonical anchor, but ONLY on a clear relative
/// winner. A face archetype such as สาวหมวย sits roughly equidistant from all three
/// tones, so it is NOT misread as a skin tone. This is closed-enum canonicalization
/// (like gender), not an open-ended hardcoded synonym table.
fn spec_skin_tone(value: &str, m: &dyn SemanticMatcher) -> Option<SkinTone> {
    if let Some(t) = SkinTone::from_canonical(value) {
        return Some(t);
    }
    let v = clean(value);
    if v.is_empty() {
        return None;
    }
    let mut best: Option<(SkinTone, f64)> = None;
    let mut second = 0.0f64;
    for t in SkinTone::ALL {
        let s = m.similarity(&v, t.canonical());
        match best {
            Some((_, bs)) if s > bs => {
                second = bs;
                best = Some((t, s));
            }
            Some(_) => second = second.max(s),
            None => best = Some((t, s)),
        }
    }
    let (tone, top) = best?;
    if top >= 0.55 && top - second >= 0.10 {
        Some(tone)
    } else {
        None
    }
}

fn similarity(c: &Criterion, actual: &Actual, hard: bool, m: &dyn SemanticMatcher) -> f64 {
    if c.attribute == "age" {
        let Ok(age) = actual.value.parse::<f64>() else {
            return 0.0;
        };
        if c.min.is_some_and(|min| age < min) || c.max.is_some_and(|max| age > max) {
            return 0.0;
        }
        if c.min.is_none() && c.max.is_none() {
            return if c.value.parse::<f64>().ok() == Some(age) {
                1.0
            } else {
                0.0
            };
        }
        return 1.0;
    }
    let desired = normalize_value(&c.attribute, &c.value);
    let observed = normalize_value(&c.attribute, &actual.value);
    if desired == observed {
        return 1.0;
    }
    if desired.starts_with("avoid:") || observed.starts_with("avoid:") {
        return 0.0;
    }
    // Closed identity enums are exact canonical equality only. Semantic similarity
    // would conflate "male"/"female" (one contains the other) and silently relax a
    // hard gender requirement — categorical identity never earns partial credit.
    if matches!(
        c.attribute.as_str(),
        "gender" | "mbti" | "relationship_goal"
    ) {
        return 0.0;
    }
    // Location / education: general semantic similarity (dense + lexical). No
    // university or city hardcoding — the model understands "จุฬา" ↔ "Chulalongkorn".
    if matches!(
        c.attribute.as_str(),
        "location" | "country" | "city" | "education" | "university" | "community"
    ) {
        if !desired.is_empty() && !observed.is_empty() {
            return m.similarity(&desired, &observed);
        }
        return 0.0;
    }
    // Known hobbies keep the server-owned ontology + taste-vibe structural score.
    if matches!(
        c.attribute.as_str(),
        "hobby" | "pet_affinity" | "exercise" | "drinking" | "food" | "travel" | "music"
    ) {
        let a = ontology_path(&desired);
        let b = ontology_path(&observed);
        if hard {
            // An explicitly broad requirement accepts descendants, never siblings.
            return if !a.is_empty() && b.starts_with(&a) {
                1.0
            } else {
                0.0
            };
        }
        let ont = dual_layer_relatedness(
            &a,
            c.preferred_vibe.as_ref(),
            &b,
            actual.vibe.as_ref(),
            None,
        );
        if ont > 0.0 {
            return ont;
        }
    }
    // Skin tone is a typed axis: canonicalize both sides onto the closed enum and compare
    // structurally. A Thai spec (ผิวขาว) matches the stored pixel enum (fair) directly, and
    // a face archetype is never accepted as skin-tone evidence (cross-axis → 0). This runs
    // before the general appearance path so skin-tone never depends on the dense floor.
    if !matches!(
        appearance_axis(&c.attribute),
        Some(AppearanceAxis::FaceArchetype) | Some(AppearanceAxis::BodyBuild)
    ) {
        if let Some(spec_tone) = spec_skin_tone(&desired, m) {
            return match spec_skin_tone(&observed, m) {
                Some(ev) if ev == spec_tone => 1.0,
                _ => 0.0,
            };
        }
    }
    // General semantic matching for any other spec (appearance, lifestyle,
    // personality, habits, attraction, arbitrary open-ended nodes). Soft matches are
    // relevance-gated: a dense-only cross-dimension hit (ผิวขาว↔สาวหมวย, coffee↔K-pop)
    // is the embedding floor, not evidence, so it must not count toward soft alignment.
    // Hard requirements keep full dense recall (a false negative would wrongly exclude).
    if !desired.is_empty() && !observed.is_empty() {
        return if hard {
            m.similarity(&desired, &observed)
        } else {
            m.soft_similarity(&desired, &observed)
        };
    }
    0.0
}
fn discovered_attribute_similarity(
    pref: &DiscoveredAttribute,
    cand: &DiscoveredAttribute,
    m: &dyn SemanticMatcher,
) -> f64 {
    let p_axis = appearance_axis(&pref.dimension).or_else(|| appearance_axis(&pref.label));
    let c_axis = appearance_axis(&cand.dimension).or_else(|| appearance_axis(&cand.label));
    if let Some(axis) = p_axis {
        let generic_appearance = cand.dimension.eq_ignore_ascii_case("appearance")
            || cand.label.eq_ignore_ascii_case("appearance");
        if c_axis != Some(axis) && !generic_appearance {
            return 0.0;
        }
    }

    let p_val = clean(&pref.value);
    let c_val = clean(&cand.value);

    // 1. Value similarity: exact equality, else general semantic (dense + lexical).
    if !p_val.is_empty() && !c_val.is_empty() {
        if p_val == c_val {
            return 1.0;
        }
        let sim = if pref.filter_type == AttributeFilterType::Dealbreaker {
            m.similarity(&p_val, &c_val)
        } else {
            m.soft_similarity(&p_val, &c_val)
        };
        if sim > 0.0 {
            return sim;
        }
    }

    // Extractor-supplied paths and labels are category hints, never proof that
    // different values match. Preserve the semantic judgment instead of replacing
    // zero with a category/label shortcut (e.g. marital status versus appearance).
    0.0
}

struct Direction {
    score: f64,
    covered: f64,
    total: f64,
    components: Vec<ScoreComponent>,
}

fn direction(
    prefs: &PartnerPreferences,
    profile: &SelfProfile,
    label: &str,
    m: &dyn SemanticMatcher,
) -> Result<Direction, PairExclusion> {
    let mut result = Direction {
        score: 0.0,
        covered: 0.0,
        total: 0.0,
        components: vec![],
    };
    for c in &prefs.criteria {
        if !c.weight.is_finite()
            || c.weight <= 0.0
            || c.weight > 1.0
            || !allowed(&c.attribute)
            || !matches!(c.kind.as_str(), "hard" | "soft")
        {
            return Err(PairExclusion::InvalidCriteria);
        }
        let values = actual_values(profile, &c.attribute);
        let hard = c.kind == "hard";
        let best = values
            .iter()
            .map(|a| (a, similarity(c, a, hard, m)))
            .max_by(|(a, x), (b, y)| (x * a.confidence).total_cmp(&(y * b.confidence)));
        if hard {
            match best {
                None => return Err(PairExclusion::UnknownHardRequirement),
                Some((a, s)) if s < 0.75 || a.confidence < 0.75 => {
                    return Err(PairExclusion::HardConflict)
                }
                _ => {}
            }
        }
        let score = best.map(|(a, s)| s * a.confidence).unwrap_or(0.0);
        // Missing evidence remains in denominator; adding vague criteria cannot inflate coverage.
        let coverage = best.map(|(a, _)| a.confidence).unwrap_or(0.0);
        // Hard requirements govern eligibility, never inflate alignment percentages.
        if !hard {
            result.total += c.weight;
            result.covered += c.weight * coverage;
            result.score += c.weight * score;
        }
        result.components.push(ScoreComponent {
            direction: label.into(),
            attribute: c.attribute.clone(),
            desired: if c.value.is_empty() {
                format!(
                    "{}–{}",
                    c.min.map(|n| n.to_string()).unwrap_or_else(|| "any".into()),
                    c.max.map(|n| n.to_string()).unwrap_or_else(|| "any".into())
                )
            } else {
                c.value.clone()
            },
            actual: best.map(|(a, _)| a.value.clone()),
            status: if hard {
                "required_pass"
            } else if best.is_none() {
                "missing"
            } else if score == 0.0 {
                "conflicting"
            } else if score >= 0.999 {
                "matched"
            } else {
                "related"
            }
            .into(),
            score: round(score * 100.0),
            weight: if hard { 0.0 } else { c.weight },
            evidence: best.and_then(|(a, _)| a.evidence.clone()),
        });
    }

    // 2. Process dynamic discovered_attributes (Schema v3 open-ended preference nodes)
    for pref in &prefs.discovered_attributes {
        if prefs
            .criteria
            .iter()
            .any(|c| c.attribute.eq_ignore_ascii_case(&pref.label))
        {
            continue;
        }

        let best_node_match = profile
            .discovered_attributes
            .iter()
            .filter(|c| c.confidence.is_finite() && c.confidence > 0.0)
            .map(|c| {
                let sim = discovered_attribute_similarity(pref, c, m);
                (c, sim)
            })
            .max_by(|(c1, s1), (c2, s2)| {
                let conf1 = c1.confidence.clamp(0.0, 1.0);
                let conf2 = c2.confidence.clamp(0.0, 1.0);
                (s1 * conf1).total_cmp(&(s2 * conf2))
            });

        let scalar_match = match pref.label.to_lowercase().as_str() {
            "gender" | "เพศ" | "เพศที่มองหา" => {
                profile.gender.as_ref().map(|g| {
                    let sim = if clean(g) == clean(&pref.value) {
                        1.0
                    } else {
                        0.0
                    };
                    (g.clone(), sim)
                })
            }
            "age" | "อายุ" => profile.age.map(|a| {
                let sim = if let Ok(desired) = pref.value.parse::<u32>() {
                    if desired == a {
                        1.0
                    } else {
                        0.0
                    }
                } else {
                    1.0
                };
                (a.to_string(), sim)
            }),
            _ => None,
        };

        let fallback_match = if best_node_match.is_none()
            || best_node_match.map(|(_, s)| s <= 0.0).unwrap_or(true)
        {
            let physical_axis =
                appearance_axis(&pref.dimension).or_else(|| appearance_axis(&pref.label));
            let attribute = match physical_axis {
                Some(AppearanceAxis::FaceArchetype) => "face_archetype",
                Some(AppearanceAxis::SkinTone) => "skin_tone",
                Some(AppearanceAxis::BodyBuild) => "body_build",
                None => pref.label.as_str(),
            };
            let mut actuals = actual_values(profile, attribute);
            if actuals.is_empty() {
                actuals = actual_values(profile, &pref.dimension);
            }
            let p_val = clean(&pref.value);
            if physical_axis.is_none() {
                if let Some(ref edu) = profile.education {
                    actuals.push(Actual {
                        value: edu.clone(),
                        confidence: 1.0,
                        evidence: Some(edu.clone()),
                        vibe: None,
                    });
                }
            }
            for t in &profile.traits {
                if let Some(axis) = physical_axis {
                    if appearance_axis(&t.attribute) != Some(axis)
                        && !t.attribute.eq_ignore_ascii_case("appearance")
                    {
                        continue;
                    }
                }
                let t_val = clean(&t.value);
                let t_ev = clean(&t.evidence);
                if !p_val.is_empty()
                    && (t_val == p_val
                        || m.soft_similarity(&t_val, &p_val) > 0.0
                        || m.soft_similarity(&t_ev, &p_val) > 0.0)
                {
                    actuals.push(Actual {
                        value: t.value.clone(),
                        confidence: t.confidence.clamp(0.0, 1.0),
                        evidence: Some(t.evidence.clone()),
                        vibe: t.taste_vibe.clone(),
                    });
                }
            }
            actuals
                .into_iter()
                .filter(|a| a.confidence > 0.0)
                .map(|a| {
                    let val_sim = m.soft_similarity(&clean(&a.value), &p_val);
                    (a.value, a.evidence, val_sim, a.confidence)
                })
                .max_by(|(_, _, s1, c1), (_, _, s2, c2)| (s1 * c1).total_cmp(&(s2 * c2)))
        } else {
            None
        };

        let (cand_val, cand_evidence, similarity, cand_conf) = if let Some((c, s)) = best_node_match
        {
            if s > 0.0 {
                (
                    Some(c.value.clone()),
                    Some(c.evidence.clone()),
                    s,
                    c.confidence.clamp(0.0, 1.0),
                )
            } else if let Some((s_val, s_sim)) = scalar_match {
                (Some(s_val), None, s_sim, 1.0)
            } else if let Some((fb_val, fb_ev, fb_sim, fb_conf)) = fallback_match {
                (Some(fb_val), fb_ev, fb_sim, fb_conf.clamp(0.0, 1.0))
            } else {
                (None, None, 0.0, 0.0)
            }
        } else if let Some((s_val, s_sim)) = scalar_match {
            (Some(s_val), None, s_sim, 1.0)
        } else if let Some((fb_val, fb_ev, fb_sim, fb_conf)) = fallback_match {
            (Some(fb_val), fb_ev, fb_sim, fb_conf.clamp(0.0, 1.0))
        } else {
            (None, None, 0.0, 0.0)
        };

        if pref.filter_type == AttributeFilterType::Dealbreaker {
            let pref_val = clean(&pref.value);
            let is_avoidance = pref_val.starts_with("avoid")
                || pref_val.starts_with("no ")
                || pref_val.starts_with("ไม่");
            let violated = if is_avoidance {
                similarity >= 0.75
            } else {
                similarity < 0.3
            };
            if violated {
                result.score /= 3.0; // Asymmetric penalty
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: pref.label.clone(),
                    desired: format!("avoid {}", pref.value),
                    actual: cand_val,
                    status: "dealbreaker_violation".into(),
                    score: 0.0,
                    weight: 3.0,
                    evidence: cand_evidence,
                });
            } else {
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: pref.label.clone(),
                    desired: format!("avoid {}", pref.value),
                    actual: None,
                    status: "required_pass".into(),
                    score: 100.0,
                    weight: 0.0,
                    evidence: None,
                });
            }
        } else {
            let base_weight = if pref.confidence.is_finite() && pref.confidence > 0.0 {
                pref.confidence.clamp(0.1, 1.0)
            } else {
                1.0
            };
            let weight = if pref.filter_type == AttributeFilterType::Dealmaker {
                base_weight * 1.2
            } else {
                base_weight
            };

            let score = similarity * cand_conf;
            let coverage = if similarity > 0.0 { cand_conf } else { 0.0 };

            result.total += weight;
            result.covered += weight * coverage;
            result.score += weight * score;

            let status = if score >= 0.99 {
                "matched"
            } else if score >= 0.4 {
                "related"
            } else if cand_val.is_none() || score == 0.0 {
                "missing"
            } else {
                "conflicting"
            };

            result.components.push(ScoreComponent {
                direction: label.into(),
                attribute: pref.label.clone(),
                desired: pref.value.clone(),
                actual: cand_val,
                status: status.into(),
                score: round(score * 100.0),
                weight: round(weight),
                evidence: cand_evidence,
            });
        }
    }

    // Only dealbreakers whose attribute is actually observable from stated evidence can
    // change eligibility. Unobservable red-flag labels never become silent inferences.
    for breaker in &prefs.dealbreakers {
        let Some(attribute) = observable_dealbreaker(&breaker.attribute_name) else {
            continue;
        };
        let values = actual_values(profile, attribute);
        let observed = values
            .iter()
            .filter(|a| a.confidence >= 0.8)
            .max_by(|a, b| a.confidence.total_cmp(&b.confidence));
        let violated = observed.is_some_and(|a| normalize_value(attribute, &a.value) == "yes");
        match breaker.filter_type {
            FilterSeverity::HardDisqualifier => {
                if violated || observed.is_none() {
                    return Err(PairExclusion::DealbreakerViolation);
                }
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: attribute.into(),
                    desired: format!("avoid {}", breaker.attribute_name),
                    actual: observed.map(|a| a.value.clone()),
                    status: "required_pass".into(),
                    score: 0.0,
                    weight: 0.0,
                    evidence: observed.and_then(|a| a.evidence.clone()),
                });
            }
            FilterSeverity::SoftDealbreaker if violated => {
                // Prospect-theory asymmetry: a violation costs more than a matching
                // positive is worth. The multiplier is bounded so one flag cannot zero a pair.
                let multiplier = breaker.asymmetric_penalty_multiplier.clamp(1.0, 5.0);
                result.score /= multiplier;
                result.components.push(ScoreComponent {
                    direction: label.into(),
                    attribute: attribute.into(),
                    desired: format!("avoid {}", breaker.attribute_name),
                    actual: observed.map(|a| a.value.clone()),
                    status: "dealbreaker_violation".into(),
                    score: 0.0,
                    weight: round(multiplier),
                    evidence: observed.and_then(|a| a.evidence.clone()),
                });
            }
            _ => {}
        }
    }

    if result.total > 0.0 {
        result.score /= result.total;
    }
    Ok(result)
}

/// Map a dealbreaker label to a self-profile attribute the user can actually state.
/// Labels such as "arrogance" or "hostility" are intentionally excluded: inferring them
/// from prose would violate the anti-stereotype rule.
fn observable_dealbreaker(name: &str) -> Option<&'static str> {
    match name {
        "smoking" => Some("smoking"),
        _ => None,
    }
}
fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}
/// A zero score in either direction yields zero reciprocal score.
pub fn harmonic_mean(a: f64, b: f64) -> f64 {
    if !a.is_finite() || !b.is_finite() || a <= 0.0 || b <= 0.0 {
        0.0
    } else {
        2.0 * a * b / (a + b)
    }
}

impl PairScore {
    /// Blend only the requested forward reading. Hard gates never create a numeric score.
    pub fn include_chart(&mut self, points: u8) {
        let scored = self
            .components
            .iter()
            .any(|c| c.direction == "you_to_them" && c.weight > 0.0);
        self.forward_percent = if scored {
            round(self.forward_percent * 0.75 + f64::from(points) * 0.25)
        } else {
            f64::from(points)
        };
        self.match_percent = round(harmonic_mean(self.forward_percent, self.reverse_percent));
    }
}

/// The single viewer-facing scoring policy. Two-sided pairs (the candidate stated scored
/// preferences) keep the domain harmonic mean already in `score.match_percent`; a zero in
/// either direction stays zero and is never re-weighted or averaged up. One-sided pairs (no
/// scored preference evidence from the candidate) use forward alignment only, because
/// reciprocal fit is unknown and must not be presented as mutual compatibility.
pub fn policy_match_percent(score: &PairScore, has_reverse: bool) -> f64 {
    if has_reverse {
        score.match_percent
    } else {
        score.forward_percent
    }
}
/// Reciprocal scoring with an injected semantic oracle. `Err` means the pair is
/// ineligible (including unknown hard requirements). Below-threshold eligible
/// pairs remain inspectable but should not be recommended.
pub fn score_pair_with_matcher(
    viewer: &Persona,
    candidate: &Persona,
    m: &dyn SemanticMatcher,
) -> Result<PairScore, PairExclusion> {
    if !(1..=3).contains(&viewer.schema_version) || !(1..=3).contains(&candidate.schema_version) {
        return Err(PairExclusion::InvalidCriteria);
    }
    let forward = direction(
        &viewer.partner_preferences,
        &candidate.self_profile,
        "you_to_them",
        m,
    )?;
    let reverse = direction(
        &candidate.partner_preferences,
        &viewer.self_profile,
        "them_to_you",
        m,
    )?;
    let percent = if forward.total > 0.0 && reverse.total > 0.0 {
        round(100.0 * harmonic_mean(forward.score, reverse.score))
    } else {
        0.0
    };
    let coverage = if forward.total + reverse.total > 0.0 {
        (forward.covered + reverse.covered) / (forward.total + reverse.total)
    } else {
        0.0
    };
    let thresholds = ScoreThresholds::default();
    let tier = if percent >= thresholds.primary {
        "primary"
    } else if percent >= thresholds.also_like {
        "also_like"
    } else {
        "below_threshold"
    };
    let mut components = forward.components;
    components.extend(reverse.components);
    let positive = components
        .iter()
        .filter(|c| c.score > 0.0)
        .map(|c| c.attribute.as_str())
        .collect::<Vec<_>>();
    let reason = if forward.total == 0.0 || reverse.total == 0.0 {
        "More preference evidence is needed to assess both directions; no reciprocal preference was assumed.".into()
    } else if positive.is_empty() {
        "No supported preference overlap was found in these narratives.".into()
    } else {
        format!("Evidence-backed overlap: {}. Score combines both people's stated preferences; it is not a probability of relationship success.",positive.join(", "))
    };
    Ok(PairScore {
        match_percent: percent,
        forward_percent: round(forward.score * 100.0),
        reverse_percent: round(reverse.score * 100.0),
        coverage: round(coverage),
        reason,
        components,
        thresholds,
        tier: tier.into(),
    })
}

/// Convenience wrapper using the pure lexical matcher (no embeddings). Production
/// search injects a dense-backed `HybridMatcher` via `score_pair_with_matcher`.
pub fn score_pair(viewer: &Persona, candidate: &Persona) -> Option<PairScore> {
    score_pair_with_matcher(viewer, candidate, &LexicalMatcher).ok()
}
