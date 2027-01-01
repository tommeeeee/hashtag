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

## Thai interpretation

`POST /v1/profile/charts/interpret` accepts
`{"provider_consent":true,"western_chart_id":"...","bazi_chart_id":"..."}`.
The authenticated owner must have `astrology_consent` enabled, and every request
must separately include `provider_consent:true`. Both IDs must identify that
owner's latest generated Western and BaZi revisions. Sending
`provider_consent:false` clears the owner's cached interpretation.
The response contains `western` and `bazi` objects with a Thai `summary` and
`insights` (`text` plus cited `fact_keys`), and a top-level `cached` boolean.

The endpoint sends only non-unknown computed chart facts (keys, values, and
calculation status) to the configured `PersonaAI.chat_complete` provider. It does
not send chart IDs, birth dates/times, location, partner data, or source metadata.
Responses are Thai JSON; each insight must cite known fact keys from its own
system. Unsupported citations, missing Thai text, and unmarked ambiguity are
rejected. Unknown facts are omitted. This is a cautious, entertainment-only
interpretation, not a prediction or deterministic chart score.

The provider must be configured in real provider mode (`PERSONA_AI_MODE=provider`,
with the existing `AI_API_KEY` or `AGENT_API_KEY` and optional `AGENT_BASE_URL`
and `AGENT_MODEL`). Local/demo AI is not used as a fallback; the endpoint returns
unavailable when no external chat provider is configured. Calls have a 25-second
timeout and per-owner limits of 5/minute and 30/day. Valid results are cached
per owner and chart revision; revoking astrology consent, changing chart inputs,
regenerating charts, or deleting charts invalidates that cache.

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
