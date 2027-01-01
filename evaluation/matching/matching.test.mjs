import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { generateEvaluationDataset, stableJsonLines } from './generator.mjs';
import { checkEligibility, labelSyntheticPair } from './oracle.mjs';
import { precisionAtK, recallAtK, runEvaluation } from './run.mjs';

function hash(value) {
  return createHash('sha256').update(value).digest('hex');
}

test('generator is deterministic, adult-only, and separated by person and prompt family', () => {
  const first = generateEvaluationDataset('focused-test-seed');
  const second = generateEvaluationDataset('focused-test-seed');

  assert.equal(first.profiles.length, 10_000);
  assert.ok(first.profiles.every((person) => Number.isInteger(person.age) && person.age >= 18));
  assert.equal(hash(stableJsonLines(first.profiles)), hash(stableJsonLines(second.profiles)));
  assert.equal(hash(stableJsonLines(first.queries)), hash(stableJsonLines(second.queries)));
  assert.deepEqual(first.metadata.splitPolicy.personCounts, { fit: 8000, validation: 1000, holdout: 1000 });

  const profileSplits = new Map(first.profiles.map((person) => [person.id, person.split]));
  const familySplits = new Map(first.promptFamilies.map((family) => [family.id, family.split]));
  assert.deepEqual(
    Object.fromEntries(['fit', 'validation', 'holdout'].map((split) => [
      split,
      first.profiles.filter((person) => person.split === split).length,
    ])),
    { fit: 8000, validation: 1000, holdout: 1000 },
  );
  assert.deepEqual(
    Object.fromEntries(['fit', 'validation', 'holdout'].map((split) => [
      split,
      first.promptFamilies.filter((family) => family.split === split).length,
    ])),
    { fit: 16, validation: 2, holdout: 2 },
  );
  assert.ok(first.queries.every((query) =>
    profileSplits.get(query.userId) === query.split && familySplits.get(query.promptFamily) === query.split,
  ));
});

test('exhaustive oracle rejects missing required values and reciprocal violations', () => {
  const user = {
    id: 'user',
    age: 30,
    region: 'north',
    languages: ['th'],
    smoking: 'non_smoker',
    interests: ['arts'],
    relationshipIntent: 'serious',
    partnerPreferences: {},
  };
  const candidate = {
    id: 'candidate',
    age: 31,
    region: 'north',
    languages: ['th'],
    smoking: 'non_smoker',
    interests: ['arts'],
    relationshipIntent: 'serious',
    partnerPreferences: {},
  };
  const query = { constraints: { ageRange: [30, 35], languageGroup: 'th' } };
  assert.deepEqual(checkEligibility(user, candidate, query), { eligible: true, reason: null });
  assert.equal(checkEligibility(user, { ...candidate, age: 17 }, query).reason, 'adult_only');
  assert.equal(checkEligibility(user, { ...candidate, languages: null }, query).reason, 'query_language');
  assert.equal(checkEligibility(user, { ...candidate, partnerPreferences: { mustBeNonSmoker: true } }, {
    constraints: {},
  }).eligible, true);
  assert.equal(checkEligibility({ ...user, smoking: null }, {
    ...candidate,
    partnerPreferences: { mustBeNonSmoker: true },
  }, { constraints: {} }).reason, 'reciprocal_smoking_preference');
});

test('synthetic regression corpus enforces Thai hard constraints and missing-data behavior', async () => {
  const fixturePath = resolve(dirname(fileURLToPath(import.meta.url)), 'fixtures', 'regression-cases.json');
  const fixture = JSON.parse(await readFile(fixturePath, 'utf8'));

  assert.equal(fixture.metadata.syntheticOnly, true);
  assert.equal(fixture.metadata.realMemberDataIncluded, false);
  assert.equal(fixture.metadata.realPreferenceOutcomesIncluded, false);
  assert.ok(fixture.cases.some((regression) => regression.id === 'thai-multi-constraint-match'));
  assert.ok(fixture.cases.some((regression) => regression.id === 'thai-optional-filter-opt-out'));

  for (const regression of fixture.cases) {
    const user = { ...fixture.defaults.user, ...regression.user };
    const candidate = { ...fixture.defaults.candidate, ...regression.candidate };
    const actual = checkEligibility(user, candidate, { constraints: regression.constraints });
    assert.deepEqual(actual, regression.expected, regression.id);
  }
});

