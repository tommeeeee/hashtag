#!/usr/bin/env node
/**
 * Synthetic adult persona seeding through the real two-prompt pipeline.
 *
 * Each generated user has a self narrative and an ideal-partner narrative. The script
 * authenticates, calls POST /v2/persona/extract and /v2/persona/confirm, then stores a
 * manifest with the expected attributes so matching/filtering can be verified later.
 *
 * Requires DEMO_MODE=true (deterministic extractor) and PostgreSQL for more than 500
 * candidates. Never use these fixtures in production.
 */
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const CLUSTERS = [
  ['coffee', 'cats', 'hiking', 'reading', 'cooking'],
  ['coffee', 'running', 'gym', 'sports', 'dogs'],
  ['wine', 'cooking', 'cats', 'reading', 'coffee'],
  ['beer', 'sports', 'dogs', 'hiking', 'running'],
  ['coffee', 'reading', 'cooking', 'dogs', 'hiking'],
  ['craft beer', 'wine', 'cats', 'cooking', 'reading'],
  ['gym', 'running', 'sports', 'coffee', 'dogs'],
  ['hiking', 'cats', 'reading', 'coffee', 'running'],
];

const OCCUPATIONS = [
  'designer',
  'software engineer',
  'teacher',
  'barista',
  'architect',
  'doctor',
  'marketer',
  'researcher',
  'chef',
  'photographer',
];

const UNIVERSITIES = [
  'Chiang Mai University',
  'Chulalongkorn University',
  'Kasetsart University',
  'Thammasat University',
  'Mahidol University',
];

const MBTI = [
  'INFP', 'ENFP', 'INFJ', 'ENFJ', 'INTJ', 'ENTJ', 'INTP', 'ENTP',
  'ISFP', 'ESFP', 'ISTP', 'ESTP', 'ISFJ', 'ESFJ', 'ISTJ', 'ESTJ',
];

const COUNTRIES = ['Thailand', 'Japan', 'Singapore', 'United States'];
const PASSWORD = 'HastagPersona!2026';

