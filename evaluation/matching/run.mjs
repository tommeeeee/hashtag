#!/usr/bin/env node

import { createHash } from 'node:crypto';
import { mkdir, writeFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { rankCandidates, scoreV1, scoreV2 } from './baselines.mjs';
import { generateEvaluationDataset, SPLITS, stableJsonLines } from './generator.mjs';
import { checkEligibility, labelSyntheticPair } from './oracle.mjs';

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const DEFAULT_OUTPUT_DIR = resolve(SCRIPT_DIR, 'generated');
const ACCEPTED_LABEL = 'synthetic_accept';
const K_RECALL = 20;
const K_NDCG = 10;

function hashText(text) {
  return createHash('sha256').update(text).digest('hex');
}

function percent(count, total) {
  return total === 0 ? 0 : Number(((count / total) * 100).toFixed(4));
}

function increment(map, key) {
  map.set(key, (map.get(key) ?? 0) + 1);
}

function summarizeCounts(map, total, keyName) {
  return [...map.entries()]
    .sort(([left], [right]) => (left < right ? -1 : left > right ? 1 : 0))
    .map(([value, count]) => ({ [keyName]: value, count, percent: percent(count, total) }));
}

function profileMissingness(profiles) {
  const fields = [
    ['age', (person) => person.age],
    ['region', (person) => person.region],
    ['languages', (person) => person.languages],
    ['smoking', (person) => person.smoking],
    ['interests', (person) => person.interests],
    ['relationshipIntent', (person) => person.relationshipIntent],
    ['partnerPreferences.ageRange', (person) => person.partnerPreferences.ageRange],
    ['partnerPreferences.languages', (person) => person.partnerPreferences.languages],
    ['partnerPreferences.region', (person) => person.partnerPreferences.region],
    ['partnerPreferences.mustInterest', (person) => person.partnerPreferences.mustInterest],
    ['partnerPreferences.mustBeNonSmoker', (person) => person.partnerPreferences.mustBeNonSmoker],
  ];
  return fields.map(([field, read]) => {
    const missing = profiles.filter((person) => read(person) === null).length;
    return { field, missing, percent: percent(missing, profiles.length), total: profiles.length };
  });
}

function primaryLanguage(languages) {
  if (!languages) return 'missing';
  if (languages.length === 1 && languages[0] === 'th') return 'th';
  if (languages.length === 1 && languages[0] === 'en') return 'en';
  if (languages.length === 2 && languages.includes('th') && languages.includes('en')) return 'th-en';
  return 'other';
}

function summarizeDemographics(profiles) {
  const languageCounts = new Map();
  const regionCounts = new Map();
  const intersectionCounts = new Map();
  for (const person of profiles) {
    const language = primaryLanguage(person.languages);
    const region = person.region ?? 'missing';
    const smoking = person.smoking ?? 'missing';
    increment(languageCounts, language);
    increment(regionCounts, region);
    if (language !== 'missing' && region !== 'missing' && smoking !== 'missing') {
      increment(intersectionCounts, `${language} × ${region} × ${smoking}`);
    }
  }
  const rareIntersections = [...intersectionCounts.entries()]
    .filter(([, count]) => count < Math.max(10, Math.ceil(profiles.length * 0.01)))
    .sort(([leftKey, leftCount], [rightKey, rightCount]) =>
      leftCount - rightCount || (leftKey < rightKey ? -1 : leftKey > rightKey ? 1 : 0),
    )
    .slice(0, 20)
    .map(([intersection, count]) => ({ intersection, count, percent: percent(count, profiles.length) }));
  return {
    languages: summarizeCounts(languageCounts, profiles.length, 'languageGroup'),
    regions: summarizeCounts(regionCounts, profiles.length, 'region'),
    rareIntersections: {
      definition: 'Observed language group × region × smoking cells with fewer than 1% of all synthetic profiles; missing values are excluded.',
      cells: rareIntersections,
    },
  };
}

function splitReport(dataset) {
  const profilesBySplit = new Map(SPLITS.map((split) => [split, 0]));
  const familiesBySplit = new Map(SPLITS.map((split) => [split, 0]));
  const queriesBySplit = new Map(SPLITS.map((split) => [split, 0]));
  for (const profile of dataset.profiles) increment(profilesBySplit, profile.split);
  for (const family of dataset.promptFamilies) increment(familiesBySplit, family.split);
  for (const query of dataset.queries) increment(queriesBySplit, query.split);
  return SPLITS.map((split) => ({
    split,
    people: profilesBySplit.get(split),
    promptFamilies: familiesBySplit.get(split),
    prompts: queriesBySplit.get(split),
  }));
}

function ensureSplitIsolation(dataset) {
  const people = new Map(dataset.profiles.map((profile) => [profile.id, profile.split]));
  const families = new Map(dataset.promptFamilies.map((family) => [family.id, family.split]));
  for (const query of dataset.queries) {
    if (people.get(query.userId) !== query.split || families.get(query.promptFamily) !== query.split) {
      throw new Error(`Split leakage detected in ${query.id}`);
    }
  }
  if (new Set(people.values()).size !== SPLITS.length || new Set(families.values()).size !== SPLITS.length) {
    throw new Error('Expected each of fit, validation, and holdout to contain disjoint people and prompt families');
  }
}

function sampleRows(rows, limit = 2) {
  if (rows.length <= limit) return rows;
  if (limit === 1) return [rows[0]];
  return Array.from({ length: limit }, (_, index) => rows[Math.floor((index * (rows.length - 1)) / (limit - 1))]);
}

function ndcgAt(ranked, relevantIds, limit) {
  const relevant = new Set(relevantIds);
  const dcg = ranked.slice(0, limit).reduce((sum, entry, index) => {
    return sum + (relevant.has(entry.candidate.id) ? 1 / Math.log2(index + 2) : 0);
  }, 0);
  const idealCount = Math.min(relevant.size, limit);
  const idcg = Array.from({ length: idealCount }, (_, index) => 1 / Math.log2(index + 2)).reduce((sum, value) => sum + value, 0);
  return idcg === 0 ? null : dcg / idcg;
}

export function recallAtK(rankedIds, relevantIds, limit) {
  const relevant = new Set(relevantIds);
  if (relevant.size === 0) return 0;
  const retrieved = rankedIds.slice(0, limit).filter((id) => relevant.has(id)).length;
  return retrieved / relevant.size;
}

export function precisionAtK(rankedIds, relevantIds, limit) {
  const top = rankedIds.slice(0, limit);
  if (top.length === 0) return 0;
  const relevant = new Set(relevantIds);
  return top.filter((id) => relevant.has(id)).length / top.length;
}

function emptyMetricAccumulator() {
  return { queries: 0, queriesWithPositiveLabels: 0, recall: 0, precision: 0, ndcg: 0, ndcgQueries: 0 };
}

function addRankingMetrics(accumulator, ranked, acceptedIds) {
  accumulator.queries += 1;
  const rankedIds = ranked.map((entry) => entry.candidate.id);
  accumulator.precision += precisionAtK(rankedIds, acceptedIds, K_RECALL);
  if (acceptedIds.length === 0) return;
  accumulator.queriesWithPositiveLabels += 1;
  accumulator.recall += recallAtK(rankedIds, acceptedIds, K_RECALL);
  const ndcg = ndcgAt(ranked, acceptedIds, K_NDCG);
  if (ndcg !== null) {
    accumulator.ndcg += ndcg;
    accumulator.ndcgQueries += 1;
  }
}

function finishRankingMetrics(accumulator) {
  const denominator = accumulator.queriesWithPositiveLabels;
  return {
    evaluatedPrompts: accumulator.queries,
    precisionPromptDenominator: accumulator.queries,
    promptsWithSyntheticAcceptLabels: denominator,
    recallPromptDenominator: denominator,
    ndcgPromptDenominator: accumulator.ndcgQueries,
    syntheticRecallAt20: denominator ? Number((accumulator.recall / denominator).toFixed(6)) : null,
    syntheticPrecisionAt20: accumulator.queries ? Number((accumulator.precision / accumulator.queries).toFixed(6)) : null,
    syntheticNdcgAt10: accumulator.ndcgQueries ? Number((accumulator.ndcg / accumulator.ndcgQueries).toFixed(6)) : null,
  };
}

function makePairExample(query, user, candidate, label) {
  return {
    id: `${query.id}::${candidate.id}`,
    split: query.split,
    promptFamily: query.promptFamily,
    promptId: query.id,
    userId: user.id,
    candidateId: candidate.id,
    label: label.label,
    labelSchema: label.labelSchema,
    userUtility: label.userUtility,
    candidateUtility: label.candidateUtility,
    realOutcome: false,
  };
}

export function runEvaluation(seed = 'hashtag-matching-eval-v1') {
  const dataset = generateEvaluationDataset(seed);
  if (dataset.profiles.length !== 10_000 || dataset.profiles.some((person) => person.age < 18)) {
    throw new Error('The generated dataset must contain exactly 10,000 adults');
  }
  ensureSplitIsolation(dataset);

  const profileById = new Map(dataset.profiles.map((profile) => [profile.id, profile]));
  const profilesBySplit = new Map(SPLITS.map((split) => [
    split,
    dataset.profiles.filter((profile) => profile.split === split),
  ]));
  const reasons = new Map();
  const splitCounters = new Map(SPLITS.map((split) => [
    split,
    { exhaustiveCandidateChecks: 0, eligiblePairs: 0, syntheticAccept: 0, syntheticReject: 0 },
  ]));
  const pairExamples = [];
  const v1Metrics = emptyMetricAccumulator();
  const v2Metrics = emptyMetricAccumulator();
  let exhaustiveCandidateChecks = 0;
  let eligiblePairs = 0;
  let syntheticAccept = 0;
  let syntheticReject = 0;

  for (const query of dataset.queries) {
    const user = profileById.get(query.userId);
    const candidates = profilesBySplit.get(query.split).filter((candidate) => candidate.id !== user.id);
    const eligible = [];
    const acceptedIds = [];
    const labeledByDecision = { synthetic_accept: [], synthetic_reject: [] };
    const splitCount = splitCounters.get(query.split);
    exhaustiveCandidateChecks += candidates.length;
    splitCount.exhaustiveCandidateChecks += candidates.length;

    for (const candidate of candidates) {
      const decision = checkEligibility(user, candidate, query);
      if (!decision.eligible) {
        increment(reasons, decision.reason);
        continue;
      }
      eligible.push(candidate);
      const label = labelSyntheticPair(user, candidate);
      labeledByDecision[label.label].push({ candidate, label });
      eligiblePairs += 1;
      splitCount.eligiblePairs += 1;
      if (label.label === ACCEPTED_LABEL) {
        acceptedIds.push(candidate.id);
        syntheticAccept += 1;
        splitCount.syntheticAccept += 1;
      } else {
        syntheticReject += 1;
        splitCount.syntheticReject += 1;
      }
    }

    const v1Ranked = rankCandidates(user, eligible, scoreV1);
    const v2Ranked = rankCandidates(user, eligible, scoreV2);
    addRankingMetrics(v1Metrics, v1Ranked, acceptedIds);
    addRankingMetrics(v2Metrics, v2Ranked, acceptedIds);

    for (const decision of ['synthetic_accept', 'synthetic_reject']) {
      for (const entry of sampleRows(labeledByDecision[decision].sort((a, b) => a.candidate.id < b.candidate.id ? -1 : 1))) {
        pairExamples.push(makePairExample(query, user, entry.candidate, entry.label));
      }
    }
  }

  const profilesText = stableJsonLines(dataset.profiles);
  const familiesText = stableJsonLines(dataset.promptFamilies);
  const queriesText = stableJsonLines(dataset.queries);
  const pairsText = stableJsonLines(pairExamples);
  const report = {
    metadata: {
      ...dataset.metadata,
      oracle: 'independent exhaustive eligibility rules in evaluation/matching/oracle.mjs; not imported from production',
      baselineScope: 'offline synthetic proxies; no production ranking, paid API, member data, or human outcome claims',
      generatedArtifacts: {
        syntheticPeopleSha256: hashText(profilesText),
        promptFamiliesSha256: hashText(familiesText),
        syntheticQueriesSha256: hashText(queriesText),
        syntheticPairExamplesSha256: hashText(pairsText),
      },
    },
    splits: splitReport(dataset).map((split) => ({
      ...split,
      exhaustiveCandidateChecks: splitCounters.get(split.split).exhaustiveCandidateChecks,
      eligiblePairs: splitCounters.get(split.split).eligiblePairs,
      syntheticAccept: splitCounters.get(split.split).syntheticAccept,
      syntheticReject: splitCounters.get(split.split).syntheticReject,
    })),
    profileMissingness: profileMissingness(dataset.profiles),
    distributions: summarizeDemographics(dataset.profiles),
    promptLanguages: summarizeCounts(
      new Map(['th', 'en', 'mixed'].map((locale) => [locale, dataset.queries.filter((query) => query.locale === locale).length])),
      dataset.queries.length,
      'locale',
    ),
    exhaustiveOracle: {
      candidateChecks: exhaustiveCandidateChecks,
      eligiblePairs,
      excludedByReason: summarizeCounts(reasons, exhaustiveCandidateChecks - eligiblePairs, 'reason'),
      syntheticPairLabels: {
        source: 'deterministic simulated preference function; labels are synthetic only',
        realOutcomes: false,
        accepted: syntheticAccept,
        rejected: syntheticReject,
        examplesWritten: pairExamples.length,
        samplePolicy: 'up to two accepted and two rejected eligible pairs per prompt; deterministic ID-ordered samples',
      },
    },
    baselines: {
      v1: {
        name: 'v1 one-way local relevance proxy',
        formula: '0.40 age + 0.25 region + 0.20 language overlap + 0.15 interest overlap + 0.08 same-region bonus + 0.05 shared-interest bonus, clamped to [0,1]',
        metrics: finishRankingMetrics(v1Metrics),
      },
      v2: {
        name: 'v2 reciprocal hybrid local proxy',
        formula: '50% forward aspect score + 50% candidate-to-user preference score + the v2 aspect boost, clamped to [0,1]',
        metrics: finishRankingMetrics(v2Metrics),
      },
      comparisonLimitations: [
        'These are independent offline ranking proxies, not executions of the production v1 or v2 code paths.',
        'No embedding provider, network service, paid call, or Docker service is used.',
        'All ranking relevance metrics are against synthetic labels and must not be interpreted as real-member preference or satisfaction.',
      ],
    },
  };
  return { dataset, pairExamples, report, artifacts: { profilesText, familiesText, queriesText, pairsText } };
}

export async function writeEvaluationArtifacts(outputDir, result) {
  await mkdir(outputDir, { recursive: true });
  const files = [
    ['synthetic_people.jsonl', result.artifacts.profilesText],
    ['synthetic_prompt_families.jsonl', result.artifacts.familiesText],
    ['synthetic_queries.jsonl', result.artifacts.queriesText],
    ['synthetic_labeled_pair_examples.jsonl', result.artifacts.pairsText],
    ['report.json', `${JSON.stringify(result.report, null, 2)}\n`],
  ];
  for (const [name, content] of files) {
    await writeFile(resolve(outputDir, name), content, { encoding: 'utf8', flag: 'w' });
  }
  return files.map(([name]) => resolve(outputDir, name));
}

function parseArgs(args) {
  let seed = 'hashtag-matching-eval-v1';
  let outputDir = DEFAULT_OUTPUT_DIR;
  for (const argument of args) {
    if (argument === '--help') return { help: true };
    if (argument.startsWith('--seed=')) seed = argument.slice('--seed='.length);
    else if (argument.startsWith('--out-dir=')) outputDir = resolve(argument.slice('--out-dir='.length));
    else throw new Error(`Unknown argument: ${argument}`);
  }
  return { seed, outputDir, help: false };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const args = parseArgs(process.argv.slice(2));
    if (args.help) {
      console.log('Usage: node evaluation/matching/run.mjs [--seed=SEED] [--out-dir=PATH]');
    } else {
      const result = runEvaluation(args.seed);
      const writtenFiles = await writeEvaluationArtifacts(args.outputDir, result);
      console.log(JSON.stringify({ report: result.report, files: writtenFiles }, null, 2));
    }
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}