test('synthetic labels are explicitly non-real outcomes and expose both response classes', () => {
  const profile = {
    id: 'synthetic-person-a',
    age: 30,
    region: 'north',
    languages: ['th'],
    smoking: 'non_smoker',
    interests: ['arts'],
    relationshipIntent: 'serious',
    partnerPreferences: { ageRange: [25, 35], languages: ['th'], region: 'north', mustInterest: null, mustBeNonSmoker: null },
  };
  const compatible = {
    ...profile,
    id: 'synthetic-person-b',
    age: 31,
    partnerPreferences: { ageRange: [25, 35], languages: ['th'], region: 'north', mustInterest: null, mustBeNonSmoker: null },
  };
  const incompatible = {
    ...profile,
    id: 'synthetic-person-c',
    age: 60,
    region: 'south',
    languages: ['en'],
    smoking: 'smoker',
    interests: ['gaming'],
    relationshipIntent: 'friendship',
    partnerPreferences: { ageRange: [50, 70], languages: ['en'], region: 'south', mustInterest: null, mustBeNonSmoker: null },
  };
  assert.equal(labelSyntheticPair(profile, compatible).label, 'synthetic_accept');
  assert.equal(labelSyntheticPair(profile, incompatible).label, 'synthetic_reject');
  assert.equal(labelSyntheticPair(profile, compatible).realOutcome, false);
});

test('recall@k divides retrieved relevant items by the full relevant set', () => {
  assert.equal(recallAtK(['a', 'b', 'c'], ['a', 'b', 'd', 'e'], 2), 0.5);
});

test('precision@k contributes zero when a prompt has no synthetic accepts', () => {
  assert.equal(precisionAtK(['a', 'b'], [], 2), 0);
  assert.equal(precisionAtK(['a', 'b'], ['a'], 2), 0.5);
  assert.equal(precisionAtK([], [], 2), 0);
});

test('evaluation exhaustively checks held-out candidates and reports synthetic-only comparisons', async () => {
  const result = runEvaluation('hashtag-matching-eval-v1');
  const { report, dataset, pairExamples } = result;
  const checksExpected = dataset.queries.reduce((sum, query) => {
    return sum + dataset.profiles.filter((person) => person.split === query.split).length - 1;
  }, 0);

  assert.equal(report.metadata.profileCount, 10_000);
  assert.equal(report.exhaustiveOracle.candidateChecks, checksExpected);
  assert.equal(report.exhaustiveOracle.eligiblePairs, report.exhaustiveOracle.syntheticPairLabels.accepted + report.exhaustiveOracle.syntheticPairLabels.rejected);
  assert.ok(report.exhaustiveOracle.syntheticPairLabels.accepted > 0);
  assert.ok(report.exhaustiveOracle.syntheticPairLabels.rejected > 0);
  assert.ok(pairExamples.every((pair) => pair.realOutcome === false && pair.label.startsWith('synthetic_')));
  assert.equal(report.distributions.languages.reduce((sum, row) => sum + row.count, 0), 10_000);
  assert.equal(report.distributions.regions.reduce((sum, row) => sum + row.count, 0), 10_000);
  assert.equal(report.profileMissingness.find((field) => field.field === 'age').missing, 0);
  assert.ok(report.distributions.rareIntersections.cells.length > 0);
  assert.ok(report.baselines.v1.metrics.syntheticRecallAt20 !== null);
  assert.ok(report.baselines.v2.metrics.syntheticRecallAt20 !== null);
  assert.equal(report.baselines.v1.metrics.precisionPromptDenominator, 200);
  assert.equal(report.baselines.v2.metrics.precisionPromptDenominator, 200);
  assert.equal(report.baselines.v1.metrics.promptsWithSyntheticAcceptLabels, 193);
  assert.equal(report.baselines.v2.metrics.promptsWithSyntheticAcceptLabels, 193);
  assert.equal(report.baselines.v1.metrics.recallPromptDenominator, 193);
  assert.equal(report.baselines.v2.metrics.recallPromptDenominator, 193);
  assert.equal(report.baselines.v1.metrics.ndcgPromptDenominator, 193);
  assert.equal(report.baselines.v2.metrics.ndcgPromptDenominator, 193);
  const fixtureReportPath = resolve(dirname(fileURLToPath(import.meta.url)), 'fixtures', 'report.json');
  assert.deepEqual(report, JSON.parse(await readFile(fixtureReportPath, 'utf8')));
});

test('checked-in canonical fixture matches the SHA-256 manifest', async () => {
  const fixtures = resolve(dirname(fileURLToPath(import.meta.url)), 'fixtures');
  const report = JSON.parse(await readFile(resolve(fixtures, 'report.json'), 'utf8'));
  const files = [
    ['synthetic_people.jsonl', 'syntheticPeopleSha256'],
    ['synthetic_prompt_families.jsonl', 'promptFamiliesSha256'],
    ['synthetic_queries.jsonl', 'syntheticQueriesSha256'],
    ['synthetic_labeled_pair_examples.jsonl', 'syntheticPairExamplesSha256'],
  ];
  for (const [filename, hashKey] of files) {
    const contents = await readFile(resolve(fixtures, filename), 'utf8');
    assert.equal(hash(contents), report.metadata.generatedArtifacts[hashKey], filename);
  }
  assert.equal(report.metadata.profileCount, 10_000);
  assert.equal(report.metadata.realMemberDataIncluded, false);
  assert.equal(report.metadata.realPreferenceOutcomesIncluded, false);
  assert.equal((await readFile(resolve(fixtures, 'synthetic_people.jsonl'), 'utf8')).trim().split('\n').length, 10_000);
});
