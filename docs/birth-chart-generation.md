# Local birth-chart generation

`POST /v1/profile/charts` takes no request body. It derives separate `western.natal`
and `bazi.four-pillars` revisions from the authenticated member's saved profile
details (`kind=profile_details`, `id=owner uid`), including birth date and precision,
time and precision, saved city, and consent. The city's coordinates and IANA timezone
are loaded from the system-owned `birth_place` catalog using the saved place ID, not
from request data. It fails when required saved details are missing. Calculation makes no
outbound astrology-provider, vision, or model calls; normal authenticated
repository and rate-limit operations still apply. Each revision is stored
owner-scoped in the existing records repository as `birth_chart_revision`; the existing
`records_owner_kind_id(owner, kind, id)` index covers its owner-scoped reads.
`GET /v1/profile/charts` returns the latest revision per system. `DELETE` removes
the authenticated owner's saved chart revisions.

The saved record must contain a valid exact Gregorian birth date (`YYYY-MM-DD`).
Approximate or unknown dates cannot generate charts. Exact local birth time is used
only when its saved precision is `exact`; approximate or unknown time is not used for
time-dependent facts. For repeated local times during a daylight-saving fold, the
saved profile details must preserve the selected UTC offset; nonexistent local times
and offsets inconsistent with the IANA zone are rejected. The calculation range is
1800–2200. `astrology_consent` is required to generate charts.
`birth_chart_matching_consent` is recorded separately as `consent.use_for_matching`;
both consent values are metadata only and do not enable chart-based ranking. Both
revisions start with review state `pending`. Generated revisions keep calculation
conventions, source birth-record fields, input precision, location, facts, derived
facts, uncertainties, and review/consent state together.

## Chart stories

`POST /v1/profile/charts/stories` is an authenticated, rate-limited owner-scoped
interpretation route; it does not change deterministic chart calculation. The
request accepts `mode` (`personal`, `synthesis`, or `pair`), `system`, locale
(`th` or `en`), and `chart_revision_ids`. Each revision reference is the
`chart_id:revision` pair returned by `GET /v1/profile/charts`, so a recalculated
chart cannot silently reuse prose generated for an older revision. Personal
stories accept one revision; synthesis accepts at least two revisions from the
requested system; pair stories accept the two exact revisions referenced by a
server-prepared `pair_evidence` record.

The versioned `stories.v1` response contains the requested narrative sections
(`personality`, `strengths`, `weaknesses`, `emotional_patterns`,
`relationship_patterns`, `love_language`, `ideal_partner`,
`compatible_characteristics`, `relationship_challenges`, `career`,
`financial_tendencies`, `life_lessons`, `karmic_patterns`, and
`compatibility_features`), `supporting_chart_facts`, `story_cards`, `confidence`,
`limitations`, `chapters`, and `unknown_topics`, in addition to `schema_version`,
`mode`, and `system`. Each chapter has `topic`, `headline`, `card_text`,
`detail`, `strength`, `tension`, `scenario`, `action`, `fact_keys`, `rule_ids`,
and `limitations`. `detail` is an array of exactly 2-4 nonempty paragraph
strings, with each paragraph bounded to 2000 characters. Each story card mirrors
its chapter's topic, headline, card text, fact and rule references, and
limitations. `supporting_chart_facts` must exactly equal the union of chapter
citations. Topic IDs are a versioned API convention defined in
`domain/chart_stories.rs`; every requested topic must be covered by a chapter
or listed as unknown. Responses with extra fields, missing/duplicate topics,
unsupported text, private input values, invented numerical compatibility
scores, ungrounded facts, or ungrounded/cross-system rules are rejected.

External-provider consent (`chart_story_external_provider_consent`) is separate
from chart-calculation consent and chart-based matching consent. Without it, or
when the provider times out, fails, or returns an invalid story, the route
returns calculated facts and reviewed rule-catalog copy as a retryable fallback.
Only validated interpretations are persisted separately from chart revisions.
Cache keys include owner, exact chart revision reference(s), system, locale,
prompt version (`chart-stories-v2`), model, consent generation, and (for pair stories) rule/weight
version. A changed consent generation, chart revision, or pair evidence rejects
an in-flight stale response. Generation responses expose provider-reported token
usage and latency when available; estimated cost remains unavailable unless
current model pricing has been verified.

### Opt-in live provider test

