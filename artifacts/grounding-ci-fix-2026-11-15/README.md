# Grounding and CI follow-up — 2026-11-15

Local changes only; no new commit deployed and no production inference requests made.

- Extraction now requests source-language literal values for open-vocabulary attributes, keeping canonical closed enums. Validation failure permits one model repair with the rejected response, the validation error, and the original stories. Both attempts use the existing validator. Invalid results are never cached. Removed local evidence truncation, which could lose negation/context.
- Two mock HTTP provider regressions cover repair with unavailable embeddings, cache reuse after success, and bounded failure without caching. Backend library suite: 188 passed.
- Mobile lockfile adds TypeScript 5.9.3 as EAS CLI's nested optional peer without changing the application's TypeScript 6 dependency. Verified a real isolated `npm ci --ignore-scripts --offline`: 1111 packages installed. Mobile typecheck and all 26 JS tests pass on Node 22.23.4.
- CI removes unsupported Node 22 `--test-isolation=none`. Backend CI builds locked vendored Kafka, matching `infra/Dockerfile`, with CMake and native build dependencies installed first. The exact vendored build cannot run on this host because CMake is absent; Ubuntu CI has not been run yet.
- The integration run also found `test_debug_search_scoring` depended on missing generated `data/mock_users_200.json`. Replaced that dependency with deterministic inline personas while retaining the scoring assertions; the test remains enabled.
- Production interpretation accuracy and search results remain unverified for these changes. HTTP health is insufficient to establish embedding availability. The prior production 502/429 evidence is preserved in `artifacts/spec-accuracy-2026-11-15`.

The model repair may add one completion and another grounding embedding attempt to a failed extraction. A valid repaired schema does not by itself prove every natural-language constraint was preserved; rerun the real interpretation acceptance cases after deployment.

Final full backend `cargo test --tests` using local system Kafka: 261 passed, 0 failed, 8 ignored (existing opt-in PostgreSQL/provider/benchmark tests). Includes the 188 library tests. See `backend-tests.log`.
