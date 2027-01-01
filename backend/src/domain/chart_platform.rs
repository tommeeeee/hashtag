//! Versioned, system-neutral chart data contracts.
//!
//! Chart facts are intentionally separate from persona search vectors. A registry
//! entry must be explicitly installed before any non-import capability is enabled.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const CHART_SCHEMA_VERSION: &str = "1.0";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceDocument {
    pub document_ref: String,
    pub owner_ref: String,
    pub kind: SourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retention_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Image,
    Document,
    Manual,
    Import,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartSource {
    pub kind: SourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extractor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_hash: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartContext {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_precision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zodiac: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub house_system: Option<String>,
    #[serde(flatten)]
    pub system_context: BTreeMap<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactStatus {
    Observed,
    Computed,
    UserCorrected,
    Unknown,
    Ambiguous,
    Conflicting,
    NotApplicable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FactValue {
    Angle { value: Option<f64> },
    Instant { value: Option<String> },
    Interval { value: Option<IntervalValue> },
    Enum { value: Option<String> },
    Quantity { value: Option<f64> },
    Text { value: Option<String> },
    EntityRef { value: Option<EntityRefValue> },
    OrderedList { value: Option<Vec<Value>> },
    GraphEdge { value: Option<GraphEdgeValue> },
}

impl FactValue {
    pub fn fact_type(&self) -> FactType {
        match self {
            Self::Angle { .. } => FactType::Angle,
            Self::Instant { .. } => FactType::Instant,
            Self::Interval { .. } => FactType::Interval,
            Self::Enum { .. } => FactType::Enum,
            Self::Quantity { .. } => FactType::Quantity,
            Self::Text { .. } => FactType::Text,
            Self::EntityRef { .. } => FactType::EntityRef,
            Self::OrderedList { .. } => FactType::OrderedList,
            Self::GraphEdge { .. } => FactType::GraphEdge,
        }
    }

    fn has_value(&self) -> bool {
        match self {
            Self::Angle { value } => value.is_some(),
            Self::Instant { value } => value.is_some(),
            Self::Interval { value } => value.is_some(),
            Self::Enum { value } => value.is_some(),
            Self::Quantity { value } => value.is_some(),
            Self::Text { value } => value.is_some(),
            Self::EntityRef { value } => value.is_some(),
            Self::OrderedList { value } => value.is_some(),
            Self::GraphEdge { value } => value.is_some(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IntervalValue {
    pub start: Value,
    pub end: Value,
    #[serde(default)]
    pub start_inclusive: bool,
    #[serde(default)]
    pub end_inclusive: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntityRefValue {
    pub namespace: String,
    pub entity_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphEdgeValue {
    pub source: EntityRefValue,
    pub target: EntityRefValue,
    pub relation: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FactEvidence {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bbox_norm: Option<[f64; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_redacted: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_hash: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FactCorrection {
    pub corrected_at: String,
    pub corrected_by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_value: Option<FactValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corrected_value: Option<FactValue>,
    pub previous_status: FactStatus,
    pub corrected_status: FactStatus,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedFact {
    pub id: String,
    pub key: String,
    #[serde(flatten)]
    pub value: FactValue,
    pub status: FactStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<FactEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extractor_confidence: Option<f64>,
    #[serde(default)]
    pub corrections: Vec<FactCorrection>,
    #[serde(default)]
    pub extensions: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactType {
    Angle,
    Instant,
    Interval,
    Enum,
    Quantity,
    Text,
    EntityRef,
    OrderedList,
    GraphEdge,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DerivedFact {
    pub id: String,
    pub key: String,
    #[serde(flatten)]
    pub value: FactValue,
    pub status: FactStatus,
    pub inputs: Vec<String>,
    pub rule_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    #[serde(default)]
    pub extensions: BTreeMap<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    Pending,
    Confirmed,
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartReview {
    pub status: ReviewStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed_revision: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartConsent {
    #[serde(default)]
    pub allow_image_read: bool,
    #[serde(default)]
    pub allow_external_vision: bool,
    #[serde(default)]
    pub allow_persistence: bool,
    #[serde(default)]
    pub use_for_matching: bool,
    #[serde(default)]
    pub allow_disclosure: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartRevision {
    pub schema_version: String,
    pub chart_id: String,
    pub revision: u32,
    pub subject_ref: String,
    pub system: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub school: Option<String>,
    pub source: ChartSource,
    #[serde(default)]
    pub context: ChartContext,
    #[serde(default)]
    pub facts: Vec<ObservedFact>,
    #[serde(default)]
    pub derived: Vec<DerivedFact>,
    pub review: ChartReview,
    #[serde(default)]
    pub consent: ChartConsent,
}

impl ChartRevision {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version.trim().is_empty()
            || self.chart_id.trim().is_empty()
            || self.subject_ref.trim().is_empty()
            || self.system.trim().is_empty()
            || self.revision == 0
        {
            return Err("Chart revision is missing a required identity field".into());
        }

        for fact in &self.facts {
            validate_fact(&fact.id, &fact.key, fact.status, &fact.value)?;
            if fact
                .evidence
                .as_ref()
                .and_then(|evidence| evidence.bbox_norm)
                .is_some_and(|bbox| {
                    bbox.iter().any(|coordinate| {
                        !coordinate.is_finite() || !(0.0..=1.0).contains(coordinate)
                    })
                })
            {
                return Err(format!(
                    "Fact {} has an invalid normalized evidence box",
                    fact.id
                ));
            }
            if fact.extractor_confidence.is_some_and(|confidence| {
                !confidence.is_finite() || !(0.0..=1.0).contains(&confidence)
            }) {
                return Err(format!(
                    "Fact {} has an invalid extractor confidence",
                    fact.id
                ));
            }
        }
        for fact in &self.derived {
            validate_fact(&fact.id, &fact.key, fact.status, &fact.value)?;
            if fact.rule_id.trim().is_empty() {
                return Err(format!("Derived fact {} is missing its rule id", fact.id));
            }
        }
        if self.review.status == ReviewStatus::Confirmed
            && self.review.confirmed_revision != Some(self.revision)
        {
            return Err("A confirmed review must identify this chart revision".into());
        }
        Ok(())
    }
}

fn validate_fact(id: &str, key: &str, status: FactStatus, value: &FactValue) -> Result<(), String> {
    if id.trim().is_empty() || key.trim().is_empty() {
        return Err("Chart fact is missing an id or key".into());
    }
    if matches!(status, FactStatus::Unknown | FactStatus::NotApplicable) && value.has_value() {
        return Err(format!(
            "Fact {id} cannot have a value when its status is {status:?}"
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvaluationDirection {
    AToB,
    BToA,
    Mutual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvaluationSignal {
    Positive,
    Tension,
    Neutral,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvaluationCoverage {
    Complete,
    Partial,
    Insufficient,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvaluationEvidence {
    pub chart_id: String,
    pub revision: u32,
    pub fact_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvaluationFinding {
    pub signal: EvaluationSignal,
    pub evidence_ids: Vec<String>,
    pub permitted_explanation: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PairEvaluation {
    pub schema_version: String,
    pub evaluation_id: String,
    pub chart_a_id: String,
    pub chart_a_revision: u32,
    pub chart_b_id: String,
    pub chart_b_revision: u32,
    pub system: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub school: Option<String>,
    pub rule_version: String,
    pub direction: EvaluationDirection,
    pub evidence: Vec<EvaluationEvidence>,
    pub findings: Vec<EvaluationFinding>,
    pub coverage: EvaluationCoverage,
    pub uncertainties: Vec<String>,
    pub missing_prerequisites: Vec<String>,
    pub expires_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Interpretation {
    pub schema_version: String,
    pub interpretation_id: String,
    pub chart_id: String,
    pub revision: u32,
    pub system: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub school: Option<String>,
    pub rule_version: String,
    pub evidence_fact_ids: Vec<String>,
    pub findings: Vec<EvaluationFinding>,
    pub coverage: EvaluationCoverage,
    pub uncertainties: Vec<String>,
    pub missing_prerequisites: Vec<String>,
    pub expires_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegistryCapability {
    ImportOnly,
    VerifiedExtraction,
    ReviewedRules,
    PairScoring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegistryOperation {
    Detect,
    ExtractSchema,
    Normalize,
    Validate,
    Derive,
    Compare,
    Explain,
    Redact,
    Migrate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChartSystemRegistration {
    pub system: String,
    pub schema_version: String,
    pub capability: RegistryCapability,
    pub operations: Vec<RegistryOperation>,
}

impl ChartSystemRegistration {
    pub fn import_only(system: impl Into<String>) -> Self {
        Self {
            system: system.into(),
            schema_version: CHART_SCHEMA_VERSION.into(),
            capability: RegistryCapability::ImportOnly,
            operations: Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct ChartSystemRegistry {
    entries: BTreeMap<String, ChartSystemRegistration>,
}

impl ChartSystemRegistry {
    pub fn register(&mut self, entry: ChartSystemRegistration) -> Result<(), String> {
        if entry.system.trim().is_empty() || entry.schema_version.trim().is_empty() {
            return Err("Chart system and schema version must not be empty".into());
        }
        if self.entries.contains_key(&entry.system) {
            return Err(format!(
                "Chart system {} is already registered",
                entry.system
            ));
        }
        let required_operations: &[RegistryOperation] = match entry.capability {
            RegistryCapability::ImportOnly => &[],
            RegistryCapability::VerifiedExtraction => &[
                RegistryOperation::Detect,
                RegistryOperation::ExtractSchema,
                RegistryOperation::Normalize,
                RegistryOperation::Validate,
                RegistryOperation::Redact,
            ],
            RegistryCapability::ReviewedRules | RegistryCapability::PairScoring => &[
                RegistryOperation::Detect,
                RegistryOperation::ExtractSchema,
                RegistryOperation::Normalize,
                RegistryOperation::Validate,
                RegistryOperation::Derive,
                RegistryOperation::Compare,
                RegistryOperation::Explain,
                RegistryOperation::Redact,
            ],
        };
        if required_operations
            .iter()
            .any(|operation| !entry.operations.contains(operation))
        {
            return Err(format!(
                "Chart system {} does not implement the operations required for {:?}",
                entry.system, entry.capability
            ));
        }
        self.entries.insert(entry.system.clone(), entry);
        Ok(())
    }

    pub fn resolve(&self, system: &str) -> ChartSystemRegistration {
        self.entries
            .get(system)
            .cloned()
            .unwrap_or_else(|| ChartSystemRegistration::import_only(system))
    }

    pub fn is_registered(&self, system: &str) -> bool {
        self.entries.contains_key(system)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn chart_fixture_round_trips_every_fact_status_and_value_kind() {
        let fixture = include_str!("../../fixtures/chart-platform/chart_revision_v1.json");
        let chart: ChartRevision = serde_json::from_str(fixture).unwrap();
        chart.validate().unwrap();

        let statuses = chart
            .facts
            .iter()
            .map(|fact| fact.status)
            .chain(chart.derived.iter().map(|fact| fact.status))
            .collect::<BTreeSet<_>>();
        assert_eq!(
            statuses,
            [
                FactStatus::Observed,
                FactStatus::Computed,
                FactStatus::UserCorrected,
                FactStatus::Unknown,
                FactStatus::Ambiguous,
                FactStatus::Conflicting,
                FactStatus::NotApplicable,
            ]
            .into_iter()
            .collect()
        );

        let value_types = chart
            .facts
            .iter()
            .map(|fact| fact.value.fact_type())
            .chain(chart.derived.iter().map(|fact| fact.value.fact_type()))
            .collect::<BTreeSet<_>>();
        assert_eq!(
            value_types,
            [
                FactType::Angle,
                FactType::Instant,
                FactType::Interval,
                FactType::Enum,
                FactType::Quantity,
                FactType::Text,
                FactType::EntityRef,
                FactType::OrderedList,
                FactType::GraphEdge,
            ]
            .into_iter()
            .collect()
        );

        let encoded = serde_json::to_value(&chart).unwrap();
        assert_eq!(encoded, serde_json::from_str::<Value>(fixture).unwrap());
        assert!(!encoded.to_string().contains("embedding"));
        assert!(!encoded.to_string().contains("score"));
    }

    #[test]
    fn pair_evaluation_fixture_round_trips_without_numeric_scores() {
        let fixture = include_str!("../../fixtures/chart-platform/pair_evaluation_v1.json");
        let evaluation: PairEvaluation = serde_json::from_str(fixture).unwrap();
        let encoded = serde_json::to_value(evaluation).unwrap();
        assert_eq!(encoded, serde_json::from_str::<Value>(fixture).unwrap());
        assert!(encoded.get("score").is_none());
    }

    #[test]
    fn interpretation_fixture_round_trips_without_numeric_scores() {
        let fixture = include_str!("../../fixtures/chart-platform/interpretation_v1.json");
        let interpretation: Interpretation = serde_json::from_str(fixture).unwrap();
        let encoded = serde_json::to_value(interpretation).unwrap();
        assert_eq!(encoded, serde_json::from_str::<Value>(fixture).unwrap());
        assert!(encoded.get("score").is_none());
    }

    #[test]
    fn source_document_fixture_round_trips() {
        let fixture = include_str!("../../fixtures/chart-platform/source_document_v1.json");
        let document: SourceDocument = serde_json::from_str(fixture).unwrap();
        let encoded = serde_json::to_value(document).unwrap();
        assert_eq!(encoded, serde_json::from_str::<Value>(fixture).unwrap());
    }

    #[test]
    fn registry_keeps_unknown_systems_import_only_until_explicit_registration() {
        let mut registry = ChartSystemRegistry::default();
        let unknown = registry.resolve("new.school.system");
        assert_eq!(unknown.capability, RegistryCapability::ImportOnly);
        assert!(unknown.operations.is_empty());
        assert!(!registry.is_registered("new.school.system"));

        let registration = ChartSystemRegistration {
            system: "new.school.system".into(),
            schema_version: CHART_SCHEMA_VERSION.into(),
            capability: RegistryCapability::VerifiedExtraction,
            operations: vec![
                RegistryOperation::Detect,
                RegistryOperation::ExtractSchema,
                RegistryOperation::Normalize,
                RegistryOperation::Validate,
                RegistryOperation::Redact,
            ],
        };
        registry.register(registration.clone()).unwrap();
        assert_eq!(registry.resolve("new.school.system"), registration);
        assert!(registry.register(registration).is_err());
        assert!(registry
            .register(ChartSystemRegistration {
                system: "unreviewed.score.system".into(),
                schema_version: CHART_SCHEMA_VERSION.into(),
                capability: RegistryCapability::PairScoring,
                operations: Vec::new(),
            })
            .is_err());
    }

    #[test]
    fn chart_validation_rejects_values_for_unknown_facts() {
        let fixture = include_str!("../../fixtures/chart-platform/chart_revision_v1.json");
        let mut chart: ChartRevision = serde_json::from_str(fixture).unwrap();
        chart.facts[9].value = FactValue::Text {
            value: Some("should not exist".into()),
        };
        assert!(chart.validate().is_err());
    }

    #[test]
    fn chart_validation_rejects_out_of_range_evidence_boxes() {
        let fixture = include_str!("../../fixtures/chart-platform/chart_revision_v1.json");
        let mut chart: ChartRevision = serde_json::from_str(fixture).unwrap();
        chart.facts[0].evidence.as_mut().unwrap().bbox_norm = Some([0.1, 0.2, 1.1, 0.25]);
        assert!(chart.validate().is_err());
    }

    #[test]
    fn schema_files_are_valid_json_and_migration_contains_no_vector_storage() {
        for schema in [
            include_str!("../../schemas/chart_revision.v1.schema.json"),
            include_str!("../../schemas/source_document.v1.schema.json"),
            include_str!("../../schemas/interpretation.v1.schema.json"),
            include_str!("../../schemas/pair_evaluation.v1.schema.json"),
        ] {
            let parsed: Value = serde_json::from_str(schema).unwrap();
            assert!(parsed.get("$schema").is_some());
        }

        let migration = include_str!("../../migrations/009_chart_platform.sql").to_lowercase();
        assert!(!migration.contains("embedding"));
        assert!(!migration.contains("vector"));
    }
}
