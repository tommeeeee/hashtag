use super::chart_generation::ChartRevision;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::LazyLock;

static RAW_DATE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\b\d{4}-\d{2}-\d{2}\b").expect("static regex"));
static RAW_TIME: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"\b(?:[01]?\d|2[0-3]):[0-5]\d(?::[0-5]\d)?\b").expect("static regex")
});
static RAW_SALARY: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)(?:฿|\$|THB|USD)\s?\d[\d,.]*|\d[\d,.]*\s?(?:บาท|baht|k\b)")
        .expect("static regex")
});
static NUMERIC_SCORE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"(?i)\b(?:compatibility|match|relationship)\s+(?:score|rating)(?:\s+(?:is|of))?\s*[:=]?\s*\d|\b\d{1,3}\s*/\s*(?:10|100)\b|\b(?:score|rating)\s*[:=]\s*\d|\b\d{1,3}\s*%\s*(?:compatibility|match|relationship)",
    )
        .expect("static regex")
});

pub const STORIES_SCHEMA_VERSION: &str = "stories.v1";
pub const STORIES_PROMPT_VERSION: &str = "chart-stories-v2";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChartStoryMode {
    Personal,
    Synthesis,
    Pair,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ChartStories {
    pub schema_version: String,
    pub mode: ChartStoryMode,
    pub system: String,
    pub personality: Vec<String>,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub emotional_patterns: Vec<String>,
    pub relationship_patterns: Vec<String>,
    pub love_language: Vec<String>,
    pub ideal_partner: Vec<String>,
    pub compatible_characteristics: Vec<String>,
    pub relationship_challenges: Vec<String>,
    pub career: Vec<String>,
    pub financial_tendencies: Vec<String>,
    pub life_lessons: Vec<String>,
    pub karmic_patterns: Vec<String>,
    pub compatibility_features: Vec<String>,
    pub supporting_chart_facts: Vec<String>,
    pub story_cards: Vec<ChartStoryCard>,
    pub confidence: ChartStoryConfidence,
    pub limitations: Vec<String>,
    pub chapters: Vec<ChartStoryChapter>,
    pub unknown_topics: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChartStoryConfidence {
    Low,
    Moderate,
    High,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ChartStoryCard {
    pub topic: String,
    pub headline: String,
    pub text: String,
    pub fact_keys: Vec<String>,
    pub rule_ids: Vec<String>,
    pub limitations: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ChartStoryChapter {
    pub topic: String,
    pub headline: String,
    pub card_text: String,
    pub detail: Vec<String>,
    pub strength: String,
    pub tension: String,
    pub scenario: String,
    pub action: String,
    pub fact_keys: Vec<String>,
    pub rule_ids: Vec<String>,
    pub limitations: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct ChartStoryProviderInput {
    pub mode: ChartStoryMode,
    pub system: String,
    pub locale: String,
    pub required_topics: Vec<String>,
    pub evidence: Value,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct ChartStoryTokenUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct ChartStoryProviderResponse {
    pub content: String,
    pub usage: Option<ChartStoryTokenUsage>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChartStoryProviderFailureKind {
    Configuration,
    Disabled,
    Transport,
    Timeout,
    HttpRejected,
    InvalidResponse,
    MissingContent,
    StoryValidation,
}

impl ChartStoryProviderFailureKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Configuration => "configuration",
            Self::Disabled => "disabled",
            Self::Transport => "transport",
            Self::Timeout => "timeout",
            Self::HttpRejected => "http_rejected",
            Self::InvalidResponse => "invalid_response",
            Self::MissingContent => "missing_content",
            Self::StoryValidation => "story_validation",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ChartStoryProviderFailure {
    pub kind: ChartStoryProviderFailureKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_code: Option<u16>,
}

impl ChartStoryProviderFailure {
    pub fn new(kind: ChartStoryProviderFailureKind) -> Self {
        Self {
            kind,
            status_code: None,
        }
    }

    pub fn http_rejected(status_code: u16) -> Self {
        Self {
            kind: ChartStoryProviderFailureKind::HttpRejected,
            status_code: Some(status_code),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ChartStoryProviderError {
    pub failure: ChartStoryProviderFailure,
}

impl ChartStoryProviderError {
    pub fn new(kind: ChartStoryProviderFailureKind) -> Self {
        Self {
            failure: ChartStoryProviderFailure::new(kind),
        }
    }

    pub fn http_rejected(status_code: u16) -> Self {
        Self {
            failure: ChartStoryProviderFailure::http_rejected(status_code),
        }
    }

    pub fn with_status(kind: ChartStoryProviderFailureKind, status_code: u16) -> Self {
        Self {
            failure: ChartStoryProviderFailure {
                kind,
                status_code: Some(status_code),
            },
        }
    }
}

impl std::fmt::Display for ChartStoryProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(status_code) = self.failure.status_code {
            write!(
                f,
                "chart story provider {} (HTTP {status_code})",
                self.failure.kind.as_str()
            )
        } else {
            write!(f, "chart story provider {}", self.failure.kind.as_str())
        }
    }
}

impl std::error::Error for ChartStoryProviderError {}

pub struct ChartStoriesContext<'a> {
    pub mode: ChartStoryMode,
    pub system: &'a str,
    pub fact_keys: &'a HashSet<String>,
    pub rule_ids: &'a HashSet<String>,
    pub required_topics: &'a [String],
    pub sensitive_values: &'a [String],
}

pub fn required_topics(mode: ChartStoryMode, system: &str, _available: &[String]) -> Vec<String> {
    let candidates: &[&str] = match (mode, system) {
        (ChartStoryMode::Personal, "matrix") | (ChartStoryMode::Personal, "hashtag-matrix-v1") => {
            &[
                "matrix_a",
                "matrix_b",
                "matrix_c",
                "matrix_d",
                "matrix_e",
                "life_path",
                "life_path_reduction",
                "matrix_life_path_distinction",
                "present_numbers",
                "number_positions",
                "k1",
                "k2",
                "k3",
                "k_pattern",
                "behavior_prompts",
                "work",
                "money",
                "love",
                "partner_pattern",
                "shadows_adjustments",
                "relationship_style",
                "relationship_cautions",
                "number_catalog_coverage",
                "arcana_1",
                "arcana_2",
                "arcana_3",
                "arcana_4",
                "arcana_5",
                "arcana_6",
                "arcana_7",
                "arcana_8",
                "arcana_9",
                "arcana_10",
                "karmic_tail",
                "soulmate_characteristics",
                "matrix_compatibility",
            ]
        }
        (ChartStoryMode::Personal, "western.natal") => &[
            "sun_identity",
            "moon_emotion",
            "ascendant",
            "mercury_communication",
            "venus_love",
            "mars_conflict_action",
            "dominant_element",
            "houses_aspects",
            "strengths_challenges",
        ],
        (ChartStoryMode::Personal, "bazi.four-pillars") => &[
            "pillars",
            "hour_pillar",
            "day_master",
            "five_element_balance",
            "hidden_stems",
            "ten_gods",
            "relationships",
            "work",
            "finance",
            "balance",
        ],
        (ChartStoryMode::Synthesis, _) => &["convergence", "differences"],
        (ChartStoryMode::Pair, _) => &[
            "support",
            "tension_adjustment",
            "communication",
            "shared_activity",
            "independence_security",
            "decisions",
            "shared_finance",
            "change_handling",
            "coverage",
        ],
        _ => &[],
    };

    candidates.iter().map(|topic| (*topic).to_owned()).collect()
}

pub fn cache_key(
    owner: &str,
    revision_ids: &[String],
    system: &str,
    locale: &str,
    prompt_version: &str,
    model: &str,
    consent_generation: &str,
    rule_weight_version: Option<&str>,
) -> String {
    let mut hasher = Sha256::new();
    hash_key_part(&mut hasher, owner);
    hasher.update((revision_ids.len() as u64).to_be_bytes());
    for revision in revision_ids {
        hash_key_part(&mut hasher, revision);
    }
    for part in [
        system,
        locale,
        prompt_version,
        model,
        consent_generation,
        rule_weight_version.unwrap_or(""),
    ] {
        hash_key_part(&mut hasher, part);
    }
    format!("chart_story:{:x}", hasher.finalize())
}

fn hash_key_part(hasher: &mut Sha256, part: &str) {
    hasher.update((part.len() as u64).to_be_bytes());
    hasher.update(part.as_bytes());
}

pub fn parse_and_validate(
    input: &str,
    context: &ChartStoriesContext<'_>,
) -> Result<ChartStories, String> {
    let stories: ChartStories =
        serde_json::from_str(input).map_err(|_| "Invalid stories.v1 JSON".to_owned())?;
    validate(&stories, context)?;
    Ok(stories)
}

pub fn validate(stories: &ChartStories, context: &ChartStoriesContext<'_>) -> Result<(), String> {
    if !matches!(
        context.system,
        "matrix" | "hashtag-matrix-v1" | "western.natal" | "bazi.four-pillars" | "pair"
    ) {
        return Err("Unsupported chart story system".into());
    }
    if stories.schema_version != STORIES_SCHEMA_VERSION
        || stories.mode != context.mode
        || stories.system != context.system
    {
        return Err("Story schema, mode, or system does not match the request".into());
    }
    for (name, values) in [
        ("personality", &stories.personality),
        ("strengths", &stories.strengths),
        ("weaknesses", &stories.weaknesses),
        ("emotional_patterns", &stories.emotional_patterns),
        ("relationship_patterns", &stories.relationship_patterns),
        ("love_language", &stories.love_language),
        ("ideal_partner", &stories.ideal_partner),
        (
            "compatible_characteristics",
            &stories.compatible_characteristics,
        ),
        ("relationship_challenges", &stories.relationship_challenges),
        ("career", &stories.career),
        ("financial_tendencies", &stories.financial_tendencies),
        ("life_lessons", &stories.life_lessons),
        ("karmic_patterns", &stories.karmic_patterns),
        ("compatibility_features", &stories.compatibility_features),
    ] {
        if values.is_empty()
            || values
                .iter()
                .any(|value| value.trim().is_empty() || value.chars().count() > 2000)
        {
            return Err(format!(
                "Story section {name} must contain non-empty bounded text"
            ));
        }
    }
    if stories.supporting_chart_facts.iter().any(|key| {
        !context.fact_keys.contains(key)
            || !system_fact_prefixes(context.system)
                .iter()
                .any(|prefix| key.starts_with(prefix))
    }) || stories
        .supporting_chart_facts
        .iter()
        .collect::<HashSet<_>>()
        .len()
        != stories.supporting_chart_facts.len()
    {
        return Err("Story contains missing or duplicate supporting chart facts".into());
    }
    if stories.limitations.is_empty()
        || stories
            .limitations
            .iter()
            .any(|item| item.trim().is_empty() || item.chars().count() > 1200)
    {
        return Err("Story limitations must contain non-empty bounded text".into());
    }
    let required: HashSet<&str> = context.required_topics.iter().map(String::as_str).collect();
    let mut seen = HashSet::new();
    for topic in &stories.unknown_topics {
        if topic.trim().is_empty() || !required.contains(topic.as_str()) {
            return Err("Unknown topics must name a non-empty required topic".into());
        }
        if !seen.insert(topic.as_str()) {
            return Err("Story contains duplicate unknown topics".into());
        }
    }

    let mut chapter_topics = HashSet::new();
    let mut cited_fact_keys = HashSet::new();
    for chapter in &stories.chapters {
        if chapter.topic.trim().is_empty()
            || !required.contains(chapter.topic.as_str())
            || !chapter_topics.insert(chapter.topic.as_str())
        {
            return Err("Story contains an unsupported or duplicate topic".into());
        }
        for (value, max_len) in [
            (&chapter.headline, 160),
            (&chapter.card_text, 600),
            (&chapter.strength, 1200),
            (&chapter.tension, 1200),
            (&chapter.scenario, 1200),
            (&chapter.action, 1200),
        ] {
            if value.trim().is_empty() || value.chars().count() > max_len {
                return Err("Story chapter contains empty or overlong text".into());
            }
        }
        if !(2..=4).contains(&chapter.detail.len()) {
            return Err("Story chapter detail must contain 2 to 4 paragraphs".into());
        }
        if chapter
            .detail
            .iter()
            .any(|paragraph| paragraph.trim().is_empty() || paragraph.chars().count() > 2000)
        {
            return Err("Story chapter contains an empty or overlong detail paragraph".into());
        }
        if chapter
            .limitations
            .iter()
            .any(|item| item.trim().is_empty() || item.chars().count() > 1200)
        {
            return Err("Story chapter contains an empty or overlong limitation".into());
        }
        if chapter
            .fact_keys
            .iter()
            .any(|key| !context.fact_keys.contains(key))
        {
            return Err("Story references a missing or cross-system fact key".into());
        }
        cited_fact_keys.extend(chapter.fact_keys.iter().cloned());
        if chapter
            .rule_ids
            .iter()
            .any(|rule| !context.rule_ids.contains(rule))
        {
            return Err("Story references a missing rule ID".into());
        }
        if chapter.fact_keys.iter().collect::<HashSet<_>>().len() != chapter.fact_keys.len()
            || chapter.rule_ids.iter().collect::<HashSet<_>>().len() != chapter.rule_ids.len()
        {
            return Err("Story contains duplicate fact or rule references".into());
        }
        if !chapter.fact_keys.is_empty() || !chapter.rule_ids.is_empty() {
            let fact_prefixes: &[&str] = system_fact_prefixes(context.system);
            for item in &chapter.fact_keys {
                if !fact_prefixes.iter().any(|prefix| item.starts_with(prefix)) {
                    return Err("Story references a cross-system fact key".into());
                }
            }
            let rule_prefixes = system_rule_prefixes(context.system);
            if chapter
                .rule_ids
                .iter()
                .any(|rule| !rule_prefixes.iter().any(|prefix| rule.starts_with(prefix)))
            {
                return Err("Story references a cross-system rule ID".into());
            }
        } else if !stories
            .unknown_topics
            .iter()
            .any(|topic| topic == &chapter.topic)
        {
            return Err("A supported chapter must cite at least one fact or rule".into());
        }
    }

    if cited_fact_keys != stories.supporting_chart_facts.iter().cloned().collect() {
        return Err("Supporting chart facts must exactly match chapter citations".into());
    }
    let mut story_card_topics = HashSet::new();
    if stories.story_cards.len() != stories.chapters.len()
        || stories.story_cards.iter().any(|card| {
            let Some(chapter) = stories
                .chapters
                .iter()
                .find(|chapter| chapter.topic == card.topic)
            else {
                return true;
            };
            !story_card_topics.insert(card.topic.as_str())
                || card.headline != chapter.headline
                || card.text != chapter.card_text
                || card.fact_keys != chapter.fact_keys
                || card.rule_ids != chapter.rule_ids
                || card.limitations != chapter.limitations
                || card.text.trim().is_empty()
                || card.text.chars().count() > 600
        })
    {
        return Err("Story cards must mirror their validated chapters".into());
    }

    for topic in context.required_topics {
        if !chapter_topics.contains(topic.as_str()) && !stories.unknown_topics.contains(topic) {
            return Err("Story is missing required topic coverage".into());
        }
    }
    if stories
        .unknown_topics
        .iter()
        .any(|topic| chapter_topics.contains(topic.as_str()))
    {
        return Err("A topic cannot be both covered and unknown".into());
    }
    if contains_sensitive_text(stories, context.sensitive_values) {
        return Err("Story contains private input data".into());
    }
    Ok(())
}

fn system_fact_prefixes(system: &str) -> &'static [&'static str] {
    match system {
        "matrix" => &["matrix."],
        "hashtag-matrix-v1" => &["matrix.", "hashtag-matrix-v1."],
        "western.natal" => &["western."],
        "bazi.four-pillars" => &["bazi."],
        "pair" => &["pair."],
        _ => &[],
    }
}

fn system_rule_prefixes(system: &str) -> &'static [&'static str] {
    match system {
        "matrix" => &["matrix."],
        "hashtag-matrix-v1" => &["matrix.", "hashtag-matrix-v1."],
        "western.natal" => &["western."],
        "bazi.four-pillars" => &["bazi."],
        "pair" => &["pair."],
        _ => &[],
    }
}

fn contains_sensitive_text(stories: &ChartStories, sensitive_values: &[String]) -> bool {
    let mut content_parts: Vec<String> = stories
        .chapters
        .iter()
        .flat_map(|chapter| {
            [
                &chapter.headline,
                &chapter.card_text,
                &chapter.strength,
                &chapter.tension,
                &chapter.scenario,
                &chapter.action,
            ]
            .into_iter()
            .chain(chapter.detail.iter())
            .chain(chapter.limitations.iter())
        })
        .map(|part| part.to_lowercase())
        .collect();
    content_parts.extend(
        [
            &stories.personality,
            &stories.strengths,
            &stories.weaknesses,
            &stories.emotional_patterns,
            &stories.relationship_patterns,
            &stories.love_language,
            &stories.ideal_partner,
            &stories.compatible_characteristics,
            &stories.relationship_challenges,
            &stories.career,
            &stories.financial_tendencies,
            &stories.life_lessons,
            &stories.karmic_patterns,
            &stories.compatibility_features,
            &stories.limitations,
        ]
        .into_iter()
        .flat_map(|items| items.iter())
        .map(|item| item.to_lowercase()),
    );
    content_parts.extend(
        stories
            .story_cards
            .iter()
            .map(|card| card.text.to_lowercase()),
    );
    let content = content_parts.join(" ");
    let contains_score = NUMERIC_SCORE.is_match(&content);
    let contains_sensitive_value = sensitive_values
        .iter()
        .filter(|value| value.trim().chars().count() >= 3)
        .any(|value| content.contains(&value.trim().to_lowercase()));
    contains_sensitive_value
        || contains_score
        || RAW_DATE.is_match(&content)
        || RAW_TIME.is_match(&content)
        || RAW_SALARY.is_match(&content)
}

pub fn calculated_fallback(
    mode: ChartStoryMode,
    system: &str,
    charts: &[ChartRevision],
    required: &[String],
    locale: &str,
) -> ChartStories {
    let mut facts = HashSet::new();
    let mut rules = HashSet::new();
    let mut values = std::collections::BTreeMap::new();
    let mut fact_rules = std::collections::BTreeMap::new();
    for chart in charts.iter().filter(|chart| chart.system == system) {
        for fact in &chart.facts {
            if let Some(value) = fact.value.as_ref().filter(|value| !value.is_null()) {
                facts.insert(fact.key.clone());
                values.insert(fact.key.clone(), value.clone());
            }
        }
        for fact in &chart.derived {
            if let Some(value) = fact.value.as_ref().filter(|value| !value.is_null()) {
                facts.insert(fact.key.clone());
                rules.insert(fact.rule_id.clone());
                values.insert(fact.key.clone(), value.clone());
                fact_rules.insert(fact.key.clone(), fact.rule_id.clone());
            }
        }
    }
    calculated_fallback_from_evidence(
        mode,
        system,
        required,
        &facts,
        &rules,
        &values,
        &fact_rules,
        locale,
    )
}

pub fn calculated_fallback_from_evidence(
    mode: ChartStoryMode,
    system: &str,
    required: &[String],
    facts: &HashSet<String>,
    rules: &HashSet<String>,
    values: &std::collections::BTreeMap<String, Value>,
    fact_rules: &std::collections::BTreeMap<String, String>,
    locale: &str,
) -> ChartStories {
    let mut topics_without_facts = Vec::new();
    let all_chapters: Vec<ChartStoryChapter> = required
        .iter()
        .map(|topic| {
            let aliases = topic_aliases(topic);
            let mut fact_keys: Vec<String> = facts
                .iter()
                .filter(|key| {
                    aliases
                        .iter()
                        .any(|alias| fact_key_matches_alias(key, alias))
                })
                .cloned()
                .collect();
            fact_keys.sort();
            fact_keys.dedup();
            let mut rule_ids: Vec<String> = fact_keys
                .iter()
                .filter_map(|key| fact_rules.get(key))
                .filter(|rule| rules.contains(*rule))
                .cloned()
                .collect();
            rule_ids.sort();
            rule_ids.dedup();
            let descriptions: Vec<String> = fact_keys
                .iter()
                .filter_map(|key| values.get(key).map(|value| format!("{key} = {value}")))
                .collect();
            let rule_copy: Vec<&str> = rule_ids
                .iter()
                .filter_map(|rule| reviewed_rule_copy(rule))
                .collect();
            if aliases.is_empty() {
                fact_keys.clear();
                rule_ids.clear();
            }
            let (card_text, detail, limitation) = if descriptions.is_empty() {
                topics_without_facts.push(topic.clone());
                if locale == "th" {
                    (
                        "ยังไม่มีข้อมูลคำนวณที่รองรับหัวข้อนี้".to_owned(),
                        vec![
                            "ไม่มีข้อสรุปสำหรับหัวข้อนี้ เนื่องจากข้อมูลคำนวณหรือกฎที่ผ่านการทบทวนไม่เพียงพอ".to_owned(),
                            "จะไม่อนุมานความหมายเกินกว่าข้อเท็จจริงที่คำนวณได้".to_owned(),
                        ],
                        "หัวข้อนี้ยังไม่รองรับจากข้อมูลที่มี".to_owned(),
                    )
                } else {
                    (
                        "No calculated evidence is available for this topic.".to_owned(),
                        vec![
                            "No conclusion is provided because calculated evidence or a reviewed rule is unavailable.".to_owned(),
                            "No meaning will be inferred beyond the calculated evidence.".to_owned(),
                        ],
                        "This topic is unsupported by the available data.".to_owned(),
                    )
                }
            } else {
                let details = descriptions.join("; ");
                if locale == "th" {
                    (
                        format!("ข้อมูลคำนวณ: {details}"),
                        vec![
                            format!("แสดงเฉพาะค่าที่คำนวณได้โดยไม่ตีความเกินหลักฐาน: {details}."),
                            format!("กฎที่ผ่านการทบทวน: {}", rule_copy.join(" ")),
                        ],
                        "เรื่องนี้เป็นผลคำนวณ ไม่ใช่คำทำนาย".to_owned(),
                    )
                } else {
                    (
                        format!("Calculated data: {details}"),
                        vec![
                            format!("Only calculated values are shown; no additional interpretation is inferred: {details}."),
                            format!("Reviewed rule context: {}", rule_copy.join(" ")),
                        ],
                        "These are calculated values, not predictions.".to_owned(),
                    )
                }
            };
            ChartStoryChapter {
                topic: topic.clone(),
                headline: topic.replace('_', " "),
                card_text,
                detail,
                strength: if locale == "th" {
                    "ยังไม่มีข้อสรุปด้านจุดแข็ง".into()
                } else {
                    "No strength conclusion is available.".into()
                },
                tension: if locale == "th" {
                    "ยังไม่มีข้อสรุปด้านความท้าทาย".into()
                } else {
                    "No challenge conclusion is available.".into()
                },
                scenario: if locale == "th" {
                    "ใช้ข้อมูลนี้เป็นจุดเริ่มต้นสำหรับการทบทวน".into()
                } else {
                    "Use this data as a starting point for reflection.".into()
                },
                action: if locale == "th" {
                    "ตรวจสอบข้อเท็จจริงและขอบเขตของข้อมูลก่อนนำไปใช้".into()
                } else {
                    "Check the evidence and its limits before applying it.".into()
                },
                fact_keys,
                rule_ids,
                limitations: vec![limitation],
            }
        })
        .collect();
    let chapters: Vec<ChartStoryChapter> = all_chapters
        .into_iter()
        .filter(|chapter| !topics_without_facts.contains(&chapter.topic))
        .collect();
    let mut supporting_chart_facts: Vec<String> = chapters
        .iter()
        .flat_map(|chapter| chapter.fact_keys.iter().cloned())
        .collect();
    supporting_chart_facts.sort();
    supporting_chart_facts.dedup();
    let story_cards = chapters
        .iter()
        .map(|chapter| ChartStoryCard {
            topic: chapter.topic.clone(),
            headline: chapter.headline.clone(),
            text: chapter.card_text.clone(),
            fact_keys: chapter.fact_keys.clone(),
            rule_ids: chapter.rule_ids.clone(),
            limitations: chapter.limitations.clone(),
        })
        .collect();
    let unavailable = |section: &str| {
        if locale == "th" {
            vec![format!(
                "ไม่มีการตีความหัวข้อ {section} เนื่องจากยังไม่มีหลักฐานหรือกฎที่ผ่านการตรวจสอบรองรับ"
            )]
        } else {
            vec![format!(
                "No {section} interpretation is available without supporting calculated facts or validated rules."
            )]
        }
    };
    ChartStories {
        schema_version: STORIES_SCHEMA_VERSION.into(),
        mode,
        system: system.into(),
        personality: unavailable("personality"),
        strengths: unavailable("strengths"),
        weaknesses: unavailable("weaknesses"),
        emotional_patterns: unavailable("emotional patterns"),
        relationship_patterns: unavailable("relationship patterns"),
        love_language: unavailable("love language"),
        ideal_partner: unavailable("ideal partner"),
        compatible_characteristics: unavailable("compatible characteristics"),
        relationship_challenges: unavailable("relationship challenges"),
        career: unavailable("career"),
        financial_tendencies: unavailable("financial tendencies"),
        life_lessons: unavailable("life lessons"),
        karmic_patterns: unavailable("karmic patterns"),
        compatibility_features: unavailable("compatibility features"),
        supporting_chart_facts,
        story_cards,
        confidence: ChartStoryConfidence::Low,
        limitations: if locale == "th" {
            let mut limitations = vec![
                "นี่คือข้อมูลคำนวณ ไม่ใช่คำทำนายหรือคะแนนความเข้ากันได้".into(),
                "หัวข้อที่ไม่มีหลักฐานหรือกฎที่ผ่านการตรวจสอบจะไม่ถูกตีความ".into(),
            ];
            limitations.extend(
                topics_without_facts
                    .iter()
                    .map(|topic| format!("หัวข้อ {topic} ยังไม่มีหลักฐานหรือกฎที่ผ่านการตรวจสอบ")),
            );
            limitations
        } else {
            let mut limitations = vec![
                "These are calculated facts, not a prediction or compatibility score.".into(),
                "Topics without supporting facts or validated rules are not interpreted.".into(),
            ];
            limitations.extend(
                topics_without_facts
                    .iter()
                    .map(|topic| format!("Topic {topic} lacks validated supporting evidence.")),
            );
            limitations
        },
        chapters,
        unknown_topics: topics_without_facts,
    }
}

fn reviewed_rule_copy(rule: &str) -> Option<&'static str> {
    match rule {
        "western.tropical_longitude_to_sign.v1" => Some(
            "A tropical sign label is derived from the calculated longitude in 30-degree sectors.",
        ),
        "western.sun_sign.date_interval.v1" => {
            Some("Date-only output is limited to signs stable across the local civil-day interval.")
        }
        "bazi.year_boundary.li_chun.v1" => {
            Some("The year boundary follows the configured Li Chun solar-term convention.")
        }
        "bazi.month_boundary.solar_jie.v1" => {
            Some("The month boundary follows the configured solar Jie convention.")
        }
        "bazi.sexagenary_day.jdn.v1" => {
            Some("The day pillar follows the configured Julian-day sexagenary mapping.")
        }
        "bazi.hour_stem_branch.local_civil.v1" => {
            Some("The hour pillar uses the configured local-civil-time convention.")
        }
        _ => None,
    }
}

fn topic_aliases(topic: &str) -> &'static [&'static str] {
    match topic {
        "sun_identity" => &["sun"],
        "moon_emotion" => &["moon"],
        "ascendant" => &["ascendant", "rising"],
        "mercury_communication" => &["mercury"],
        "venus_love" => &["venus"],
        "mars_conflict_action" => &["mars"],
        "dominant_element" | "five_element_balance" | "balance" => &["element"],
        "houses_aspects" => &["house", "aspect"],
        "pillars" => &["pillar"],
        "day_master" => &["day_master"],
        "hidden_stems" => &["hidden_stem"],
        "ten_gods" => &["ten_god"],
        "matrix_a" => &["matrix.a", "matrix_a"],
        "matrix_b" => &["matrix.b", "matrix_b"],
        "matrix_c" => &["matrix.c", "matrix_c"],
        "matrix_d" => &["matrix.d", "matrix_d"],
        "matrix_e" => &["matrix.e", "matrix_e"],
        "life_path" => &["life_path"],
        "life_path_reduction" => &["life_path.reduction", "life_path.steps"],
        "matrix_life_path_distinction" => &["life_path", "matrix.value"],
        "present_numbers" => &["number"],
        "number_positions" => &["position"],
        "k1" => &["k1"],
        "k2" => &["k2"],
        "k3" => &["k3"],
        "k_pattern" => &["k1", "k2", "k3"],
        "behavior_prompts" => &["behavior", "adjustment", "scenario"],
        "work" => &["work", "career", "occupation"],
        "money" => &["money", "finance", "skills", "systems", "obstacle"],
        "love" => &["love", "relationship", "security", "boundary"],
        "partner_pattern" => &["partner", "communication", "relationship"],
        "shadows_adjustments" => &["shadow", "adjustment", "caution"],
        "relationship_style" => &["relationship", "style", "partner"],
        "relationship_cautions" => &["relationship", "caution", "tension"],
        "number_catalog_coverage" => &["number", "catalog", "position", "matrix"],
        "arcana_1" => &["arcana.1", "arcana_1"],
        "arcana_2" => &["arcana.2", "arcana_2"],
        "arcana_3" => &["arcana.3", "arcana_3"],
        "arcana_4" => &["arcana.4", "arcana_4"],
        "arcana_5" => &["arcana.5", "arcana_5"],
        "arcana_6" => &["arcana.6", "arcana_6"],
        "arcana_7" => &["arcana.7", "arcana_7"],
        "arcana_8" => &["arcana.8", "arcana_8"],
        "arcana_9" => &["arcana.9", "arcana_9"],
        "arcana_10" => &["arcana.10", "arcana_10"],
        "karmic_tail" => &["karmic_tail"],
        "soulmate_characteristics" => &["soulmate"],
        "matrix_compatibility" => &["compatibility", "pair"],
        "hour_pillar" => &["hour_pillar"],
        "support" => &["support"],
        "tension_adjustment" => &["tension", "adjustment"],
        "communication" => &["communication"],
        "shared_activity" => &["shared_activity"],
        "independence_security" => &["independence", "security"],
        "decisions" => &["decision"],
        "shared_finance" => &["shared_finance"],
        "change_handling" => &["change"],
        "coverage" => &["coverage"],
        "convergence" => &["convergence"],
        "differences" => &["difference"],
        _ => &[],
    }
}

fn fact_key_matches_alias(key: &str, alias: &str) -> bool {
    let alias_segments: Vec<&str> = alias.split('.').collect();
    key.split('.')
        .collect::<Vec<_>>()
        .windows(alias_segments.len())
        .any(|segments| {
            segments
                .iter()
                .zip(&alias_segments)
                .all(|(key_segment, alias_segment)| {
                    *key_segment == *alias_segment
                        || key_segment
                            .strip_prefix(alias_segment)
                            .is_some_and(|suffix| suffix.starts_with('_'))
                })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::chart_generation::{ChartFact, ChartFactType, DerivedFact, FactStatus};
    use serde_json::json;

    fn chart(system: &str) -> ChartRevision {
        ChartRevision {
            schema_version: "1.0".into(),
            chart_id: "chart-1".into(),
            revision: 1,
            subject_ref: "owner-1".into(),
            system: system.into(),
            school: "test".into(),
            source: json!({}),
            context: json!({}),
            calculation_version: "v1".into(),
            facts: vec![ChartFact {
                id: "western.sun.position".into(),
                key: "western.sun.position".into(),
                fact_type: ChartFactType::Angle,
                value: Some(json!(123.0)),
                status: FactStatus::Computed,
                unit: Some("degree".into()),
                reason: None,
            }],
            derived: vec![DerivedFact {
                id: "western.sun.sign".into(),
                key: "western.sun.sign".into(),
                fact_type: ChartFactType::Enum,
                value: Some(json!("leo")),
                status: FactStatus::Computed,
                inputs: vec!["western.sun.position".into()],
                rule_id: "western.tropical_longitude_to_sign.v1".into(),
                reason: None,
            }],
            uncertainties: vec![],
            review: json!({}),
            consent: json!({}),
        }
    }

    fn valid_json() -> String {
        json!({
            "schema_version": "stories.v1",
            "mode": "personal",
            "system": "western.natal",
            "personality": ["A reflective theme grounded in the supplied Sun fact."],
            "strengths": ["No strength claim is made beyond calculated evidence."],
            "weaknesses": ["No weakness claim is made beyond calculated evidence."],
            "emotional_patterns": ["No emotional pattern is inferred."],
            "relationship_patterns": ["No relationship pattern is inferred."],
            "love_language": ["Not determined by the supplied chart facts."],
            "ideal_partner": ["No specific partner is predicted."],
            "compatible_characteristics": ["No compatibility conclusion is available."],
            "relationship_challenges": ["No relationship challenge is inferred."],
            "career": ["No career outcome is predicted."],
            "financial_tendencies": ["No income or wealth outcome is predicted."],
            "life_lessons": ["No life lesson is inferred."],
            "karmic_patterns": ["No karmic pattern is inferred."],
            "compatibility_features": ["Pair compatibility is unavailable for a personal chart."],
            "supporting_chart_facts": ["western.sun.sign"],
            "story_cards": [{
                "topic": "sun_identity",
                "headline": "Calculated Sun",
                "text": "The calculated Sun sign is Leo.",
                "fact_keys": ["western.sun.sign"],
                "rule_ids": ["western.tropical_longitude_to_sign.v1"],
                "limitations": ["This is not a prediction."]
            }],
            "confidence": "moderate",
            "limitations": ["Only the supplied calculated Sun fact is interpreted."],
            "chapters": [{
                "topic": "sun_identity",
                "headline": "Calculated Sun",
                "card_text": "The calculated Sun sign is Leo.",
                "detail": ["The calculated value is Leo.", "No additional interpretation is inferred."],
                "strength": "No interpretation is inferred.",
                "tension": "No challenge is inferred.",
                "scenario": "Reflect on the recorded value.",
                "action": "Review the calculation convention.",
                "fact_keys": ["western.sun.sign"],
                "rule_ids": ["western.tropical_longitude_to_sign.v1"],
                "limitations": ["This is not a prediction."]
            }],
            "unknown_topics": []
        })
        .to_string()
    }

    #[test]
    fn parses_only_strict_fully_grounded_stories() {
        let required = vec!["sun_identity".to_owned()];
        let facts = HashSet::from([
            "western.sun.position".into(),
            "western.sun.sign".into(),
            "bazi.year_pillar".into(),
        ]);
        let rules = HashSet::from([
            "western.tropical_longitude_to_sign.v1".into(),
            "bazi.year_boundary.li_chun.v1".into(),
        ]);
        let context = ChartStoriesContext {
            mode: ChartStoryMode::Personal,
            system: "western.natal",
            fact_keys: &facts,
            rule_ids: &rules,
            required_topics: &required,
            sensitive_values: &[],
        };
        assert!(parse_and_validate(&valid_json(), &context).is_ok());

        let extra = valid_json().replace(
            "\"unknown_topics\":[]",
            "\"unknown_topics\":[],\"unsupported\":true",
        );
        assert!(parse_and_validate(&extra, &context).is_err());
        let cross_system = valid_json().replace("western.sun.sign", "bazi.year_pillar");
        assert!(parse_and_validate(&cross_system, &context).is_err());
        let missing_rule =
            valid_json().replace("western.tropical_longitude_to_sign.v1", "invented.rule.v1");
        assert!(parse_and_validate(&missing_rule, &context).is_err());
        let cross_system_rule = valid_json().replace(
            "western.tropical_longitude_to_sign.v1",
            "bazi.year_boundary.li_chun.v1",
        );
        assert!(parse_and_validate(&cross_system_rule, &context).is_err());
        let duplicate = valid_json().replacen(
            "\"schema_version\":\"stories.v1\"",
            "\"schema_version\":\"stories.v1\",\"schema_version\":\"stories.v1\"",
            1,
        );
        assert!(parse_and_validate(&duplicate, &context).is_err());
        let empty = valid_json().replace("\"headline\":\"Calculated Sun\"", "\"headline\":\" \"");
        assert!(parse_and_validate(&empty, &context).is_err());
        let no_detail = valid_json().replace(
            "\"detail\":[\"The calculated value is Leo.\",\"No additional interpretation is inferred.\"]",
            "\"detail\":[\"Only one paragraph\"]",
        );
        assert!(parse_and_validate(&no_detail, &context).is_err());
        let empty_detail = valid_json().replace(
            "\"detail\":[\"The calculated value is Leo.\",\"No additional interpretation is inferred.\"]",
            "\"detail\":[\"The calculated value is Leo.\",\" \"]",
        );
        assert!(parse_and_validate(&empty_detail, &context).is_err());
        let too_many_detail = valid_json().replace(
            "\"detail\":[\"The calculated value is Leo.\",\"No additional interpretation is inferred.\"]",
            "\"detail\":[\"P1\",\"P2\",\"P3\",\"P4\",\"P5\"]",
        );
        assert!(parse_and_validate(&too_many_detail, &context).is_err());
        let generated_score = valid_json().replace(
            "No compatibility conclusion is available.",
            "Compatibility score is 8/10.",
        );
        assert!(parse_and_validate(&generated_score, &context).is_err());
    }

    #[test]
    fn rejects_private_values_and_missing_topic_coverage() {
        let required = vec!["sun_identity".to_owned(), "moon_emotion".to_owned()];
        let facts = HashSet::from(["western.sun.sign".into()]);
        let rules = HashSet::from(["western.tropical_longitude_to_sign.v1".into()]);
        let context = ChartStoriesContext {
            mode: ChartStoryMode::Personal,
            system: "western.natal",
            fact_keys: &facts,
            rule_ids: &rules,
            required_topics: &required,
            sensitive_values: &["1990-01-01".into()],
        };
        assert!(parse_and_validate(&valid_json(), &context).is_err());
        let private = valid_json().replace(
            "calculated Sun sign is Leo",
            "calculated Sun sign is Leo, born 1990-01-01",
        );
        assert!(parse_and_validate(&private, &context).is_err());
    }

    #[test]
    fn fallback_only_mentions_present_calculated_values() {
        let required = vec!["sun_identity".into(), "ascendant".into()];
        let fallback = calculated_fallback(
            ChartStoryMode::Personal,
            "western.natal",
            &[chart("western.natal")],
            &required,
            "en",
        );
        assert!(fallback.chapters[0].card_text.contains("western.sun.sign"));
        assert_eq!(fallback.unknown_topics, vec!["ascendant"]);
        assert_eq!(fallback.chapters.len(), 1);
        assert!(fallback
            .story_cards
            .iter()
            .all(|card| card.topic != "ascendant"));
        let facts = HashSet::from(["western.sun.position".into(), "western.sun.sign".into()]);
        let rules = HashSet::from(["western.tropical_longitude_to_sign.v1".into()]);
        let context = ChartStoriesContext {
            mode: ChartStoryMode::Personal,
            system: "western.natal",
            fact_keys: &facts,
            rule_ids: &rules,
            required_topics: &required,
            sensitive_values: &[],
        };
        assert!(validate(&fallback, &context).is_ok());
    }

    #[test]
    fn unsupported_matrix_topics_remain_explicitly_unavailable() {
        let required = required_topics(ChartStoryMode::Personal, "matrix", &[]);
        for topic in [
            "matrix_a",
            "arcana_1",
            "arcana_10",
            "karmic_tail",
            "soulmate_characteristics",
            "matrix_compatibility",
        ] {
            assert!(required.iter().any(|required| required == topic));
        }
        let fallback =
            calculated_fallback(ChartStoryMode::Personal, "matrix", &[], &required, "en");
        assert!(fallback.chapters.is_empty());
        assert_eq!(fallback.unknown_topics, required);
        assert!(fallback
            .limitations
            .iter()
            .any(|item| item.contains("arcana_10")));
    }

    #[test]
    fn matrix_arcana_fallback_matches_exact_numbered_fact_keys() {
        let required = vec!["arcana_1".into(), "arcana_10".into()];
        let facts = HashSet::from([
            "matrix.arcana.1.position".to_owned(),
            "matrix.arcana.10.position".to_owned(),
        ]);
        let values = std::collections::BTreeMap::from([
            ("matrix.arcana.1.position".into(), json!(1)),
            ("matrix.arcana.10.position".into(), json!(10)),
        ]);
        let fallback = calculated_fallback_from_evidence(
            ChartStoryMode::Personal,
            "matrix",
            &required,
            &facts,
            &HashSet::new(),
            &values,
            &std::collections::BTreeMap::new(),
            "en",
        );
        assert_eq!(
            fallback.chapters[0].fact_keys,
            vec!["matrix.arcana.1.position"]
        );
        assert_eq!(
            fallback.chapters[1].fact_keys,
            vec!["matrix.arcana.10.position"]
        );
    }

    #[test]
    fn cache_keys_rotate_for_owner_revision_prompt_and_consent_inputs() {
        let revisions = vec!["revision-a".to_owned()];
        let base = cache_key(
            "owner",
            &revisions,
            "western.natal",
            "th",
            "stories.v1",
            "model-v1",
            "consent-1",
            None,
        );
        assert_ne!(
            base,
            cache_key(
                "owner",
                &["revision-b".into()],
                "western.natal",
                "th",
                "stories.v1",
                "model-v1",
                "consent-1",
                None
            )
        );
        assert_ne!(
            base,
            cache_key(
                "another-owner",
                &revisions,
                "western.natal",
                "th",
                "stories.v1",
                "model-v1",
                "consent-1",
                None
            )
        );
        assert_ne!(
            base,
            cache_key(
                "owner",
                &revisions,
                "bazi.four-pillars",
                "th",
                "stories.v1",
                "model-v1",
                "consent-1",
                None
            )
        );
        assert_ne!(
            base,
            cache_key(
                "owner",
                &revisions,
                "western.natal",
                "en",
                "stories.v1",
                "model-v1",
                "consent-1",
                None
            )
        );
        assert_ne!(
            base,
            cache_key(
                "owner",
                &revisions,
                "western.natal",
                "th",
                "stories.v1",
                "model-v2",
                "consent-1",
                None
            )
        );
        assert_ne!(
            base,
            cache_key(
                "owner",
                &revisions,
                "western.natal",
                "th",
                "stories.v2",
                "model-v1",
                "consent-1",
                None
            )
        );
        assert_ne!(
            base,
            cache_key(
                "owner",
                &revisions,
                "western.natal",
                "th",
                "stories.v1",
                "model-v1",
                "consent-2",
                None
            )
        );
    }
}
