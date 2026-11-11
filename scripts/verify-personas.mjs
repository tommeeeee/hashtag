#!/usr/bin/env node
/**
 * Verifies that the seeded persona pool is filtered correctly by the live API.
 *
 * Creates a female viewer in Thailand who asks for a male, 24-38, Thailand,
 * non-smoking partner with the cluster-zero interests. It then checks:
 *   1. the known hero persona is returned;
 *   2. every returned candidate satisfies both people's hard constraints;
 *   3. deliberately incompatible "trap" users never appear;
 *   4. blocking a returned candidate removes them from the next response.
 *
 * Requires the 1000-persona seed (scripts/persona-1000.mjs) and DEMO_MODE=true.
 */
import { access, readFile } from 'node:fs/promises';
import { createPersonaUser, request } from './persona-1000.mjs';

const API = (process.env.BASE_URL || process.env.API_URL || 'http://127.0.0.1:8080')
  .replace(/\/$/, '');
const MIN_USERS = Number(process.env.MIN_PERSONAS || '1000');
const MANIFEST = new URL(
  process.argv[2] || process.env.PERSONA_MANIFEST || '../fixtures/personas-1000.json',
  import.meta.url
);
try {
  await access(MANIFEST);
} catch {
  console.error(
    `Persona manifest not found: ${MANIFEST.pathname}\n` +
      'Generate it first with `node scripts/persona-1000.mjs` (writes fixtures/personas-1000.json),\n' +
      'or pass a path: `node scripts/verify-personas.mjs <manifest.json>` / PERSONA_MANIFEST=...'
  );
  process.exit(1);
}
const PASSWORD = 'HastagPersona!2026';
const INTERESTS = ['coffee', 'cats', 'hiking', 'reading', 'cooking', 'running'];

