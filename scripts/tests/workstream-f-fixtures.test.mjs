import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const fixtureUrl = new URL('../../e2e/fixtures/workstream-f-synthetic.json', import.meta.url);
const fixtures = JSON.parse(await readFile(fixtureUrl, 'utf8'));
const referenceUrl = new URL('../../e2e/fixtures/workstream-f-chart-reference.json', import.meta.url);
const references = JSON.parse(await readFile(referenceUrl, 'utf8'));

function utcFromLocalAndOffset(date, time, offsetSeconds) {
  const [year, month, day] = date.split('-').map(Number);
  const [hour, minute] = time.split(':').map(Number);
  return new Date(Date.UTC(year, month - 1, day, hour, minute) - offsetSeconds * 1000)
    .toISOString()
    .replace('.000Z', 'Z');
}

function buildRankingCandidates(spec) {
  return Array.from({ length: spec.candidate_count }, (_, index) => ({
    id: `synthetic-candidate-${String(index + 1).padStart(5, '0')}`,
    eligible: (index + 1) % spec.ineligible_every !== 0,
    score:
      (((index + 1) * spec.score_multiplier) % spec.score_modulus) /
      spec.score_divisor,
  }));
}

function rankCandidates(candidates) {
  return candidates
    .filter((candidate) => candidate.eligible)
    .sort((left, right) => right.score - left.score || left.id.localeCompare(right.id));
}

test('workstream F Arcana references are synthetic product fixtures, not locally calculated scores', () => {
  assert.equal(fixtures.synthetic_only, true);
  assert.equal(fixtures.arcana.rules_version, 'hashtag-matrix-v1');
  assert.equal(fixtures.arcana.golden.birth_date, '1999-11-25');
  assert.equal(fixtures.arcana.partner.birth_date, '2000-02-14');
  assert.equal(fixtures.arcana.reference_kind, 'owner-provided-golden');
});

test('independent chart references pin source, conventions, and tolerances', () => {
  assert.equal(references.synthetic_only, true);
  assert.equal(references.references.western_sun_position.source, 'NASA/JPL Horizons API, DE441');
  assert.equal(references.references.western_sun_position.absolute_tolerance_degrees, 0.03);
  assert.equal(
    references.references.timezone_rules.source,
    'IANA Time Zone Database',
  );
  assert.equal(references.references.bazi_cycle.independent_dated_fixture_available, false);
  assert.equal(references.references.matrix_arcana.independent_reference_available, false);
});

test('birth-only search preserves unknown time and optional MBTI without agent-chat input', () => {
  const scenario = fixtures.birth_only_search;
  assert.equal(scenario.birth_time_local, null);
  assert.equal(scenario.birth_time_precision, 'unknown');
  assert.equal(scenario.mbti_type, null);
  assert.equal(scenario.expected.matrix_complete, true);
  assert.equal(scenario.expected.natal_hour_dependent_facts, 'unknown_or_omitted');
  assert.equal(scenario.expected.search_without_message, true);
  assert.equal(scenario.expected.agent_chat_requests, 0);
});

test('midnight and repeated-hour DST fixtures retain local birth dates and selected offsets', () => {
  for (const scenario of fixtures.midnight_dst) {
    assert.equal(
      utcFromLocalAndOffset(
        scenario.local_date,
        scenario.local_time,
        scenario.utc_offset_seconds,
      ),
      scenario.expected_instant_utc,
      scenario.id,
    );
  }
  const fold = fixtures.midnight_dst.filter((scenario) => scenario.occurrence);
  assert.deepEqual(
    fold.map((scenario) => scenario.occurrence),
    ['earlier', 'later'],
  );
  assert.notEqual(fold[0].expected_instant_utc, fold[1].expected_instant_utc);
});

test('mandatory hard filters reject below-threshold and unknown facts; optional filters do not exclude', () => {
  const mandatory = fixtures.hard_filters.mandatory_salary;
  const optional = fixtures.hard_filters.optional_salary;
  assert.deepEqual(
    mandatory.candidates.filter((candidate) => candidate.eligible).map((candidate) => candidate.id),
    ['mandatory-above'],
  );
  assert.deepEqual(
    optional.candidates.filter((candidate) => candidate.eligible).map((candidate) => candidate.id),
    ['optional-above', 'optional-below', 'optional-unknown'],
  );
  assert.equal(optional.unknown_value_is_not_a_pass, true);
  assert.equal(optional.unknown_value_gets_no_preference_credit, true);
});

test('revocation, model-failure, legacy-entry and chat fixtures encode denial/fallback invariants', () => {
  const revocation = fixtures.consent_revocation;
  for (const requiredResource of [
    'chart_revision',
    'derived_facts',
    'interpretation_cache',
    'match_history',
    'share_preview',
    'matching_projection',
    'search_results',
  ]) {
    assert.ok(revocation.delete_or_invalidate.includes(requiredResource), requiredResource);
  }
  assert.equal(revocation.in_flight_generation, 'cancel');
  assert.ok(
    fixtures.llm_failures.every(
      ({ expected, must_not }) =>
        expected === 'calculated_facts_remain_viewable' &&
        must_not.includes('invent_calculation'),
    ),
  );
  assert.equal(fixtures.legacy_deep_link.destination, 'Discover');
  assert.equal(fixtures.legacy_deep_link.restore_old_prompt_or_history, false);
  assert.equal(fixtures.legacy_deep_link.agent_chat_requests, 0);
  assert.deepEqual(
    fixtures.chat_authorization.map(({ state, requester_can_send, recipient_can_send }) => [
      state,
      requester_can_send,
      recipient_can_send,
    ]),
    [
      ['request_pending', false, false],
      ['accepted', true, true],
      ['rejected', false, false],
      ['blocked', false, false],
    ],
  );
});

test('10k ranking fixture produces a deterministic filtered ordering', () => {
  const spec = fixtures.ranking_10k;
  const candidates = buildRankingCandidates(spec);
  const ranked = rankCandidates(candidates);
  const repeated = rankCandidates(buildRankingCandidates(spec));
  assert.equal(candidates.length, 10000);
  assert.equal(ranked.length, spec.expected_eligible_count);
  assert.deepEqual(ranked, repeated);
  assert.ok(
    ranked.every(
      (candidate, index) =>
        index === 0 ||
        ranked[index - 1].score > candidate.score ||
        (ranked[index - 1].score === candidate.score &&
          ranked[index - 1].id.localeCompare(candidate.id) <= 0),
    ),
  );
  assert.ok(candidates.filter((candidate) => !candidate.eligible).every((candidate) =>
    !ranked.some((rankedCandidate) => rankedCandidate.id === candidate.id),
  ));
});
