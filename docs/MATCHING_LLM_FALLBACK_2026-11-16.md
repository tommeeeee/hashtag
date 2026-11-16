# LLM semantics during embedding outages

The production embedding provider exhausted its Free Tier daily quota. New partner searches failed both when legacy self traits were revalidated and when query/scoring vectors could not be generated.

- Searches and preference edits use partner-only extraction. The published self story is read-only context; its facts are not regenerated. Validate the new preferences against their source, then copy only those preferences onto the published viewer. Never rewrite the saved self profile to make a new search pass.
- `PERSONA_EXTRACTION_MODEL` can select a stronger model only for structured preference extraction, independently of `AGENT_MODEL` used for chat and semantic comparison. The focused extraction prompt preserves complete appearance phrases and canonical axes; full Flash follows this schema more reliably than Flash Lite in live probes.
- Generic appearance/attraction criteria can reach both legacy appearance nodes and typed physical evidence; semantic judgments still determine support, with no category score shortcut.
- Literal grounding does not call embedding APIs. For unresolved cross-language pairs, retain semantic validation using embeddings or bounded LLM judgments.
- Without a fresh query vector, scan up to 600 eligible candidates with gender/age, block, model-version and seen-profile filters applied before the limit. Do not silently rank with an old saved query vector.
- When scoring vectors are unavailable, collect an initial set of comparisons, then ask the LLM only for unresolved comparisons actually reached under its prior judgments (at most four rounds). Physical queries use physical evidence fields; education, hobbies and relationship status cannot serve as appearance evidence. Ask for the required multilingual semantic judgments in batches of 256 (at most 2 concurrent), using structured JSON output and cached judgments, then run the existing domain scorer with those judgments. Provisional collection scores never leave the service.
- Load actual photo-derived profile summaries before collecting comparisons. No appearance synonym catalog is added. Text supplied to the model remains untrusted data; malformed, missing or out-of-range judgments are rejected.
- Extractor-supplied ontology paths and shared labels never override a zero semantic judgment. A shared category cannot make an unrelated status into appearance evidence. Ambiguous or merely related subtypes are not treated as an exact appearance match.
- Keep reciprocal hard gates, confidence gates, score tiers and preference redaction. Result snapshots identify the semantic method as `llm` or `embedding`.
- Semantic completions respect the provider retry window once for temporary rate limits, within a bounded request deadline; daily quota exhaustion is not retried.
- An embedding 429 establishes a provider-requested cooldown. Cached vectors remain usable, and search can use the LLM path; do not repeatedly retry an exhausted daily quota.

Tests cover LLM selection during an embedding outage, old-profile preservation, gender/age gates, blocks/seen exclusions, malformed judgments and quota cooldown with cache reuse. Unit and matching integration suites verify the changed behavior; CI runs the complete backend and mobile checks.

Limits: the fresh scan is bounded; LLM judgments add completion calls and latency. New persona publication still requires real embeddings and therefore needs provider quota. This change does not fabricate vectors, create a new embedding space or reindex existing profiles. Production acceptance must inspect returned cards/photos, not just HTTP status.
