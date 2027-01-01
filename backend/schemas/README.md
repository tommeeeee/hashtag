# Chart platform contracts

The v1 contracts are versioned independently in `chart_revision.v1.schema.json`,
`source_document.v1.schema.json`, `interpretation.v1.schema.json`, and
`pair_evaluation.v1.schema.json`. Rust
domain types live in `domain/chart_platform.rs`; matching TypeScript types live
in `mobile/src/types/chart-platform.ts`. System and school identifiers stay open
strings so a new system does not require changing the shared tables or core
value-kind enums; system-specific fields belong under a namespace or
`context`/fact `extensions`.

The registry defaults unknown systems to `import_only` with no operations. Code
must register a system explicitly before advertising extraction or rule
capabilities. This change registers no extractors, interpretation rules,
comparators, or scoring plugins.

`008_chart_platform.sql` adds owner-scoped source documents, charts and immutable
revisions, typed observed/derived facts, field evidence and corrections, review
and consent histories, and expiring on-demand interpretations and pair evaluations. Multiple chart
IDs may belong to one owner. Fact tables do not contain embedding/vector
columns, and chart facts are not added to persona embedding inputs.

The forward migration is idempotent and can be reverted by dropping only the
new chart-platform tables in reverse dependency order after taking the normal
database backup. Do not drop these tables as an automatic rollback: chart
revisions, evidence, and consent history would be lost. There is no data
backfill or legacy-chart conversion in this migration.

Fixture JSON in `../fixtures/chart-platform/` is synthetic contract data only.
It contains no member records, astrological interpretations, pair scores,
extraction benchmark claims, or search-vector inputs.