/** Stable persona generation: same index always yields the same prompts and expectations. */
export function buildPersonas(count = 1000) {
  if (!Number.isInteger(count) || count < 1 || count > 10000) {
    throw new Error('PERSONA_COUNT must be an integer between 1 and 10000');
  }

  return Array.from({ length: count }, (_, offset) => {
    const index = offset + 1;
    const hero = index === 1;
    const clusterIndex = offset % CLUSTERS.length;
    const interests = hero ? [...CLUSTERS[clusterIndex], 'running'] : [...CLUSTERS[clusterIndex]];
    const gender = index % 2 === 0 ? 'female' : 'male';
    // Include same-sex-seeking people so the pool is not exclusively heterosexual.
    const sameSex = index % 8 === 3 || index % 8 === 0;
    const targetGender = sameSex ? gender : gender === 'female' ? 'male' : 'female';
    const age = hero ? 30 : 18 + ((index * 7) % 38);
    const country = index % 10 === 0
      ? 'Japan'
      : index % 10 === 5
        ? 'Singapore'
        : index % 10 === 7
          ? 'United States'
          : 'Thailand';
    const smoker = index % 7 === 0;
    const displayName = `Hastag${String(index).padStart(4, '0')}`;
    const occupation = OCCUPATIONS[offset % OCCUPATIONS.length];
    const university = UNIVERSITIES[offset % UNIVERSITIES.length];
    const mbti = MBTI[offset % MBTI.length];
    const minAge = Math.max(18, age - 8);
    const maxAge = Math.min(60, age + 8);
    const list = (items) => items.length < 2
      ? items.join('')
      : `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;

    const selfPrompt = [
      `My name is ${displayName}, age ${age}, ${gender}, living in ${country}.`,
      `I work as ${occupation}.`,
      `I studied at ${university}.`,
      `I enjoy ${list(interests)}.`,
      `I am ${smoker ? 'a smoker' : 'a non-smoker'}.`,
      `MBTI ${mbti}.`,
    ].join(' ');

    const partnerPrompt = [
      'I would like a partner.',
      `The gender must be ${targetGender}.`,
      `They must be aged ${minAge} to ${maxAge}.`,
      `They must live in ${country}.`,
      `I like ${list(interests)}.`,
      'No smoking.',
    ].join(' ');

    return {
      index,
      hero,
      phone: `+6690${String(index).padStart(7, '0')}`,
      email: `persona${String(index).padStart(4, '0')}@example.test`,
      password: PASSWORD,
      display_name: displayName,
      self_prompt: selfPrompt,
      partner_prompt: partnerPrompt,
      expected: {
        gender,
        age,
        country,
        smoker,
        interests,
        partner_gender: targetGender,
        partner_min_age: minAge,
        partner_max_age: maxAge,
        partner_country: country,
        cluster: clusterIndex,
      },
    };
  });
}

export async function request(base, path, body, token, method = 'POST') {
  const response = await fetch(`${base}${path}`, {
    method,
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    ...(body !== undefined ? { body: JSON.stringify(body) } : {}),
    signal: AbortSignal.timeout(60_000),
  });
  let data;
  try {
    data = await response.json();
  } catch {
    throw new Error(`${method} ${path}: invalid JSON (${response.status})`);
  }
  return { status: response.status, ok: response.ok, data };
}

async function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function authenticate(base, persona) {
  for (let attempt = 0; attempt < 2; attempt += 1) {
    const challenge = await request(base, '/v1/auth/otp/request', { phone: persona.phone });
    if (challenge.ok && challenge.data.demo_code) {
      const verified = await request(base, '/v1/auth/otp/verify', {
        phone: persona.phone,
        code: challenge.data.demo_code,
      });
      if (!verified.ok) {
        throw new Error(`OTP verify failed: ${verified.data?.error || verified.status}`);
      }
      const token = verified.data.token;
      const userId = verified.data.user_id || verified.data.user?.id;
      const linked = await request(
        base,
        '/v1/auth/register',
        { email: persona.email, password: persona.password },
        token
      );
      if (!linked.ok && linked.status !== 409) {
        throw new Error(`Email link failed: ${linked.data?.error || linked.status}`);
      }
      return { token, userId };
    }

    // A previous attempt may still own the single-use cooldown; wait it out once.
    const login = await request(base, '/v1/auth/login', {
      email: persona.email,
      password: persona.password,
    });
    if (login.ok) {
      return { token: login.data.token, userId: login.data.user_id || login.data.user?.id };
    }
    if (attempt === 0 && challenge.status === 409) {
      await sleep(62_000);
      continue;
    }
    throw new Error(
      `auth unavailable (otp ${challenge.status}, login ${login.status}). ` +
        'Wait for the 60s OTP cooldown or reset the database.'
    );
  }
  throw new Error('auth unavailable after cooldown retry');
}

function assertExtraction(persona, extracted) {
  const problems = [];
  if (!persona.expected) return problems;
  const profile = extracted.self_profile || {};
  const prefs = extracted.partner_preferences || {};
  const criteria = prefs.criteria || [];

  if (profile.gender !== persona.expected.gender) {
    problems.push(`gender ${profile.gender} != ${persona.expected.gender}`);
  }
  if (Number(profile.age) !== persona.expected.age) {
    problems.push(`age ${profile.age} != ${persona.expected.age}`);
  }
  if (String(profile.country || '').toLowerCase() !== persona.expected.country.toLowerCase()) {
    problems.push(`country ${profile.country} != ${persona.expected.country}`);
  }
  const genderCriterion = criteria.find((c) => c.attribute === 'gender');
  if (genderCriterion?.value !== persona.expected.partner_gender || genderCriterion?.kind !== 'hard') {
    problems.push(
      `partner gender ${genderCriterion?.value}/${genderCriterion?.kind} != ` +
        `${persona.expected.partner_gender}/hard`
    );
  }
  const ageCriterion = criteria.find((c) => c.attribute === 'age');
  if (
    Number(ageCriterion?.min) !== persona.expected.partner_min_age ||
    Number(ageCriterion?.max) !== persona.expected.partner_max_age
  ) {
    problems.push(
      `partner age ${ageCriterion?.min}-${ageCriterion?.max} != ` +
        `${persona.expected.partner_min_age}-${persona.expected.partner_max_age}`
    );
  }
  return problems;
}

/** Create one authenticated user and publish both narratives. Used by the seeder and verifier. */
export async function createPersonaUser(base, persona) {
  const { token, userId } = await authenticate(base, persona);
  const draft = await request(
    base,
    '/v2/persona/extract',
    {
      self_prompt: persona.self_prompt,
      partner_prompt: persona.partner_prompt,
      adult_confirmed: true,
    },
    token
  );
  if (!draft.ok || !draft.data.draft_id) {
    throw new Error(`extract failed: ${draft.data?.error || draft.status}`);
  }

  const problems = assertExtraction(persona, draft.data.persona);
  const confirmed = await request(
    base,
    '/v2/persona/confirm',
    { draft_id: draft.data.draft_id },
    token
  );
  if (!confirmed.ok || confirmed.data.saved !== true) {
    throw new Error(`confirm failed: ${confirmed.data?.error || confirmed.status}`);
  }

  return { token, userId, persona: confirmed.data.persona, problems };
}

async function seedOne(base, persona) {
  const { userId, problems } = await createPersonaUser(base, persona);

  return {
    index: persona.index,
    hero: persona.hero,
    user_id: userId,
    phone: persona.phone,
    email: persona.email,
    password: persona.password,
    display_name: persona.display_name,
    self_prompt: persona.self_prompt,
    partner_prompt: persona.partner_prompt,
    expected: persona.expected,
    extraction_problems: problems,
  };
}

/**
 * Seed personas with bounded concurrency. Failures are retried twice, then reported
 * without aborting the rest of the batch.
 */
export async function seedPersonas({
  baseUrl = 'http://127.0.0.1:8080',
  count = 1000,
  concurrency = 8,
  manifestPath = new URL('../fixtures/personas-1000.json', import.meta.url),
  resume = false,
} = {}) {
  const base = baseUrl.replace(/\/$/, '');
  const personas = buildPersonas(count);

  let completed = new Map();
  if (resume) {
    try {
      const previous = JSON.parse(await readFile(manifestPath, 'utf8'));
      for (const entry of previous.users || []) completed.set(entry.index, entry);
    } catch {
      // No usable manifest; start fresh.
    }
  }

  const results = new Array(personas.length);
  const failures = [];
  let cursor = 0;
  let finished = 0;

  async function worker() {
    while (true) {
      const position = cursor++;
      if (position >= personas.length) return;
      const persona = personas[position];
      if (completed.has(persona.index) && completed.get(persona.index).confirmed) {
        results[position] = completed.get(persona.index);
        finished += 1;
        continue;
      }

      let lastError;
      for (let attempt = 1; attempt <= 3; attempt += 1) {
        try {
          const seeded = await seedOne(base, persona);
          results[position] = { ...seeded, confirmed: true };
          break;
        } catch (error) {
          lastError = error;
          await sleep(attempt * 500);
        }
      }

      if (!results[position]) {
        failures.push({ index: persona.index, phone: persona.phone, error: lastError?.message || 'unknown' });
      }
      finished += 1;
      if (finished % 50 === 0 || failures.length > 0) {
        console.log(`seeded ${finished}/${personas.length} (failures: ${failures.length})`);
      }
    }
  }

  const workers = Array.from({ length: Math.min(concurrency, personas.length) }, () => worker());
  await Promise.all(workers);

  const users = results.filter(Boolean);
  const extractionProblems = users.flatMap((u) =>
    (u.extraction_problems || []).map((problem) => ({ index: u.index, problem }))
  );

  const manifest = {
    synthetic: true,
    generated_at: new Date().toISOString(),
    base_url: base,
    count: users.length,
    requested_count: count,
    failures,
    extraction_problems: extractionProblems,
    users,
  };
  if (manifestPath) {
    await mkdir(new URL('.', manifestPath), { recursive: true });
    await writeFile(manifestPath, JSON.stringify(manifest, null, 2), 'utf8');
  }
  return manifest;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const count = Number(process.env.PERSONA_COUNT || process.env.SEED_PERSONAS || '1000');
  if (process.argv.includes('--generate-only')) {
    console.log(JSON.stringify(buildPersonas(count), null, 2));
  } else {
    const manifest = await seedPersonas({
      baseUrl: process.env.BASE_URL || process.env.API_URL || 'http://127.0.0.1:8080',
      count,
      concurrency: Number(process.env.PERSONA_CONCURRENCY || '8'),
      resume: process.argv.includes('--resume'),
    });
    console.log(
      `done: ${manifest.count}/${manifest.requested_count} personas, ` +
        `${manifest.failures.length} failures, ` +
        `${manifest.extraction_problems.length} extraction mismatches`
    );
    if (manifest.extraction_problems.length) {
      for (const item of manifest.extraction_problems.slice(0, 20)) {
        console.error(`  #${item.index}: ${item.problem}`);
      }
      process.exitCode = 2;
    }
    if (manifest.failures.length) {
      for (const item of manifest.failures.slice(0, 20)) {
        console.error(`  #${item.index} ${item.phone}: ${item.error}`);
      }
      process.exitCode = 1;
    }
  }
}
