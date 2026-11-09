# Real persona summaries and personality observations

The UI and synthetic account migration use the same authenticated backend flow:

`POST /v2/persona/extract → provider LLM → validated draft → user review → POST /v2/persona/confirm → provider embeddings → atomic persona/vector publication`.

`PERSONA_AI_MODE=provider` explicitly selects real extraction and embeddings even when `DEMO_MODE=true` keeps development OTP available. The local override keeps database connections local. Provider credentials and model settings come from the existing ignored `.env`; they must not be placed in source files or browser bundles.

```sh
npm run dev:provider
npm run seed:provider:200
```

The migration defaults to `.tmp/local-users-200.json` and writes `.tmp/provider-migration-200.json`. It preserves existing account IDs, current saved prompts and relationships. Only synthetic profiles still named `LocalNNNN` receive additional varied behavioral narratives; profiles edited by a person are analyzed without adding those narratives. Rerunning verifies input hashes, provider provenance and embedding model before skipping an already completed profile.

For a pilot use `MIGRATION_LIMIT=5 npm run seed:provider:200`, then run the full command. Concurrency is bounded to four. Failures remain failures in the report and the command exits unsuccessfully; no mock fallback counts as completion.

The new optional `persona.analysis` contract includes:

- Factual `self_summary` and separately sourced `partner_summary`.
- `personality_observations` with interpretation, explicit/inferred basis, qualitative uncertainty, exact self-story evidence and another possible interpretation.
- `unknowns`, including insufficient evidence for labels such as performative.
- Backend-authored provenance: model, processing mode, schema version, input hash, provider response ID or backend request reference, and timestamp.

Inference is separate from explicit facts and public candidate projections. The profile review checkbox controls whether observations enter the self embedding used for retrieval. The explicit matching rule engine does not turn inferred personality observations into mandatory exclusions or calibrated compatibility probabilities. Qualitative uncertainty and extraction estimates are not independently calibrated measurements.

The fixture migration can approve observations only for its synthetic Local identities. Interactive drafts require the user to opt in; otherwise inferred observations remain excluded from matching embeddings. Old saved profiles deserialize without fabricated analysis and must be analyzed again to obtain summaries.

Verification:

```sh
npm run typecheck
npm run test:unit:js
cargo test --manifest-path backend/Cargo.toml --lib --test personality_contract
# Calls the real configured provider and creates real embeddings:
cargo test --manifest-path backend/Cargo.toml --test provider_personality -- --ignored --nocapture
```

Evidence validation rejects quotes from a partner prompt being used as evidence about the viewer, missing/invalid uncertainty, unbounded observations and invented partner summaries when the preference prompt is empty. These validations establish provenance and basic structural consistency; they cannot establish that every model interpretation is psychologically correct.
