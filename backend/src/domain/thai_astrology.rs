//! Import-only representation of Thai astrology material.
//!
//! This module preserves attributed input without calculating chart placements,
//! interpreting folk rules, or evaluating pairs.
use crate::domain::chart_platform::{
    ChartConsent, ChartContext, ChartReview, ChartRevision, ChartSource, ChartSystemRegistration,
    FactStatus, FactValue, ObservedFact, ReviewStatus, SourceKind, CHART_SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const THAI_ASTROLOGY_SYSTEM: &str = "thai_astrology.import";
pub const THAI_ASTROLOGY_IMPORT_VERSION: &str = "1.0";
const FACT_NAMESPACE: &str = "thai_astrology";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThaiFactCategory {
    Lagna,
    House,
    Planet,
    HouseLord,
    FolkMethod,
}

impl ThaiFactCategory {
    fn key(self) -> &'static str {
        match self {
            Self::Lagna => "lagna",
            Self::House => "house",
            Self::Planet => "planet",
            Self::HouseLord => "house_lord",
            Self::FolkMethod => "folk_method",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceReviewStatus {
    NotRetrieved,
    Retrieved,
    ContentReviewed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThaiSourceReference {
    pub id: String,
    pub title: String,
    pub url: String,
    pub review_status: SourceReviewStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessed_on: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThaiAstrologyFact {
    pub id: String,
    pub category: ThaiFactCategory,
    pub label: String,
    pub value: Value,
    pub status: FactStatus,
    pub source_ref: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThaiAstrologyImport {
    pub schema_version: String,
    pub chart_id: String,
    pub revision: u32,
    pub subject_ref: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub school: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub school_source_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar_source_ref: Option<String>,
    #[serde(default)]
    pub sources: Vec<ThaiSourceReference>,
    #[serde(default)]
    pub facts: Vec<ThaiAstrologyFact>,
}

impl ThaiAstrologyImport {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != THAI_ASTROLOGY_IMPORT_VERSION
            || self.chart_id.trim().is_empty()
            || self.revision == 0
            || self.subject_ref.trim().is_empty()
        {
            return Err(
                "Thai astrology import is missing a supported version, identity, or positive revision"
                    .into(),
            );
        }
        for value in [self.school.as_deref(), self.calendar.as_deref()]
            .into_iter()
            .flatten()
        {
            if value.trim().is_empty() {
                return Err("Thai astrology school and calendar labels must not be empty".into());
            }
        }

        let mut source_ids = BTreeSet::new();
        for source in &self.sources {
            if source.id.trim().is_empty()
                || source.title.trim().is_empty()
                || !(source.url.starts_with("https://") || source.url.starts_with("http://"))
            {
                return Err(format!("Thai source {} is incomplete", source.id));
            }
            if !source_ids.insert(source.id.clone()) {
                return Err(format!("Thai source {} is duplicated", source.id));
            }
        }
        for (field, label, source_ref) in [
            (
                "school",
                self.school.as_ref(),
                self.school_source_ref.as_deref(),
            ),
            (
                "calendar",
                self.calendar.as_ref(),
                self.calendar_source_ref.as_deref(),
            ),
        ] {
            match (label, source_ref) {
                (Some(_), Some(source_ref)) if source_ids.contains(source_ref) => {}
                (None, None) => {}
                _ => return Err(format!("Thai {field} label must cite a known source")),
            }
        }

        let mut fact_ids = BTreeSet::new();
        for fact in &self.facts {
            if fact.id.trim().is_empty()
                || fact.label.trim().is_empty()
                || !fact_ids.insert(fact.id.clone())
            {
                return Err(format!(
                    "Thai fact {} is missing an id/label or is duplicated",
                    fact.id
                ));
            }
            if !source_ids.contains(fact.source_ref.as_str()) {
                return Err(format!(
                    "Thai fact {} references an unknown source",
                    fact.id
                ));
            }
            if fact.status == FactStatus::Computed {
                return Err(format!(
                    "Thai fact {} cannot be marked computed by an import-only adapter",
                    fact.id
                ));
            }
            if matches!(fact.status, FactStatus::Unknown | FactStatus::NotApplicable)
                && !fact.value.is_null()
            {
                return Err(format!(
                    "Thai fact {} must use null for unknown or not-applicable values",
                    fact.id
                ));
            }
        }
        Ok(())
    }

    pub fn to_chart_revision(&self) -> Result<ChartRevision, String> {
        self.validate()?;

        let sources = serde_json::to_value(&self.sources)
            .map_err(|error| format!("Could not encode Thai source references: {error}"))?;
        let facts =
            self.facts
                .iter()
                .map(|fact| {
                    let mut extensions = BTreeMap::new();
                    extensions.insert("imported_value".into(), fact.value.clone());
                    extensions.insert("label".into(), json!(fact.label));
                    extensions.insert("source_ref".into(), json!(fact.source_ref));
                    Ok(ObservedFact {
                        id: fact.id.clone(),
                        key: format!("{FACT_NAMESPACE}.{}", fact.category.key()),
                        value: FactValue::Text {
                            value: fact.value.as_str().map(str::to_owned).or_else(|| {
                                (!fact.value.is_null()).then(|| fact.value.to_string())
                            }),
                        },
                        status: fact.status,
                        reason: None,
                        namespace: Some(FACT_NAMESPACE.into()),
                        unit: None,
                        frame: None,
                        evidence: None,
                        extractor_confidence: None,
                        corrections: Vec::new(),
                        extensions,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;

        let mut system_context = BTreeMap::from([
            ("adapter_capability".into(), json!("import_only")),
            ("sources".into(), sources),
        ]);
        if let Some(source_ref) = &self.school_source_ref {
            system_context.insert("school_source_ref".into(), json!(source_ref));
        }
        if let Some(source_ref) = &self.calendar_source_ref {
            system_context.insert("calendar_source_ref".into(), json!(source_ref));
        }

        let chart = ChartRevision {
            schema_version: CHART_SCHEMA_VERSION.into(),
            chart_id: self.chart_id.clone(),
            revision: self.revision,
            subject_ref: self.subject_ref.clone(),
            system: THAI_ASTROLOGY_SYSTEM.into(),
            school: self.school.clone(),
            source: ChartSource {
                kind: SourceKind::Import,
                document_ref: None,
                page: None,
                extractor: None,
                model: None,
                prompt_version: None,
                schema_version: Some(THAI_ASTROLOGY_IMPORT_VERSION.into()),
                input_hash: None,
            },
            context: ChartContext {
                calendar: self.calendar.clone(),
                system_context,
                ..ChartContext::default()
            },
            facts,
            derived: Vec::new(),
            review: ChartReview {
                status: ReviewStatus::Pending,
                confirmed_revision: None,
                reviewed_by: None,
                reviewed_at: None,
            },
            consent: ChartConsent::default(),
        };
        chart.validate()?;
        Ok(chart)
    }
}

pub fn registration() -> ChartSystemRegistration {
    ChartSystemRegistration::import_only(THAI_ASTROLOGY_SYSTEM)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_import() -> ThaiAstrologyImport {
        ThaiAstrologyImport {
            schema_version: THAI_ASTROLOGY_IMPORT_VERSION.into(),
            chart_id: "synthetic-thai-chart".into(),
            revision: 1,
            subject_ref: "synthetic-subject".into(),
            school: Some("synthetic school label".into()),
            school_source_ref: Some("synthetic-source".into()),
            calendar: Some("synthetic calendar label".into()),
            calendar_source_ref: Some("synthetic-source".into()),
            sources: vec![ThaiSourceReference {
                id: "synthetic-source".into(),
                title: "Synthetic fixture source".into(),
                url: "https://example.invalid/synthetic-source".into(),
                review_status: SourceReviewStatus::NotRetrieved,
                accessed_on: None,
            }],
            facts: vec![
                ThaiAstrologyFact {
                    id: "synthetic-lagna".into(),
                    category: ThaiFactCategory::Lagna,
                    label: "synthetic lagna".into(),
                    value: json!("synthetic value"),
                    status: FactStatus::Observed,
                    source_ref: "synthetic-source".into(),
                },
                ThaiAstrologyFact {
                    id: "synthetic-house".into(),
                    category: ThaiFactCategory::House,
                    label: "synthetic house".into(),
                    value: json!("synthetic house"),
                    status: FactStatus::Observed,
                    source_ref: "synthetic-source".into(),
                },
                ThaiAstrologyFact {
                    id: "synthetic-planet".into(),
                    category: ThaiFactCategory::Planet,
                    label: "synthetic planet".into(),
                    value: json!("synthetic planet"),
                    status: FactStatus::Observed,
                    source_ref: "synthetic-source".into(),
                },
                ThaiAstrologyFact {
                    id: "synthetic-house-lord".into(),
                    category: ThaiFactCategory::HouseLord,
                    label: "synthetic house lord".into(),
                    value: json!("synthetic lord"),
                    status: FactStatus::Observed,
                    source_ref: "synthetic-source".into(),
                },
                ThaiAstrologyFact {
                    id: "synthetic-folk-claim".into(),
                    category: ThaiFactCategory::FolkMethod,
                    label: "synthetic folk claim".into(),
                    value: json!({"claim": "synthetic only"}),
                    status: FactStatus::Observed,
                    source_ref: "synthetic-source".into(),
                },
            ],
        }
    }

    #[test]
    fn conversion_preserves_school_calendar_sources_and_distinct_fact_categories() {
        let chart = synthetic_import().to_chart_revision().unwrap();

        assert_eq!(chart.school.as_deref(), Some("synthetic school label"));
        assert_eq!(
            chart.context.calendar.as_deref(),
            Some("synthetic calendar label")
        );
        assert_eq!(
            chart.context.system_context["adapter_capability"],
            "import_only"
        );
        assert_eq!(chart.facts[0].key, "thai_astrology.lagna");
        assert_eq!(chart.facts[1].key, "thai_astrology.house");
        assert_eq!(chart.facts[2].key, "thai_astrology.planet");
        assert_eq!(chart.facts[3].key, "thai_astrology.house_lord");
        assert_eq!(chart.facts[4].key, "thai_astrology.folk_method");
        assert_eq!(chart.facts[4].extensions["label"], "synthetic folk claim");
        assert_eq!(
            chart.facts[4].extensions["imported_value"],
            json!({"claim": "synthetic only"})
        );
        assert_eq!(
            chart.facts[0].value,
            FactValue::Text {
                value: Some("synthetic value".into())
            }
        );
        assert_eq!(
            chart.facts[4].value,
            FactValue::Text {
                value: Some("{\"claim\":\"synthetic only\"}".into())
            }
        );
        assert!(chart.derived.is_empty());
        assert_eq!(
            chart.context.system_context["sources"][0]["review_status"],
            "not_retrieved"
        );
        assert_eq!(
            chart.context.system_context["school_source_ref"],
            "synthetic-source"
        );
        assert_eq!(
            chart.context.system_context["calendar_source_ref"],
            "synthetic-source"
        );
    }

    #[test]
    fn conversion_preserves_non_default_revision_through_import_round_trip() {
        let mut import = synthetic_import();
        import.revision = 7;

        let encoded = serde_json::to_value(&import).unwrap();
        let decoded: ThaiAstrologyImport = serde_json::from_value(encoded).unwrap();
        let chart = decoded.to_chart_revision().unwrap();

        assert_eq!(decoded.revision, 7);
        assert_eq!(chart.revision, 7);
    }

    #[test]
    fn rejects_zero_revision() {
        let mut import = synthetic_import();
        import.revision = 0;

        assert!(import.validate().is_err());
        assert!(import.to_chart_revision().is_err());
    }

    #[test]
    fn imported_unknown_and_counterexample_facts_are_not_derived_or_scored() {
        let mut import = synthetic_import();
        import.facts = vec![
            ThaiAstrologyFact {
                id: "unknown-fact".into(),
                category: ThaiFactCategory::Planet,
                label: "synthetic unknown planet".into(),
                value: Value::Null,
                status: FactStatus::Unknown,
                source_ref: "synthetic-source".into(),
            },
            ThaiAstrologyFact {
                id: "contrary-imported-claim".into(),
                category: ThaiFactCategory::FolkMethod,
                label: "synthetic counterexample claim".into(),
                value: json!("synthetic counterexample claim"),
                status: FactStatus::Observed,
                source_ref: "synthetic-source".into(),
            },
        ];
        let chart = import.to_chart_revision().unwrap();

        assert!(chart.derived.is_empty());
        assert!(chart.facts.iter().all(|fact| fact.evidence.is_none()));
        assert_eq!(chart.facts[0].value, FactValue::Text { value: None });
        assert_eq!(
            registration().capability,
            crate::domain::chart_platform::RegistryCapability::ImportOnly
        );
        assert!(registration().operations.is_empty());
    }

    #[test]
    fn rejects_unattributed_claims_and_computed_facts() {
        let mut import = synthetic_import();
        import.facts[0].source_ref = "missing-source".into();
        assert!(import.validate().is_err());

        let mut import = synthetic_import();
        import.calendar_source_ref = Some("missing-source".into());
        assert!(import.validate().is_err());

        let mut import = synthetic_import();
        import.facts[0].status = FactStatus::Computed;
        assert!(import.validate().is_err());
    }

    #[test]
    fn ambiguous_and_conflicting_facts_may_have_null_values() {
        let mut import = synthetic_import();
        import.facts = [
            (FactStatus::Ambiguous, "ambiguous-null-fact"),
            (FactStatus::Conflicting, "conflicting-null-fact"),
        ]
        .into_iter()
        .map(|(status, id)| ThaiAstrologyFact {
            id: id.into(),
            category: ThaiFactCategory::Planet,
            label: id.into(),
            value: Value::Null,
            status,
            source_ref: "synthetic-source".into(),
        })
        .collect();

        let chart = import.to_chart_revision().unwrap();

        assert_eq!(chart.facts[0].status, FactStatus::Ambiguous);
        assert_eq!(chart.facts[0].value, FactValue::Text { value: None });
        assert_eq!(chart.facts[1].status, FactStatus::Conflicting);
        assert_eq!(chart.facts[1].value, FactValue::Text { value: None });
    }
}
