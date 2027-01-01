# Pure Rust chart compatibility engine

`hastag_api::domain::compatibility` evaluates two pairs of generated chart revisions
without network access, database access, clock access, or a model provider. It uses
only the facts recorded by `domain::chart_generation`; it does not calculate
placements, infer missing data, use sign-only shortcuts, or make relationship
predictions.

## Public interface

```rust
use hastag_api::domain::compatibility::{
    evaluate, CompatibilityParticipant, CompatibilityRequest, MutualConsent,
};

let report = evaluate(CompatibilityRequest {
    first: CompatibilityParticipant {
        western: &first_western_revision,
        bazi: &first_bazi_revision,
        expected_western_revision: first_western_revision.revision,
        expected_bazi_revision: first_bazi_revision.revision,
    },
    second: CompatibilityParticipant {
        western: &second_western_revision,
        bazi: &second_bazi_revision,
        expected_western_revision: second_western_revision.revision,
        expected_bazi_revision: second_bazi_revision.revision,
    },
    mutual_consent: MutualConsent {
        first: true,  // explicit pairwise assent from the first chart owner
        second: true, // explicit pairwise assent from the second chart owner
    },
});
```

Each participant supplies both chart systems and the expected current revision for
each. A revision is accepted only when its schema, system, school, and calculation
version match this engine, `review.status` is `confirmed`,
`review.confirmed_revision` equals `revision`,
`consent.astrology_consent` and `consent.use_for_matching` are both true, and the
saved birth-date precision is `exact`. The Western and BaZi revisions for a person
must share a subject reference, and the two participants must be different subjects.
The revisions for each participant must also agree on the date/time inputs that
determine the chart facts.
Pairwise assent is additional to the stored chart-generation consent.

`CompatibilityReport.gate` distinguishes `awaiting_mutual_consent`,
`awaiting_confirmation`, `revision_mismatch`, and `not_matching_eligible`; these
states are not an incompatible match. No rules or index are emitted while a gate is
closed. `ready` means only that the supplied revisions passed these checks.

When ready, the report includes:

- `schools`: each revision's declared school, calculation version, and saved date/time
  precision;
- `rules`: observed aspect and BaZi rules, their fact IDs/statuses, finding, weight,
  structured aspect/orb information where relevant, signed contribution, and details;
- `unknowns`: unavailable, ambiguous, or imprecise facts that were not used;
- `coverage`: available vs possible weighted evidence per system and overall;
- `index`: a deterministic, neutral-50 symbolic index over available weighted rules,
  or `None` when no weighted evidence is available.

## Declared conventions and weights

The Western adapter requires exact birth-time precision in both context fields and
usable generated geocentric tropical longitude facts. It compares all available
cross-chart pairs among Sun, Moon, Mercury, Venus, Mars, Jupiter, Saturn, Uranus,
Neptune, and Pluto. Each pair reports its nearest configured major aspect if within
orb, otherwise a `no_major_aspect_within_orb` rule. No longitude is reconstructed
from a sign or from a date-only chart.

| Aspect | Orb | Factor | Signed convention |
|---|---:|---:|---|
| Conjunction | 8° if either body is Sun/Moon; otherwise 6° | 1.00 | Neutral |
| Sextile | 4° | 0.65 | + |
| Square | 6° | 0.75 | − |
| Trine | 6° | 0.80 | + |
| Opposition | 8° if either body is Sun/Moon; otherwise 6° | 0.80 | − |

Orb strength fades linearly from 1 at exactness to 0 at the orb boundary. Body
saliences are Sun/Moon 1.4, Venus/Mars 1.2, Mercury/Saturn 1.0, Jupiter 0.8, and
Uranus/Neptune/Pluto 0.5; pair weight is the product of those values. Only the
nearest eligible aspect contributes for a planet pair.

BaZi consumes the generated `bazi.four-pillars` facts under their stored
`solar-terms.local-midnight` school. It uses the Day Master's recorded stem element,
the five-element generation cycle wood → fire → earth → metal → water → wood, and
the control cycle wood → earth → water → fire → metal → wood. Same-element and
generating Day-Master relations use +0.5; control relations use −0.5, retaining
direction in the evidence detail. The Day-Master rule weight is 1.0. All available
cross-chart pillar branches are compared for their recorded branch-element relation
(rule weight 0.25, same/generating +0.5, control −0.5) and the six branch
combinations and clashes (rule weight 1.0, combination +1, clash −1, other pair 0).
Ambiguous day/hour pillars are not selected as if known.

The domains have weights Western 0.60 and BaZi 0.40. `RuleEvidence.weight` is the
domain-adjusted maximum magnitude; contributions normalize within each domain and
the available domains are then combined at those weights around an index baseline
of 50. If one domain has no usable facts, the other domain is normalized to the full
index weight. These conventions and signs are explicit implementation choices, not validated measures
of relationship quality. The index is not a probability, prediction, recommendation,
or basis for asserting that two people are or are not compatible.

## Precision and coverage

An exact date is required for evaluation. Exact time is not required to pass the
gate, but without an exact saved time Western longitudes and the BaZi hour pillar
remain unknown. The chart generator's date-only Sun sign and ambiguous Day Pillar
are not substituted for degrees or a selected Day Master. Ambiguous solar-term
pillars are likewise excluded. The report's coverage denominator includes the
configured possible evidence, so omitted facts lower coverage rather than silently
raising or lowering the index.

The engine does not mutate revisions or confirm consent on behalf of an owner.
Callers must supply the pairwise assent and expected current revision values from
their authorized application flow.
