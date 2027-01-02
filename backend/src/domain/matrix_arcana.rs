use super::chart_generation::{
    ChartFact, ChartFactType, DerivedFact, FactStatus, CHART_SCHEMA_VERSION,
};
use chrono::{Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

pub const MATRIX_RULESET_ID: &str = "hashtag-matrix-v1";
pub const MATRIX_CALCULATION_VERSION: &str = "hashtag-matrix-v1";
pub const MATRIX_SYSTEM: &str = "matrix.arcana";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReductionTrace {
    pub input: u32,
    pub steps: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArcanaNumber {
    pub value: u8,
    pub reduction: ReductionTrace,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixPoints {
    pub a: ArcanaNumber,
    pub b: ArcanaNumber,
    pub c: ArcanaNumber,
    pub d: ArcanaNumber,
    pub e: ArcanaNumber,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixLines {
    pub k1: ArcanaNumber,
    pub k2: ArcanaNumber,
    pub k3: ArcanaNumber,
    pub m1: ArcanaNumber,
    pub m2: ArcanaNumber,
    pub l1: ArcanaNumber,
    pub l2: ArcanaNumber,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixArcanaData {
    pub life_path: ArcanaNumber,
    pub points: MatrixPoints,
    pub lines: MatrixLines,
    pub matrix_arcana_present: Vec<u8>,
    pub featured_arcana_1_to_10: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArcanaCatalogEntry {
    pub number: u8,
    pub name_en: String,
    pub name_th: String,
    pub themes: Vec<String>,
    pub supportive_expression: String,
    pub watch_out: String,
    pub reflection_question: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixRuleMetadata {
    pub id: String,
    pub version: String,
    pub source_kind: String,
    pub source_document: String,
    pub tarot_naming_convention: String,
    pub external_sources: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatrixArcanaRevision {
    pub schema_version: String,
    pub chart_id: String,
    pub revision: u32,
    pub subject_ref: String,
    pub system: String,
    pub school: String,
    pub source: Value,
    pub context: Value,
    pub calculation_version: String,
    pub facts: Vec<ChartFact>,
    pub derived: Vec<DerivedFact>,
    pub uncertainties: Vec<String>,
    pub review: Value,
    pub consent: Value,
    pub calculated_at: String,
    pub matrix: MatrixArcanaData,
    pub arcana_catalog: Vec<ArcanaCatalogEntry>,
    pub rule_metadata: MatrixRuleMetadata,
}

pub fn reduce_matrix_number(input: u32) -> ArcanaNumber {
    let mut steps = vec![input];
    let mut value = input;
    while value > 22 {
        value = digit_sum(value);
        steps.push(value);
    }
    ArcanaNumber {
        value: value as u8,
        reduction: ReductionTrace { input, steps },
    }
}

pub fn generate(
    birth_date: &str,
    owner_ref: &str,
    revision: u32,
    astrology_consent: bool,
    use_for_matching: bool,
) -> Result<MatrixArcanaRevision, String> {
    if !astrology_consent {
        return Err("Astrology consent is required before generating Matrix of Destiny".into());
    }
    let date = NaiveDate::parse_from_str(birth_date, "%Y-%m-%d")
        .map_err(|_| "birth_date must use YYYY-MM-DD and be a valid Gregorian date".to_owned())?;
    if !(1800..=2200).contains(&date.year()) {
        return Err("Supported birth dates are from 1800 through 2200".into());
    }
    if date > Utc::now().date_naive() {
        return Err("birth_date cannot be in the future".into());
    }

    let life_path_sum = date
        .format("%Y%m%d")
        .to_string()
        .bytes()
        .map(|digit| u32::from(digit - b'0'))
        .sum();
    let life_path = reduce_life_path(life_path_sum);

    let a = reduce_matrix_number(date.day());
    let b = reduce_matrix_number(date.month());
    let c = reduce_matrix_number(digit_sum(date.year() as u32));
    let d = reduce_matrix_number(u32::from(a.value) + u32::from(b.value) + u32::from(c.value));
    let e = reduce_matrix_number(
        u32::from(a.value) + u32::from(b.value) + u32::from(c.value) + u32::from(d.value),
    );
    let k1 = d.clone();
    let k2 = reduce_matrix_number(u32::from(d.value) + u32::from(e.value));
    let k3 = reduce_matrix_number(u32::from(d.value) + u32::from(k2.value));
    let m1 = reduce_matrix_number(u32::from(c.value) + u32::from(e.value));
    let m2 = reduce_matrix_number(u32::from(c.value) + u32::from(m1.value));
    let l1 = k2.clone();
    let l2 = k3.clone();

    let points = MatrixPoints { a, b, c, d, e };
    let lines = MatrixLines {
        k1,
        k2,
        k3,
        m1,
        m2,
        l1,
        l2,
    };
    let matrix_arcana_present = distinct_matrix_numbers(&points, &lines);
    let featured_arcana_1_to_10 = matrix_arcana_present
        .iter()
        .copied()
        .filter(|number| (1..=10).contains(number))
        .rev()
        .collect();
    let matrix = MatrixArcanaData {
        life_path,
        points,
        lines,
        matrix_arcana_present,
        featured_arcana_1_to_10,
    };
    let rule_metadata = MatrixRuleMetadata {
        id: MATRIX_RULESET_ID.into(),
        version: MATRIX_CALCULATION_VERSION.into(),
        source_kind: "owner_provided_product_convention".into(),
        source_document: "COPILOT_CHART_STORIES_TH.md section 3".into(),
        tarot_naming_convention: "Matrix order: 8 Justice, 11 Strength".into(),
        external_sources: vec![],
    };
    let mut chart = MatrixArcanaRevision {
        schema_version: CHART_SCHEMA_VERSION.into(),
        chart_id: Uuid::new_v4().to_string(),
        revision,
        subject_ref: owner_ref.into(),
        system: MATRIX_SYSTEM.into(),
        school: MATRIX_RULESET_ID.into(),
        source: json!({
            "kind":"profile_details",
            "input":"profile_details.birth_date",
            "birth_date":date.to_string(),
            "rule_metadata":rule_metadata.clone()
        }),
        context: json!({
            "birth_date":date.to_string(),
            "input_precision":"exact_local_gregorian_date",
            "conventions":{
                "life_path":"sum every Gregorian birth-date digit; repeatedly sum digits until one digit",
                "matrix_reduction":"sum digits only while value exceeds 22; do not use modulo",
                "month_position":"use Gregorian month number without reduction",
                "ignored_inputs":["birth_time","birth_place","timezone","mbti_type"],
                "featured_arcana":"distinct matrix values from 1 through 10, sorted descending"
            }
        }),
        calculation_version: MATRIX_CALCULATION_VERSION.into(),
        facts: Vec::new(),
        derived: Vec::new(),
        uncertainties: Vec::new(),
        review: json!({"status":"pending","confirmed_revision":null}),
        consent: json!({
            "astrology_consent":astrology_consent,
            "use_for_matching":use_for_matching,
            "allow_external_vision":false
        }),
        calculated_at: Utc::now().to_rfc3339(),
        matrix,
        arcana_catalog: arcana_catalog(),
        rule_metadata,
    };
    add_audit_facts(&mut chart);
    Ok(chart)
}

fn reduce_life_path(input: u32) -> ArcanaNumber {
    let mut steps = vec![input];
    let mut value = input;
    while value >= 10 {
        value = digit_sum(value);
        steps.push(value);
    }
    ArcanaNumber {
        value: value as u8,
        reduction: ReductionTrace { input, steps },
    }
}

fn digit_sum(value: u32) -> u32 {
    value
        .to_string()
        .bytes()
        .map(|digit| u32::from(digit - b'0'))
        .sum()
}

fn distinct_matrix_numbers(points: &MatrixPoints, lines: &MatrixLines) -> Vec<u8> {
    let mut values = vec![
        points.a.value,
        points.b.value,
        points.c.value,
        points.d.value,
        points.e.value,
        lines.k1.value,
        lines.k2.value,
        lines.k3.value,
        lines.m1.value,
        lines.m2.value,
        lines.l1.value,
        lines.l2.value,
    ];
    values.sort_unstable();
    values.dedup();
    values
}

fn add_audit_facts(chart: &mut MatrixArcanaRevision) {
    let birth_date = chart.context["birth_date"].as_str().unwrap_or_default();
    chart.facts.push(ChartFact {
        id: "matrix.birth_date".into(),
        key: "birth_date".into(),
        fact_type: ChartFactType::Text,
        value: Some(json!(birth_date)),
        status: FactStatus::Observed,
        unit: None,
        reason: None,
    });
    let life_path = &chart.matrix.life_path;
    chart.derived.push(derived_fact(
        "matrix.life_path",
        "life_path",
        json!({"value":life_path.value,"reduction":life_path.reduction}),
        vec!["birth_date".into()],
        "hashtag_matrix.life_path.digit_sum.v1",
    ));
    for (key, number, inputs, rule_id) in [
        (
            "A",
            &chart.matrix.points.a,
            vec!["birth_date.day".into()],
            "hashtag_matrix.position.A.v1",
        ),
        (
            "B",
            &chart.matrix.points.b,
            vec!["birth_date.month".into()],
            "hashtag_matrix.position.B.v1",
        ),
        (
            "C",
            &chart.matrix.points.c,
            vec!["birth_date.year".into()],
            "hashtag_matrix.position.C.v1",
        ),
        (
            "D",
            &chart.matrix.points.d,
            vec!["A".into(), "B".into(), "C".into()],
            "hashtag_matrix.position.D.v1",
        ),
        (
            "E",
            &chart.matrix.points.e,
            vec!["A".into(), "B".into(), "C".into(), "D".into()],
            "hashtag_matrix.position.E.v1",
        ),
        (
            "K1",
            &chart.matrix.lines.k1,
            vec!["D".into()],
            "hashtag_matrix.karmic.K1.v1",
        ),
        (
            "K2",
            &chart.matrix.lines.k2,
            vec!["D".into(), "E".into()],
            "hashtag_matrix.karmic.K2.v1",
        ),
        (
            "K3",
            &chart.matrix.lines.k3,
            vec!["D".into(), "K2".into()],
            "hashtag_matrix.karmic.K3.v1",
        ),
        (
            "M1",
            &chart.matrix.lines.m1,
            vec!["C".into(), "E".into()],
            "hashtag_matrix.money.M1.v1",
        ),
        (
            "M2",
            &chart.matrix.lines.m2,
            vec!["C".into(), "M1".into()],
            "hashtag_matrix.money.M2.app_convention.v1",
        ),
        (
            "L1",
            &chart.matrix.lines.l1,
            vec!["K2".into()],
            "hashtag_matrix.love.L1.v1",
        ),
        (
            "L2",
            &chart.matrix.lines.l2,
            vec!["K3".into()],
            "hashtag_matrix.love.L2.app_convention.v1",
        ),
    ] {
        chart.derived.push(derived_fact(
            &format!("matrix.{key}"),
            key,
            json!({"value":number.value,"reduction":number.reduction}),
            inputs,
            rule_id,
        ));
    }
    chart.derived.push(derived_fact(
        "matrix.featured_arcana_1_to_10",
        "featured_arcana_1_to_10",
        json!(chart.matrix.featured_arcana_1_to_10),
        vec![
            "A".into(),
            "B".into(),
            "C".into(),
            "D".into(),
            "E".into(),
            "K1".into(),
            "K2".into(),
            "K3".into(),
            "M1".into(),
            "M2".into(),
            "L1".into(),
            "L2".into(),
        ],
        "hashtag_matrix.featured_arcana.v1",
    ));
}

fn derived_fact(
    id: &str,
    key: &str,
    value: Value,
    inputs: Vec<String>,
    rule_id: &str,
) -> DerivedFact {
    DerivedFact {
        id: id.into(),
        key: key.into(),
        fact_type: ChartFactType::Object,
        value: Some(value),
        status: FactStatus::Computed,
        inputs,
        rule_id: rule_id.into(),
        reason: None,
    }
}

pub fn arcana_catalog() -> Vec<ArcanaCatalogEntry> {
    [
        (
            "The Magician",
            "魔術師",
            "initiative; skill",
            "Use what is already within reach to begin.",
            "Avoid confusing potential with completed work.",
            "What small, concrete step can you take with the tools you have?",
        ),
        (
            "The High Priestess",
            "女祭司",
            "intuition; reflection",
            "Make room for quiet observation before deciding.",
            "Avoid withholding important thoughts instead of communicating.",
            "What do you know after separating intuition from assumption?",
        ),
        (
            "The Empress",
            "จักรพรรดินี",
            "care; creativity",
            "Nurture ideas and relationships with steady attention.",
            "Avoid giving so much that your own needs disappear.",
            "What deserves care, including your own wellbeing?",
        ),
        (
            "The Emperor",
            "จักรพรรดิ",
            "structure; responsibility",
            "Create clear plans, roles, and dependable boundaries.",
            "Avoid treating control as the only form of safety.",
            "Where would a clear boundary or plan help?",
        ),
        (
            "The Hierophant",
            "มหาปุโรหิต",
            "learning; shared values",
            "Learn from useful traditions and trusted communities.",
            "Avoid following a rule only because it is familiar.",
            "Which values do you choose for yourself?",
        ),
        (
            "The Lovers",
            "คนรัก",
            "connection; choice",
            "Build closeness through honest choices and shared values.",
            "Avoid abandoning your preferences just to be accepted.",
            "What choice would align with both care and self-respect?",
        ),
        (
            "The Chariot",
            "รถศึก",
            "direction; persistence",
            "Choose a direction and keep effort aligned with it.",
            "Avoid pushing ahead without listening or adjusting.",
            "How can you stay determined and responsive at once?",
        ),
        (
            "Justice",
            "ความยุติธรรม",
            "fairness; discernment",
            "Compare evidence, responsibility, and impact before judging.",
            "Avoid demanding perfect certainty before hearing another view.",
            "What would a fair reading of the facts include?",
        ),
        (
            "The Hermit",
            "ฤๅษี",
            "reflection; perspective",
            "Use solitude to clarify what matters and return with perspective.",
            "Avoid turning a pause into prolonged isolation.",
            "What insight could you bring back into conversation?",
        ),
        (
            "Wheel of Fortune",
            "วงล้อแห่งโชคชะตา",
            "change; adaptability",
            "Respond to changing conditions and recognize new openings.",
            "Avoid waiting passively for luck to decide for you.",
            "What is changing, and what remains within your influence?",
        ),
        (
            "Strength",
            "พละกำลัง",
            "patience; courage",
            "Meet strong feelings with patience and steady courage.",
            "Avoid mistaking gentleness for weakness or suppressing needs.",
            "How could you be firm without becoming harsh?",
        ),
        (
            "The Hanged Man",
            "ชายแขวน",
            "pause; perspective",
            "Pause and test a different point of view before acting.",
            "Avoid postponing a necessary choice indefinitely.",
            "What would look different if you changed your angle?",
        ),
        (
            "Death",
            "ความเปลี่ยนแปลง",
            "transition; release",
            "Make space for a transition by releasing what no longer fits.",
            "Avoid treating every ending as failure or literal harm.",
            "What are you ready to finish or update?",
        ),
        (
            "Temperance",
            "ความพอดี",
            "balance; integration",
            "Combine different needs through patience and practical adjustment.",
            "Avoid using compromise to hide an issue that needs naming.",
            "Which two needs can be balanced through a small change?",
        ),
        (
            "The Devil",
            "ปีศาจ",
            "attachment; awareness",
            "Notice habits or attachments that narrow your choices.",
            "Avoid shame; awareness is a starting point, not a verdict.",
            "Where could one more choice create room to move?",
        ),
        (
            "The Tower",
            "หอคอย",
            "disruption; honesty",
            "When a plan is disrupted, identify what is real and rebuild carefully.",
            "Avoid assuming change guarantees disaster.",
            "What can be checked, repaired, or rebuilt first?",
        ),
        (
            "The Star",
            "ดวงดาว",
            "hope; renewal",
            "Reconnect with realistic hope and restorative routines.",
            "Avoid relying on optimism without taking a next step.",
            "What modest action would support the future you hope for?",
        ),
        (
            "The Moon",
            "พระจันทร์",
            "uncertainty; imagination",
            "Move thoughtfully when information or feelings are unclear.",
            "Avoid treating a fear or guess as established fact.",
            "What do you know, and what still needs checking?",
        ),
        (
            "The Sun",
            "พระอาทิตย์",
            "clarity; vitality",
            "Share warmth, clarity, and the work that is going well.",
            "Avoid overlooking limits while celebrating progress.",
            "What is working, and how can you sustain it?",
        ),
        (
            "Judgement",
            "การตื่นรู้",
            "review; renewal",
            "Review past choices with honesty and use what you learned.",
            "Avoid turning reflection into self-punishment.",
            "What lesson can guide a different choice now?",
        ),
        (
            "The World",
            "โลก",
            "completion; integration",
            "Recognize completion and integrate what the experience taught.",
            "Avoid rushing past a meaningful ending or milestone.",
            "What deserves acknowledgment before the next chapter?",
        ),
        (
            "The Fool",
            "คนโง่",
            "openness; beginnings",
            "Approach a new experience with curiosity and sensible awareness.",
            "Avoid confusing openness with ignoring real constraints.",
            "What first step is both brave and grounded?",
        ),
    ]
    .into_iter()
    .enumerate()
    .map(
        |(
            index,
            (name_en, name_th, themes, supportive_expression, watch_out, reflection_question),
        )| {
            ArcanaCatalogEntry {
                number: (index + 1) as u8,
                name_en: name_en.into(),
                name_th: name_th.into(),
                themes: themes.split("; ").map(str::to_owned).collect(),
                supportive_expression: supportive_expression.into(),
                watch_out: watch_out.into(),
                reflection_question: reflection_question.into(),
            }
        },
    )
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn from_fixture(date: &str) -> MatrixArcanaRevision {
        generate(date, "synthetic-subject", 1, true, false).unwrap()
    }

    #[test]
    fn golden_fixture_matches_every_matrix_and_life_path_value() {
        let fixtures: Value = serde_json::from_str(include_str!(
            "../../../e2e/fixtures/birth-chart-acceptance.json"
        ))
        .unwrap();
        let expected = &fixtures["matrix_arcana"]["golden_1999_11_25"];
        let chart = from_fixture(expected["birth_date"].as_str().unwrap());

        assert_eq!(chart.matrix.life_path.value, 1);
        assert_eq!(chart.matrix.life_path.reduction.steps, vec![37, 10, 1]);
        assert_eq!(
            [
                chart.matrix.points.a.value,
                chart.matrix.points.b.value,
                chart.matrix.points.c.value,
                chart.matrix.points.d.value,
                chart.matrix.points.e.value
            ],
            [7, 11, 10, 10, 11]
        );
        assert_eq!(
            [
                chart.matrix.lines.k1.value,
                chart.matrix.lines.k2.value,
                chart.matrix.lines.k3.value
            ],
            [10, 21, 4]
        );
        assert_eq!(
            [chart.matrix.lines.m1.value, chart.matrix.lines.m2.value],
            [21, 4]
        );
        assert_eq!(
            [chart.matrix.lines.l1.value, chart.matrix.lines.l2.value],
            [21, 4]
        );
        assert_eq!(chart.matrix.featured_arcana_1_to_10, vec![10, 7, 4]);
        assert_eq!(chart.matrix.life_path.value, 1);
        assert_eq!(expected["expected"]["life_path_steps"], json!([37, 10, 1]));
        assert_eq!(
            expected["expected"]["matrix_points"],
            json!([7, 11, 10, 10, 11])
        );
        assert_eq!(expected["expected"]["k"], json!([10, 21, 4]));
        assert_eq!(
            expected["expected"]["money"],
            json!([chart.matrix.lines.m1.value, chart.matrix.lines.m2.value])
        );
        assert_eq!(
            expected["expected"]["love"],
            json!([chart.matrix.lines.l1.value, chart.matrix.lines.l2.value])
        );
        assert_eq!(
            expected["expected"]["featured_arcana_1_to_10"],
            json!(chart.matrix.featured_arcana_1_to_10)
        );
    }

    #[test]
    fn synthetic_edge_fixtures_cover_unreduced_22_and_distinct_c_from_d() {
        let fixtures: Value = serde_json::from_str(include_str!(
            "../../../e2e/fixtures/birth-chart-acceptance.json"
        ))
        .unwrap();
        let edges = fixtures["matrix_arcana"]["synthetic_edges"]
            .as_array()
            .unwrap();
        for fixture in edges {
            let chart = from_fixture(fixture["birth_date"].as_str().unwrap());
            let points = [
                chart.matrix.points.a.value,
                chart.matrix.points.b.value,
                chart.matrix.points.c.value,
                chart.matrix.points.d.value,
                chart.matrix.points.e.value,
            ];
            assert_eq!(json!(points), fixture["expected"]["matrix_points"]);
            assert_eq!(
                chart.matrix.points.c.value != chart.matrix.points.d.value,
                fixture["expected"]["c_differs_from_d"].as_bool().unwrap()
            );
        }
        let day_22 = from_fixture("2000-01-22");
        assert_eq!(day_22.matrix.points.a.value, 22);
        assert_eq!(day_22.matrix.points.a.reduction.steps, vec![22]);
    }

    #[test]
    fn reduction_preserves_11_21_22_and_uses_digit_sums_above_22() {
        for value in [11, 21, 22] {
            let result = reduce_matrix_number(value);
            assert_eq!(result.value, value as u8);
            assert_eq!(result.reduction.steps, vec![value]);
        }
        assert_eq!(reduce_matrix_number(23).reduction.steps, vec![23, 5]);
        assert_eq!(reduce_matrix_number(29).reduction.steps, vec![29, 11]);
    }

    #[test]
    fn generation_requires_consent_and_a_supported_gregorian_date() {
        assert!(generate("1999-11-25", "synthetic-subject", 1, false, false).is_err());
        assert!(generate("1999-02-29", "synthetic-subject", 1, true, false).is_err());
        assert!(generate("2201-01-01", "synthetic-subject", 1, true, false).is_err());
    }

    #[test]
    fn catalog_has_all_major_arcana_with_matrix_strength_justice_order() {
        let catalog = arcana_catalog();
        assert_eq!(catalog.len(), 22);
        assert_eq!(
            catalog.iter().map(|entry| entry.number).collect::<Vec<_>>(),
            (1..=22).collect::<Vec<_>>()
        );
        assert_eq!(catalog[7].name_en, "Justice");
        assert_eq!(catalog[10].name_en, "Strength");
        assert_eq!(catalog[0].number, 1);
        assert!(catalog[..10].iter().all(|entry| {
            !entry.supportive_expression.is_empty()
                && !entry.watch_out.is_empty()
                && !entry.reflection_question.is_empty()
        }));
    }

    #[test]
    fn chart_is_date_only_auditable_and_uses_app_specific_rule_metadata() {
        let chart = from_fixture("1999-11-25");
        assert_eq!(chart.system, MATRIX_SYSTEM);
        assert_eq!(chart.rule_metadata.id, MATRIX_RULESET_ID);
        assert_eq!(
            chart.rule_metadata.source_kind,
            "owner_provided_product_convention"
        );
        assert_eq!(
            chart.rule_metadata.tarot_naming_convention,
            "Matrix order: 8 Justice, 11 Strength"
        );
        assert_eq!(
            chart.context["conventions"]["ignored_inputs"],
            json!(["birth_time", "birth_place", "timezone", "mbti_type"])
        );
        assert!(chart.derived.iter().any(|fact| {
            fact.key == "M2" && fact.rule_id == "hashtag_matrix.money.M2.app_convention.v1"
        }));
        assert!(chart.derived.iter().any(|fact| {
            fact.key == "L2" && fact.rule_id == "hashtag_matrix.love.L2.app_convention.v1"
        }));
        let json = serde_json::to_value(chart).unwrap();
        assert!(json["arcana_catalog"].as_array().unwrap().len() == 22);
        assert!(json["facts"].as_array().unwrap().len() == 1);
        assert!(json["derived"].as_array().unwrap().len() >= 13);
    }
}
