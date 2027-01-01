# Offline synthetic matching evaluation

This package creates a deterministic, adult-only evaluation fixture and runs an exhaustive eligibility oracle plus two comparable local ranking baselines. It is isolated from production code and uses no member data, network services, paid APIs, embeddings, or Docker.

Run it with Node.js 20.12 or newer:

```sh
node evaluation/matching/run.mjs
node evaluation/matching/run.mjs --seed=my-repeatable-seed --out-dir=/tmp/matching-eval
node --test evaluation/matching/matching.test.mjs
```

The checked-in canonical fixture in `evaluation/matching/fixtures/` uses the fixed seed `hashtag-matching-eval-v1`. Rebuild it with:

```sh
node evaluation/matching/run.mjs --seed=hashtag-matching-eval-v1 --out-dir=evaluation/matching/fixtures
```

By default, generated files are written to the ignored `evaluation/matching/generated/` directory. The report includes SHA-256 digests for every JSONL output; the same seed and generator version produce the same rows and report. Use a different seed and output directory to generate an independent fixture.

Run the offline regression assertions with:

```sh
npm run test:matching-eval
```

`fixtures/regression-cases.json` is a small, hand-authored synthetic corpus checked against the independent eligibility oracle. It covers Thai prompts with multiple simultaneous constraints, individual hard-filter failures, explicitly omitted optional filters, missing required candidate values, and missing user data for an explicit reciprocal requirement. In these cases, “opt-out” means only that omitted query filters do not restrict eligibility; it does not model account visibility, consent, or production matching behavior. The corpus contains no real member data or preference outcomes.

## Dataset and split contract

- 10,000 synthetic profiles; every generated age is an integer from 18 through 75.
- 20 synthetic prompt families and 200 prompt instances. Prompt text is generated from templates in Thai, English, or mixed language; it is not a real-user prompt set or a gold set.
- Profiles are assigned exactly once to fit (8,000), validation (1,000), or holdout (1,000). Prompt families are separately assigned 16/2/2 to those splits. A query's user, its prompt family, and its exhaustive candidate pool all belong to that same split. The runner checks these isolation rules before evaluation.
- Fields include age, region, languages, smoking status, interests, relationship intent, and partner-preference constraints. Missing values are intentional; the report records missing counts and percentages by field, language and region distributions, and sparse language × region × smoking intersections.
- Each query is evaluated against every other person in its own split. The oracle independently applies adult-only, explicit query must-filters, and specified reciprocal must-preferences. Unknown candidate values never satisfy a required query field; unspecified reciprocal preferences impose no filter.

## Oracle, labels, and baselines

The exhaustive oracle lives in `oracle.mjs`. It does not import, call, or reuse production ranking or filtering code. The run report includes all candidate checks, eligible pairs, exclusion reasons, and split-level counts.

Eligible synthetic pairs receive `synthetic_accept` or `synthetic_reject` labels from a versioned deterministic preference simulation. Pair examples include both parties' simulated utility values and `realOutcome: false`; the report exports up to two examples of each label per prompt. These are fabricated labels for engineering evaluation only. They are not actual people's preferences, acceptance rates, satisfaction, or evidence of product quality.

Both rankers use the exact same exhaustive eligible candidates:

- **v1 one-way local relevance proxy:** deterministic age, region, language, and interest feature weights with small region/shared-interest bonuses.
- **v2 reciprocal hybrid local proxy:** forward lifestyle/value/persona aspects, 50% reverse preference fit, and an aspect boost patterned after the current hybrid-ranking shape.

These are comparable, explainable offline proxies, not executions of the deployed v1/v2 pipelines. Current production v1 depends on vector similarity plus domain bonuses; v2 uses provider-backed embeddings and hybrid RAG aspects. This package deliberately imports neither path and makes no production-quality claim. Recall@20 (accepted candidates in top 20 / all accepted eligible candidates) and NDCG@10 are averaged over prompts with synthetic accepts; Precision@20 is macro-averaged over all evaluated prompts, with zero-positive prompts contributing 0. Each metric's prompt denominator is included in the report. These metrics use only synthetic simulation labels.

## Generated files

The five canonical fixture files are committed under `fixtures/` so the offline evaluation inputs and report are immediately available. Their generated metadata explicitly states that no real members or real preference outcomes are included.
