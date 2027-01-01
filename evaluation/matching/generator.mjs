import { createHash } from 'node:crypto';

export const DATASET_SIZE = 10_000;
export const GENERATOR_VERSION = '1';
export const SPLITS = ['fit', 'validation', 'holdout'];

const REGIONS = [
  'bangkok',
  'central',
  'north',
  'northeast',
  'east',
  'west',
  'south',
  'international',
];
const INTERESTS = [
  'arts',
  'books',
  'cooking',
  'fitness',
  'gaming',
  'music',
  'outdoors',
  'pets',
  'photography',
  'science',
];
const LANGUAGES_BY_GROUP = {
  th: ['th'],
  en: ['en'],
  'th-en': ['th', 'en'],
  other: ['en', 'zh'],
};

const PROMPT_FAMILIES = [
  { id: 'age-18-24', kind: 'age', filter: { ageRange: [18, 24] } },
  { id: 'age-25-34', kind: 'age', filter: { ageRange: [25, 34] } },
  { id: 'age-35-49', kind: 'age', filter: { ageRange: [35, 49] } },
  { id: 'age-50-75', kind: 'age', filter: { ageRange: [50, 75] } },
  { id: 'language-thai', kind: 'language', filter: { languageGroup: 'th' } },
  { id: 'language-english', kind: 'language', filter: { languageGroup: 'en' } },
  { id: 'language-bilingual', kind: 'language', filter: { languageGroup: 'th-en' } },
  { id: 'language-other', kind: 'language', filter: { languageGroup: 'other' } },
  ...REGIONS.map((region) => ({
    id: `region-${region}`,
    kind: 'region',
    filter: { region },
  })),
  { id: 'smoke-free', kind: 'smoking', filter: { smoking: 'non_smoker' } },
  { id: 'interest-arts', kind: 'interest', filter: { interest: 'arts' } },
  { id: 'interest-outdoors', kind: 'interest', filter: { interest: 'outdoors' } },
  { id: 'intent-serious', kind: 'intent', filter: { intent: 'serious' } },
];

function makeRandom(seed, namespace) {
  const hash = createHash('sha256').update(`${seed}\0${namespace}`).digest();
  let state = hash.readUInt32LE(0);
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let value = state;
    value = Math.imul(value ^ (value >>> 15), value | 1);
    value ^= value + Math.imul(value ^ (value >>> 7), value | 61);
    return ((value ^ (value >>> 14)) >>> 0) / 4_294_967_296;
  };
}

function pick(random, values) {
  return values[Math.floor(random() * values.length)];
}

function weightedPick(random, entries) {
  let cursor = random();
  for (const [value, weight] of entries) {
    cursor -= weight;
    if (cursor < 0) return value;
  }
  return entries.at(-1)[0];
}

function shuffled(values, random) {
  const result = [...values];
  for (let index = result.length - 1; index > 0; index -= 1) {
    const swap = Math.floor(random() * (index + 1));
    [result[index], result[swap]] = [result[swap], result[index]];
  }
  return result;
}

function compareIds(left, right) {
  return left < right ? -1 : left > right ? 1 : 0;
}

function chooseMany(random, values, min, max) {
  const count = min + Math.floor(random() * (max - min + 1));
  return shuffled(values, random).slice(0, count).sort();
}

function makePartnerPreferences(random, age) {
  return {
    ageRange:
      random() < 0.62
        ? [Math.max(18, age - 12 - Math.floor(random() * 5)), Math.min(75, age + 12 + Math.floor(random() * 5))]
        : null,
    languages:
      random() < 0.72
        ? [...LANGUAGES_BY_GROUP[pick(random, ['th', 'en', 'th-en', 'other'])]]
        : null,
    region: random() < 0.28 ? pick(random, REGIONS) : null,
    mustInterest: random() < 0.18 ? pick(random, INTERESTS) : null,
    mustBeNonSmoker: random() < 0.24 ? true : null,
  };
}

function makePerson(index, random) {
  const age = 18 + Math.floor(random() * 58);
  const languageGroup =
    random() < 0.035
      ? null
      : weightedPick(random, [
          ['th', 0.655],
          ['en', 0.205],
          ['th-en', 0.136],
          ['other', 0.004],
        ]);
  const languages = languageGroup ? [...LANGUAGES_BY_GROUP[languageGroup]] : null;
  const region =
    random() < 0.045
      ? null
      : weightedPick(random, [
          ['bangkok', 0.36],
          ['central', 0.14],
          ['north', 0.12],
          ['northeast', 0.14],
          ['east', 0.08],
          ['west', 0.04],
          ['south', 0.10],
          ['international', 0.02],
        ]);
  const smoking =
    random() < 0.10
      ? null
      : weightedPick(random, [
          ['non_smoker', 0.79],
          ['smoker', 0.21],
        ]);
  const interests = random() < 0.08 ? null : chooseMany(random, INTERESTS, 1, 4);
  const relationshipIntent =
    random() < 0.06
      ? null
      : weightedPick(random, [
          ['serious', 0.49],
          ['dating', 0.37],
          ['friendship', 0.14],
        ]);

  return {
    id: `synthetic-person-${String(index + 1).padStart(5, '0')}`,
    split: null,
    age,
    region,
    languages,
    smoking,
    interests,
    relationshipIntent,
    partnerPreferences: makePartnerPreferences(random, age),
  };
}