const failures = [];
function check(condition, message) {
  if (!condition) failures.push(message);
}
function list(items) {
  return `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;
}

function viewerPrompts(name) {
  return {
    self_prompt:
      `My name is ${name}, age 28, female, living in Thailand. ` +
      'I work as designer. I studied at Chulalongkorn University. ' +
      `I enjoy ${list(INTERESTS)}. I am a non-smoker. MBTI INFP.`,
    partner_prompt:
      'I would like a partner. The gender must be male. ' +
      'They must be aged 24 to 38. They must live in Thailand. ' +
      `I like ${list(INTERESTS)}. No smoking.`,
  };
}

function trapPersona(kind, index, prompts) {
  const phoneTail = String((Date.now() + index * 7919) % 10_000_000).padStart(7, '0');
  return {
    kind,
    phone: `+669${index}${phoneTail}`,
    email: `trap.${Date.now()}.${kind}@example.test`,
    password: PASSWORD,
    self_prompt: prompts.self,
    partner_prompt: prompts.partner,
  };
}

const run = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
const viewerPhone = `+6692${String(Date.now() % 10_000_000).padStart(7, '0')}`;

console.log(`verifying ${MANIFEST.pathname} against ${API}`);
const manifest = JSON.parse(await readFile(MANIFEST, 'utf8'));
check(manifest.synthetic === true, 'manifest is not marked synthetic');
check(
  manifest.count >= MIN_USERS,
  `manifest has ${manifest.count} users, expected at least ${MIN_USERS}`
);
const byId = new Map((manifest.users || []).map((user) => [user.user_id, user]));
const hero = manifest.users?.[0];
check(Boolean(hero), 'manifest has no hero persona');
check(
  byId.size >= MIN_USERS,
  `manifest exposes ${byId.size} user ids, expected at least ${MIN_USERS}`
);

const prompts = viewerPrompts(`Viewer${run}`);
const viewer = await createPersonaUser(API, {
  phone: viewerPhone,
  email: `viewer.${run}@example.test`,
  password: PASSWORD,
  self_prompt: prompts.self_prompt,
  partner_prompt: prompts.partner_prompt,
});
console.log(`viewer ${viewer.userId} ready`);

const viewerProfile = viewer.persona.self_profile;
check(viewerProfile.gender === 'female', `viewer gender parsed as ${viewerProfile.gender}`);
check(Number(viewerProfile.age) === 28, `viewer age parsed as ${viewerProfile.age}`);
const viewerGenderCriterion = (viewer.persona.partner_preferences.criteria || [])
  .find((criterion) => criterion.attribute === 'gender');
check(
  viewerGenderCriterion?.value === 'male' && viewerGenderCriterion?.kind === 'hard',
  'viewer gender criterion was not parsed as a hard male requirement'
);

// Deliberately incompatible candidates; each one should be filtered out.
const traps = [];
traps.push(
  trapPersona('wrong_gender', 1, {
    self:
      'My name is TrapFemale, age 30, female, living in Thailand. I work as designer. ' +
      `I studied at Chulalongkorn University. I enjoy ${list(INTERESTS)}. I am a non-smoker. MBTI INFP.`,
    partner:
      'I would like a partner. The gender must be male. They must be aged 22 to 38. ' +
      `They must live in Thailand. I like ${list(INTERESTS)}. No smoking.`,
  })
);
traps.push(
  trapPersona('wrong_age', 2, {
    self:
      'My name is TrapOld, age 48, male, living in Thailand. I work as designer. ' +
      `I studied at Chulalongkorn University. I enjoy ${list(INTERESTS)}. I am a non-smoker. MBTI INFP.`,
    partner:
      'I would like a partner. The gender must be female. They must be aged 40 to 56. ' +
      `They must live in Thailand. I like ${list(INTERESTS)}. No smoking.`,
  })
);
traps.push(
  trapPersona('wrong_country', 3, {
    self:
      'My name is TrapJapan, age 30, male, living in Japan. I work as designer. ' +
      `I studied at Chulalongkorn University. I enjoy ${list(INTERESTS)}. I am a non-smoker. MBTI INFP.`,
    partner:
      'I would like a partner. The gender must be female. They must be aged 22 to 38. ' +
      `They must live in Japan. I like ${list(INTERESTS)}. No smoking.`,
  })
);
traps.push(
  trapPersona('smoker', 4, {
    self:
      'My name is TrapSmoker, age 30, male, living in Thailand. I work as designer. ' +
      `I studied at Chulalongkorn University. I enjoy ${list(INTERESTS)}. I am a smoker. MBTI INFP.`,
    partner:
      'I would like a partner. The gender must be female. They must be aged 22 to 38. ' +
      `They must live in Thailand. I like ${list(INTERESTS)}. No smoking.`,
  })
);
traps.push(
  trapPersona('reverse_gender', 5, {
    self:
      'My name is TrapSameSex, age 30, male, living in Thailand. I work as designer. ' +
      `I studied at Chulalongkorn University. I enjoy ${list(INTERESTS)}. I am a non-smoker. MBTI INFP.`,
    partner:
      'I would like a partner. The gender must be male. They must be aged 22 to 38. ' +
      `They must live in Thailand. I like ${list(INTERESTS)}. No smoking.`,
  })
);

const trapIds = new Map();
for (const trap of traps) {
  const seeded = await createPersonaUser(API, trap);
  trapIds.set(seeded.userId, trap.kind);
}
console.log(`created ${trapIds.size} incompatible trap candidates`);

async function matchesFor(token) {
  const response = await request(API, '/v2/matches', undefined, token, 'POST');
  if (!response.ok) {
    throw new Error(`/v2/matches failed: ${response.data?.error || response.status}`);
  }
  return response.data;
}

const first = await matchesFor(viewer.token);
const primary = first.matches || [];
const also = first.also_like || [];
const resolved = [...primary, ...also];
const resolvedIds = resolved.map((item) => item.profile.id);

console.log(
  `pool_size=${first.pool_size} scored=${first.scored_candidates} ` +
    `primary=${primary.length} also_like=${also.length}`
);
check(first.pool_size > 0, 'retrieval pool is empty');
check(first.scored_candidates > 0, 'no candidate survived the hard filters');
check(primary.length > 0, 'no primary match met the 70% threshold');
check(resolved.length > 0, 'no candidates were returned');

const viewerAge = 28;
for (const item of resolved) {
  const candidate = byId.get(item.profile.id);
  if (!candidate) {
    check(false, `unknown candidate ${item.profile.id} (${item.profile.display_name})`);
    continue;
  }
  const expected = candidate.expected;
  const label = `${candidate.display_name} ${item.match_percent}%`;
  check(expected.gender === 'male', `${label} leaked a non-male candidate`);
  check(expected.age >= 24 && expected.age <= 38, `${label} leaked age ${expected.age}`);
  check(expected.country === 'Thailand', `${label} leaked country ${expected.country}`);
  check(expected.smoker === false, `${label} leaked a smoker`);
  // Reciprocal direction: the candidate must also accept this viewer.
  check(expected.partner_gender === 'female', `${label} does not accept female viewers`);
  check(expected.partner_country === 'Thailand', `${label} does not accept viewers in Thailand`);
  check(
    viewerAge >= expected.partner_min_age && viewerAge <= expected.partner_max_age,
    `${label} does not accept age ${viewerAge}`
  );
  check(item.match_percent >= 40, `${label} is below the also-like threshold`);
}

for (const [trapId, kind] of trapIds) {
  check(!resolvedIds.includes(trapId), `trap "${kind}" was not filtered out`);
}

const heroId = hero?.user_id;
check(
  resolvedIds.includes(heroId),
  `hero ${hero?.display_name || heroId} was not matched to the viewer`
);
const heroMatch = resolved.find((item) => item.profile.id === heroId);
if (heroMatch) {
  check(heroMatch.match_percent >= 70, `hero scored ${heroMatch.match_percent}% (<70%)`);
}

// Blocking must remove the candidate from subsequent results.
const blockTarget = resolvedIds.find((id) => id !== viewer.userId);
check(Boolean(blockTarget), 'no candidate available for the block test');
if (blockTarget) {
  const blocked = await request(API, '/v1/blocks', { user_id: blockTarget }, viewer.token);
  check(blocked.ok, `blocking ${blockTarget} failed: ${blocked.data?.error || blocked.status}`);
  const after = await matchesFor(viewer.token);
  const afterIds = [...(after.matches || []), ...(after.also_like || [])].map(
    (item) => item.profile.id
  );
  check(!afterIds.includes(blockTarget), `blocked candidate ${blockTarget} is still returned`);
  check(afterIds.length > 0, 'blocking removed every candidate');
}

if (failures.length) {
  console.error(`\nFAILED: ${failures.length} assertion(s)`);
  for (const failure of failures) console.error(`  - ${failure}`);
  process.exit(1);
}

console.log('\nPASS');
console.log(`  hero ${hero.display_name} matched at ${heroMatch?.match_percent}%`);
console.log(`  hard filters: gender/age/country/non-smoking hold for all ${resolved.length} results`);
console.log(`  reciprocal constraints hold for all results`);
console.log(`  ${trapIds.size} incompatible traps excluded`);
console.log(`  block filtering verified`);
