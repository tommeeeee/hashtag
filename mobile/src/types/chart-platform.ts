export type ChartSchemaVersion = string;

export type ChartSourceKind = "image" | "document" | "manual" | "import";
export type ChartFactStatus =
  | "observed"
  | "computed"
  | "user_corrected"
  | "unknown"
  | "ambiguous"
  | "conflicting"
  | "not_applicable";

export type ChartFactValue =
  | { type: "angle"; value: number }
  | { type: "instant"; value: string }
  | {
      type: "interval";
      value: {
        start: JsonValue;
        end: JsonValue;
        start_inclusive?: boolean;
        end_inclusive?: boolean;
      };
    }
  | { type: "enum"; value: string }
  | { type: "quantity"; value: number }
  | { type: "text"; value: string }
  | {
      type: "entity_ref";
      value: { namespace: string; entity_id: string; label?: string | null };
    }
  | { type: "ordered_list"; value: JsonValue[] }
  | {
      type: "graph_edge";
      value: {
        source: ChartEntityRef;
        target: ChartEntityRef;
        relation: string;
      };
    };

export type JsonValue =
  | string
  | number
  | boolean
  | null
  | JsonValue[]
  | { [key: string]: JsonValue };

export interface ChartEntityRef {
  namespace: string;
  entity_id: string;
  label?: string | null;
}

export interface ChartSourceDocument {
  document_ref: string;
  owner_ref: string;
  kind: ChartSourceKind;
  media_type?: string;
  input_hash?: string;
  retention_policy?: string;
  expires_at?: string;
  deleted_at?: string;
  metadata?: Record<string, JsonValue>;
}

export interface ChartSource {
  kind: ChartSourceKind;
  document_ref?: string | null;
  page?: number | null;
  extractor?: string | null;
  model?: string | null;
  prompt_version?: string | null;
  schema_version?: string | null;
  input_hash?: string | null;
}

export interface ChartContext {
  calendar?: string | null;
  time_precision?: string | null;
  timezone?: string | null;
  zodiac?: string | null;
  house_system?: string | null;
  [systemSpecificKey: string]: JsonValue | undefined;
}

export interface ChartFactEvidence {
  page?: number | null;
  bbox_norm?: [number, number, number, number] | null;
  raw_redacted?: string | null;
  model?: string | null;
  prompt_version?: string | null;
  schema_version?: string | null;
  input_hash?: string | null;
}

export interface ChartFactCorrection {
  corrected_at: string;
  corrected_by: string;
  previous_value?: ChartFactValue | null;
  corrected_value?: ChartFactValue | null;
  previous_status: ChartFactStatus;
  corrected_status: ChartFactStatus;
}

export interface ChartFactBase {
  id: string;
  key: string;
  status: ChartFactStatus;
  reason?: string | null;
  namespace?: string | null;
  unit?: string | null;
  frame?: string | null;
  evidence?: ChartFactEvidence | null;
  extractor_confidence?: number | null;
  corrections?: ChartFactCorrection[];
  extensions?: Record<string, JsonValue>;
}

export type ChartFact = ChartFactBase & {
  [T in ChartFactValue["type"]]: {
    type: T;
    value: Extract<ChartFactValue, { type: T }>["value"] | null;
  };
}[ChartFactValue["type"]];

export type DerivedChartFact = ChartFact & {
  inputs: string[];
  rule_id: string;
};

export type ChartReviewStatus = "pending" | "confirmed" | "rejected";
export interface ChartReview {
  status: ChartReviewStatus;
  confirmed_revision?: number | null;
  reviewed_by?: string | null;
  reviewed_at?: string | null;
}

export interface ChartConsent {
  allow_image_read?: boolean;
  allow_external_vision?: boolean;
  allow_persistence?: boolean;
  use_for_matching?: boolean;
  allow_disclosure?: boolean;
  version?: number | null;
}

export interface ChartRevision {
  schema_version: ChartSchemaVersion;
  chart_id: string;
  revision: number;
  subject_ref: string;
  system: string;
  school?: string | null;
  source: ChartSource;
  context: ChartContext;
  facts: ChartFact[];
  derived: DerivedChartFact[];
  review: ChartReview;
  consent: ChartConsent;
}

export type ChartEvaluationDirection = "a_to_b" | "b_to_a" | "mutual";
export type ChartEvaluationSignal = "positive" | "tension" | "neutral";
export type ChartEvaluationCoverage = "complete" | "partial" | "insufficient";

export interface ChartEvaluationEvidence {
  chart_id: string;
  revision: number;
  fact_id: string;
}

export interface ChartEvaluationFinding {
  signal: ChartEvaluationSignal;
  evidence_ids: string[];
  permitted_explanation: string;
}

export interface ChartPairEvaluation {
  schema_version: ChartSchemaVersion;
  evaluation_id: string;
  chart_a_id: string;
  chart_a_revision: number;
  chart_b_id: string;
  chart_b_revision: number;
  system: string;
  school?: string | null;
  rule_version: string;
  direction: ChartEvaluationDirection;
  evidence: ChartEvaluationEvidence[];
  findings: ChartEvaluationFinding[];
  coverage: ChartEvaluationCoverage;
  uncertainties: string[];
  missing_prerequisites: string[];
  expires_at: string;
}

export interface ChartInterpretation {
  schema_version: ChartSchemaVersion;
  interpretation_id: string;
  chart_id: string;
  revision: number;
  system: string;
  school?: string | null;
  rule_version: string;
  evidence_fact_ids: string[];
  findings: ChartEvaluationFinding[];
  coverage: ChartEvaluationCoverage;
  uncertainties: string[];
  missing_prerequisites: string[];
  expires_at: string;
}

export type ChartRegistryCapability =
  | "import_only"
  | "verified_extraction"
  | "reviewed_rules"
  | "pair_scoring";

export type ChartRegistryOperation =
  | "detect"
  | "extract_schema"
  | "normalize"
  | "validate"
  | "derive"
  | "compare"
  | "explain"
  | "redact"
  | "migrate";

export interface ChartSystemRegistration {
  system: string;
  schema_version: ChartSchemaVersion;
  capability: ChartRegistryCapability;
  operations: ChartRegistryOperation[];
}