function queryText(family, locale) {
  const filter = family.filter;
  if (locale === 'th') {
    if (filter.ageRange) return `ค้นหาผู้ใหญ่ อายุ ${filter.ageRange[0]}-${filter.ageRange[1]} ปี`;
    if (filter.languageGroup) return `ค้นหาผู้ใหญ่ที่สื่อสารภาษา ${filter.languageGroup}`;
    if (filter.region) return `ค้นหาผู้ใหญ่ในภูมิภาค ${filter.region}`;
    if (filter.smoking) return 'ค้นหาผู้ใหญ่ที่ไม่สูบบุหรี่';
    if (filter.interest) return `ค้นหาผู้ใหญ่ที่สนใจ ${filter.interest}`;
    return `ค้นหาผู้ใหญ่ที่มีเจตนาความสัมพันธ์แบบ ${filter.intent}`;
  }
  if (locale === 'en') {
    if (filter.ageRange) return `Find adults aged ${filter.ageRange[0]}-${filter.ageRange[1]}`;
    if (filter.languageGroup) return `Find adults communicating in ${filter.languageGroup}`;
    if (filter.region) return `Find adults in ${filter.region}`;
    if (filter.smoking) return 'Find adults who do not smoke';
    if (filter.interest) return `Find adults interested in ${filter.interest}`;
    return `Find adults seeking ${filter.intent}`;
  }
  if (filter.ageRange) return `หา adults อายุ ${filter.ageRange[0]}-${filter.ageRange[1]} ปี`;
  if (filter.languageGroup) return `หา adults ใช้ภาษา ${filter.languageGroup}`;
  if (filter.region) return `หา adults ใน ${filter.region}`;
  if (filter.smoking) return 'หา adults non-smoker';
  if (filter.interest) return `หา adults ชอบ ${filter.interest}`;
  return `หา adults intent ${filter.intent}`;
}

export function stableJsonLines(rows) {
  return rows.map((row) => JSON.stringify(row)).join('\n') + '\n';
}

export function generateEvaluationDataset(seed = 'hashtag-matching-eval-v1') {
  const profiles = Array.from({ length: DATASET_SIZE }, (_, index) =>
    makePerson(index, makeRandom(seed, `person:${index}`)),
  );
  const personOrder = shuffled(profiles, makeRandom(seed, 'person-split'));
  const fitCount = Math.floor(DATASET_SIZE * 0.8);
  const validationCount = Math.floor(DATASET_SIZE * 0.1);
  personOrder.forEach((person, index) => {
    person.split = index < fitCount ? 'fit' : index < fitCount + validationCount ? 'validation' : 'holdout';
  });

  const familyOrder = shuffled(PROMPT_FAMILIES, makeRandom(seed, 'prompt-family-split'));
  const familiesById = new Map();
  familyOrder.forEach((family, index) => {
    const split = index < 16 ? 'fit' : index < 18 ? 'validation' : 'holdout';
    familiesById.set(family.id, { ...family, split });
  });

  const bySplit = Object.fromEntries(
    SPLITS.map((split) => [
      split,
      shuffled(
        profiles.filter((profile) => profile.split === split),
        makeRandom(seed, `query-users:${split}`),
      ),
    ]),
  );
  const queryCounts = { fit: 0, validation: 0, holdout: 0 };
  const queries = [];
  for (const family of [...familiesById.values()].sort((a, b) => compareIds(a.id, b.id))) {
    const people = bySplit[family.split];
    for (let sample = 0; sample < 10; sample += 1) {
      const random = makeRandom(seed, `query:${family.id}:${sample}`);
      const locale = weightedPick(random, [
        ['th', 0.52],
        ['en', 0.30],
        ['mixed', 0.18],
      ]);
      const user = people[Math.floor(random() * people.length)];
      const index = queryCounts[family.split]++;
      const promptFamily = familiesById.get(family.id);
      queries.push({
        id: `synthetic-query-${family.id}-${String(sample + 1).padStart(2, '0')}`,
        split: family.split,
        promptFamily: family.id,
        locale,
        text: queryText(promptFamily, locale),
        userId: user.id,
        constraints: { ...promptFamily.filter },
      });
    }
  }

  return {
    metadata: {
      syntheticOnly: true,
      realMemberDataIncluded: false,
      realPreferenceOutcomesIncluded: false,
      seed: String(seed),
      generatorVersion: GENERATOR_VERSION,
      profileCount: profiles.length,
      promptFamilyCount: familiesById.size,
      queryCount: queries.length,
      splitPolicy: {
        personCounts: { fit: 8000, validation: 1000, holdout: 1000 },
        promptFamilyCounts: { fit: 16, validation: 2, holdout: 2 },
        querySamplesPerFamily: 10,
      },
    },
    profiles,
    promptFamilies: [...familiesById.values()].sort((a, b) => compareIds(a.id, b.id)),
    queries: queries.sort((a, b) => compareIds(a.id, b.id)),
  };
}
