# Reciprocal pair-preference scoring

`backend/src/domain/pair_preferences.rs` is a pure, deterministic scoring module.
The caller registers the module and supplies two `MatchProfile` values plus any
pairwise chart evidence to `score_pair`. The module has no I/O, clock, random
state, or new dependency.

## Input model

Each `MatchProfile` contains matchable facts, the profile owner's matching
consents, and the owner's preferences for the other person. `None` means a fact
is unavailable; for list facts, `Some(vec![])` means the list is known to be
empty. The scorer evaluates both directions independently:

- `a_to_b` applies A's preferences to B's facts.
- `b_to_a` applies B's preferences to A's facts.

Age uses `age_years` (not a birth date). Income uses structured inclusive
`min_monthly_thb`/`max_monthly_thb` bounds (not parsed text). University uses an
exact trimmed, lowercase comparison. Interests, goals, explicit styles, and
other preferences use exact trimmed, lowercase set membership. `explicit_styles`
must contain only explicitly supplied/self-reported style values; the scorer
does not infer style from photos, text, or other attributes.

Each `SetPreference` may combine `required` values (all must be present for
eligibility) with `preferred` values (the soft score is the proportion present).
For age, income, and university, `required` also makes absent candidate data a
hard failure. `MbtiPreference` supports exact selected `preferred_types` only;
there is no MBTI-to-MBTI compatibility table or inferred affinity. The
candidate's MBTI counts only when that candidate has granted matching consent.

Natal synastry and BaZi are independent optional dimensions. Supply their
pairwise results separately in `PairEvidence`; each result contains a score and
coverage in basis points. A chart dimension contributes only when its matching
preference has a nonzero weight and both profiles consent to that chart method.
A configured hard chart minimum also requires positive evidence coverage,
coverage at least `min_coverage_bps`, mutual consent, and a score at least
`hard_min_score_bps`. Missing or non-consented evidence never satisfies a hard
chart request.

All configured weights and score/coverage values use the inclusive range
`0..=10_000`. At least one range bound is required for age and income ranges;
two bounds must be ordered. Empty or duplicate normalized preferences,
malformed ranges, and values beyond the basis-point scale return
`ScoringError`.

## Result semantics

Scores and coverage are integer basis points: `10_000` is 100.00%, `5_000` is
50.00%. Each dimension reports its criterion, configured weight, score,
coverage, and hard-condition result (when applicable). The result does not copy
raw profile facts, income values, birth dates, or chart detail.

Within a direction, the score is the weighted mean of each dimension's
`score_bps * coverage_bps`; requested but missing/non-consented data contributes
zero score and zero coverage rather than disappearing from the denominator.
Directional coverage is the weight-mean of dimension coverage. Zero-weight
hard-only dimensions remain explainable but do not change either aggregate.
With no positive-weight dimensions, the directional score and coverage are
zero.

A direction is eligible only if all of its hard conditions pass. `PairScore`
is eligible only if both directions are eligible. Its symmetric overall score
is the rounded mean of directional scores when eligible, and zero otherwise;
overall coverage is the rounded mean of directional coverage regardless of
eligibility. A rejected direction still reports its soft score and coverage for
explanation; callers must use `eligible` before treating the overall score as a
match.

## Example

```rust
use backend::domain::pair_preferences::{
    score_pair, AgePreference, MatchPreferences, MatchProfile, PairEvidence,
};

let requester = MatchProfile {
    preferences: MatchPreferences {
        age: Some(AgePreference {
            min_years: Some(25),
            max_years: Some(40),
            required: true,
            weight_bps: 2_000,
        }),
        ..Default::default()
    },
    ..Default::default()
};
let candidate = MatchProfile {
    age_years: Some(32),
    ..Default::default()
};
let result = score_pair(&requester, &candidate, &PairEvidence::default())
    .expect("valid scoring input");
assert!(result.a_to_b.eligible);
```

The import path above is illustrative; adapt it to the crate's module path after
registering `pair_preferences` in the domain module.