`backend/tests/chart_stories_live.rs` exercises the authenticated application
routes and the SQLite test store: profile-details onboarding, deterministic
chart generation, and `POST /v1/profile/charts/stories`. It uses ten synthetic
profiles by default, alternates Western natal and BaZi, runs at most two
interpretations concurrently, and caps output at 2,048 tokens per request and
20,480 tokens total. It also checks persistence, cache reuse, birth-change
invalidation, consent revocation, stale-revision rejection, and output privacy.
This is not matching E2E coverage. It does not test Matrix interpretation or
synastry because validated Matrix facts and pair rules are not integrated.

Run it only with explicit opt-in; the test loads provider settings from
`/Users/nammon/dev/hastag/.env` at runtime and does not log keys or payloads.
Use `CHART_STORIES_LIVE_REQUESTS=1` for a single synthetic diagnostic request;
use `10` for the full synthetic-profile run. Fallbacks report only a sanitized
provider failure category and, for HTTP rejection, the status code—never the
provider's error body. The optional
`CHART_STORIES_LIVE_PROVIDER_TIMEOUT_SECS` override is honored only with the
explicit live-test flag and is bounded to 25–90 seconds; production remains at
its 25-second HTTP-client timeout.

```sh
CHART_STORIES_LIVE_TEST=1 \
CHART_STORIES_LIVE_REQUESTS=10 \
CHART_STORIES_LIVE_CONCURRENCY=2 \
CHART_STORIES_MAX_OUTPUT_TOKENS=2048 \
CHART_STORIES_LIVE_OUTPUT_TOKEN_BUDGET=20480 \
PERSONA_AI_MODE=provider \
cargo test --manifest-path backend/Cargo.toml --test chart_stories_live \
  live_gemini_interpretation_pipeline_uses_app_endpoints_and_store -- --ignored --nocapture
```

Estimated cost is reported as unavailable unless current Gemini pricing is
verified. A configured USD budget causes the test to stop before provider calls
because pricing is not available for enforcement.

## Calculation scope

- Western longitudes use the MIT-licensed Astronomy Engine Rust bindings
  (`astronomy-engine-bindings` 2.1.19) with geocentric tropical ecliptic positions
  of date using Astronomy Engine's EQJ → EQD → ECL coordinate rotations.
  `chrono-tz` 0.10.4 (MIT OR Apache-2.0) resolves IANA local times. Both libraries
  execute inside the backend; neither contacts an external service.
- With a known time, the revision records Sun through Pluto longitude and sign.
  Without a time, the engine uses the full UTC interval of the local civil date:
  it records a Sun sign only when that sign is stable across the interval, otherwise
  it marks the possible signs ambiguous. It never substitutes noon. Other planetary
  positions are unknown.   Ascendant, axes, and houses are omitted because no axis or house calculation is
  configured, even though saved coordinates are included for auditable provenance.
- BaZi uses the solar-longitude boundary at 315° (Li Chun) for the year, successive
  30° Jie sectors for the month, a sexagenary Julian-day calculation for the day,
  and local civil midnight for day rollover. The revision states those conventions;
  they are not asserted as universal across BaZi schools. Without time, hour pillar
  is unknown and day pillar is marked ambiguous with the alternative 23:00 Zi-hour
  rollover shown. Stem/branch elements, hidden stems, and Ten Gods are emitted as
  structured pillar details; Ten Gods are omitted when the day master is ambiguous.
  The Ten Gods use the Day Master-relative generating/controlling five-element
  cycles and same/opposite yin-yang polarity; the selected method is stored in
  `context.conventions`. Useful/favorable elements and relationship interpretations
  are not inferred.
- These outputs are calculation records, not validated predictions or relationship
  probabilities. No synastry score is produced by this feature.
- This endpoint does not interpret Thai astrology charts. A Thai-system adapter,
  licensed/auditable rule catalog, and reviewed fixtures remain separate work.

## Calculation references

- [Astronomy Engine](https://github.com/cosinekitty/astronomy) and its
  [Rust bindings](https://github.com/maxb2/astronomy-engine-rs) are MIT-licensed.
- [chrono-tz](https://github.com/chronotope/chrono-tz) ships IANA timezone data
  and is licensed MIT OR Apache-2.0.
- [Hong Kong Observatory sexagenary-cycle reference](https://www.hko.gov.hk/en/gts/time/stemsandbranches.htm)
  documents the stem/branch cycle. This implementation uses a Julian-day mapping
  anchored to the 2000-01-07 Jia-Zi fixture and explicitly labels the selected
  civil-midnight and solar-term boundaries; no relationship interpretation is
  attributed to the calendar reference.
