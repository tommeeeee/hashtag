#!/usr/bin/env node
/** Synthetic adult fixtures only. Never use these publicly documented credentials in production. */
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

// Committed dataset (flat shape) adapted to the nested { email, password, profile } shape buildUsers expects.
const rawUsers = JSON.parse(
  await readFile(new URL('../data/mock_users_200.json', import.meta.url), 'utf8')
);
const personas = rawUsers.map((u) =>
  u.profile
    ? u
    : {
        email: u.email,
        password: u.password,
        profile: {
          display_name: u.display_name,
          gender: u.gender,
          birth_date: u.birth_date,
          country: u.country,
          education: u.education,
          occupation: u.occupation,
          hobbies: u.hobbies || [],
          preferences: u.preferences,
          status: u.status,
        },
      }
);

/** Generate deterministic 1536-dimensional mock embedding vector for testing */
export function generateTestVector(seed, dimensions = 1536) {
  let hash = 0;
  for (let i = 0; i < seed.length; i++) {
    hash = (hash << 5) - hash + seed.charCodeAt(i);
    hash |= 0;
  }
  const vec = new Float32Array(dimensions);
  let norm = 0;
  for (let i = 0; i < dimensions; i++) {
    const v = Math.sin(hash + i * 0.1);
    vec[i] = v;
    norm += v * v;
  }
  const mag = Math.sqrt(norm) || 1;
  return Array.from(vec, (v) => Number((v / mag).toFixed(6)));
}

/** Build 4 multi-aspect RAG chunks per user for Hybrid RAG & Embedding evaluation */
export function buildRagChunks(userId, profile, criteria) {
  const birthYear = Number((profile.birth_date || '1995-01-01').slice(0, 4)) || 1995;
  const age = Math.max(18, 2026 - birthYear);
  const genderLabel = profile.gender === 'female' ? 'Female' : profile.gender === 'male' ? 'Male' : 'NonBinary';
  const tags = (criteria.tags || profile.hobbies || []).map((t) => (t.startsWith('#') ? t.toLowerCase() : `#${t.toLowerCase()}`));
  const tagSuffix = tags.length ? ` | Tags: ${tags.join(' ')}` : '';

  const lifestyleRaw = `${profile.occupation} enjoying ${(profile.hobbies || []).join(', ')} in ${profile.country}`;
  const personalityRaw = `${profile.status}, ${profile.education}. Values authenticity and ${criteria.intent || 'meaningful'} connection`;
  const partnerRaw = `${profile.preferences} Seeking ${(criteria.tags || []).join(', ')}; exclusions: ${(criteria.exclusions || []).join(', ') || 'none'}`;
  const personaRaw = `Persona tags: ${tags.join(' ')}. Bio summary: ${personalityRaw} with hobbies in ${lifestyleRaw} seeking ${partnerRaw}`;

  return [
    {
      chunk_id: `${userId}_lifestyle`,
      user_id: userId,
      aspect: 'lifestyle_hobbies',
      contextual_text: `[Aspect: Lifestyle & Hobbies | Profile: ${profile.display_name}, Age: ${age}, Gender: ${genderLabel}, Location: ${profile.country}] Content: ${lifestyleRaw}${tagSuffix}`,
      raw_text: lifestyleRaw,
      hashtags: tags,
    },
    {
      chunk_id: `${userId}_personality`,
      user_id: userId,
      aspect: 'personality_values',
      contextual_text: `[Aspect: Personality & Values | Profile: ${profile.display_name}, Age: ${age}, Gender: ${genderLabel}, Location: ${profile.country}] Content: ${personalityRaw}${tagSuffix}`,
      raw_text: personalityRaw,
      hashtags: tags,
    },
    {
      chunk_id: `${userId}_criteria`,
      user_id: userId,
      aspect: 'ideal_partner_criteria',
      contextual_text: `[Aspect: Ideal Partner Criteria | Profile: ${profile.display_name}, Age: ${age}, Gender: ${genderLabel}, Location: ${profile.country}] Content: ${partnerRaw}${tagSuffix}`,
      raw_text: partnerRaw,
      hashtags: tags,
    },
    {
      chunk_id: `${userId}_persona`,
      user_id: userId,
      aspect: 'synthesized_persona_tags',
      contextual_text: `[Aspect: Synthesized Persona Tags | Profile: ${profile.display_name}, Age: ${age}, Gender: ${genderLabel}, Location: ${profile.country}] Content: ${personaRaw}${tagSuffix}`,
      raw_text: personaRaw,
      hashtags: tags,
    },
  ];
}

/** Stable fixture values; supports 1..1000 users ready for local embedding & multi-agent testing. */
export function buildUsers(count = 1000) {
  if (!Number.isInteger(count) || count < 1 || count > 1000) {
    throw new Error('SEED_COUNT must be an integer between 1 and 1000');
  }

  const sampleCriteria = [
    { tags: ['hiking', 'coffee', 'art'], exclusions: ['smoking', 'nightlife'], intent: 'serious', mutual_constraints: ['non-smoker'] },
    { tags: ['coffee', 'hiking', 'cooking'], exclusions: ['smoking'], intent: 'dating', mutual_constraints: ['active'] },
    { tags: ['photography', 'travel', 'cycling'], exclusions: ['smoking'], intent: 'serious', mutual_constraints: ['outdoors'] },
    { tags: ['reading', 'gardening', 'cooking'], exclusions: ['smoking', 'party'], intent: 'serious', mutual_constraints: ['mindfulness'] },
    { tags: ['science', 'hiking', 'music'], exclusions: ['smoking'], intent: 'friendship', mutual_constraints: [] },
    { tags: ['art', 'tea', 'reading'], exclusions: ['smoking', 'drinking'], intent: 'dating', mutual_constraints: ['creative'] },
    { tags: ['cooking', 'travel', 'wine'], exclusions: ['smoking'], intent: 'dating', mutual_constraints: ['foodie'] },
    { tags: ['running', 'coffee', 'technology'], exclusions: ['smoking'], intent: 'serious', mutual_constraints: ['active'] },
    { tags: ['diving', 'nature', 'photography'], exclusions: ['smoking'], intent: 'dating', mutual_constraints: ['nature'] },
    { tags: ['music', 'reading', 'cooking'], exclusions: ['smoking'], intent: 'serious', mutual_constraints: [] },
    { tags: ['yoga', 'hiking', 'travel'], exclusions: ['smoking', 'drinking'], intent: 'serious', mutual_constraints: ['wellness'] },
    { tags: ['gardening', 'running', 'movies'], exclusions: ['smoking'], intent: 'dating', mutual_constraints: ['active'] },
  ];

  const extraHobbiesPool = [
    ['hiking', 'coffee', 'art'],
    ['coffee', 'hiking', 'cooking'],
    ['photography', 'travel', 'cycling'],
    ['reading', 'cooking', 'music'],
    ['running', 'coffee', 'fitness'],
    ['yoga', 'hiking', 'travel'],
    ['music', 'art', 'coffee'],
    ['diving', 'nature', 'photography'],
    ['tech', 'gaming', 'coffee'],
    ['books', 'yoga', 'tea'],
    ['cycling', 'fitness', 'running'],
    ['cooking', 'travel', 'photography'],
  ];

  return Array.from({ length: count }, (_, index) => {
    const source = personas[index % personas.length];
    const generation = Math.floor(index / personas.length);
    const profile = structuredClone(source.profile);
    if (generation > 0) {
      profile.display_name = `${source.profile.display_name} ${generation + 1}`;
    }

    // Vary birth year between 1984 and 2003 (ages 23..42 in 2026) while keeping base personas exact on generation 0
    if (generation > 0) {
      const year = 1984 + (index % 20);
      const month = String((index % 12) + 1).padStart(2, '0');
      const day = String((index % 28) + 1).padStart(2, '0');
      profile.birth_date = `${year}-${month}-${day}`;
      profile.hobbies = extraHobbiesPool[index % extraHobbiesPool.length];
    }

    const baseEmailParts = source.email.split('@');
    const email = generation === 0
      ? source.email
      : `${baseEmailParts[0]}.${generation + 1}@${baseEmailParts[1]}`;
    const password = source.password || 'HastagDemo!2026';
    const phone = `+1${String(index + 1).padStart(10, '0')}`;
    const criteria = sampleCriteria[index % sampleCriteria.length];

    profile.tags = criteria.tags;
    profile.exclusions = criteria.exclusions;
    profile.intent = criteria.intent;
    profile.mutual_constraints = criteria.mutual_constraints;

    const embeddingSource = `${profile.education} ${profile.gender} ${profile.occupation} ${profile.hobbies.join(' ')} ${profile.preferences} ${profile.country}`;
    const vector = generateTestVector(embeddingSource);
    const rag_chunks = buildRagChunks(`user_${index + 1}`, profile, criteria);

    return {
      index: index + 1,
      phone,
      email,
      password,
      profile,
      criteria,
      embedding_source: embeddingSource,
      vector,
      rag_chunks,
    };
  });
}

async function request(base, path, body, token, method = 'POST') {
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

async function seedSingleUser(base, user) {
  let token = '';
  let userId = '';

  // 1. Request OTP (or fallback to email login if phone is in 60s cooldown from a recent run)
  let reqRes = await request(base, '/v1/auth/otp/request', { phone: user.phone });
  if (!reqRes.ok && reqRes.status === 404) {
    reqRes = await request(base, '/v1/auth/otp/request', { phone: user.phone });
  }

  if (reqRes.ok) {
    const challengeId = reqRes.data.challenge_id;
    const demoCode = reqRes.data.demo_code || reqRes.data.code || '123456';

    // 2. Verify OTP
    const verifyBody = {
      phone: user.phone,
      code: demoCode,
      ...(challengeId ? { challenge_id: challengeId } : {}),
    };
    let verifyRes = await request(base, '/v1/auth/otp/verify', verifyBody);
    if (!verifyRes.ok && verifyRes.status === 404) {
      verifyRes = await request(base, '/v1/auth/otp/verify', verifyBody);
    }
    if (!verifyRes.ok) {
      throw new Error(`Cannot verify OTP for ${user.phone}: ${verifyRes.data?.error || verifyRes.status}`);
    }
    token = verifyRes.data.token;
    userId = verifyRes.data.user_id || verifyRes.data.user?.id;

    // 3. Link email & password to the exact same user_id so both Phone+OTP and Email+Password work
    const regRes = await request(
      base,
      '/v1/auth/register',
      { email: user.email, password: user.password },
      token,
      'POST'
    );
    if (!regRes.ok && regRes.status !== 409) {
      throw new Error(`Cannot link email ${user.email}: ${regRes.data?.error || regRes.status}`);
    }
  } else if (reqRes.status === 409 || reqRes.status === 403) {
    // Phone is in OTP cooldown; authenticate via linked email + password
    const loginRes = await request(base, '/v1/auth/login', {
      email: user.email,
      password: user.password,
    });
    if (!loginRes.ok) {
      throw new Error(`Cannot request OTP or login for ${user.phone} (${user.email}): ${loginRes.data?.error || reqRes.data?.error}`);
    }
    token = loginRes.data.token;
    userId = loginRes.data.user_id || loginRes.data.user?.id;
  } else {
    throw new Error(`Cannot request OTP for ${user.phone}: ${reqRes.data?.error || reqRes.status}`);
  }

  if (!token || !userId) {
    throw new Error(`Missing auth token or user_id for ${user.phone}`);
  }

  // 4. Save profile & index 1536-dim embedding on the backend
  let saved = await request(base, '/v1/profile', user.profile, token, 'PUT');
  if (!saved.ok && saved.status === 404) {
    saved = await request(base, '/v1/profile', user.profile, token, 'PUT');
  }
  if (!saved.ok) {
    throw new Error(`Cannot save profile for ${user.phone}: ${saved.data?.error || saved.status}`);
  }

  return {
    index: user.index,
    user_id: userId,
    phone: user.phone,
    email: user.email,
    password: user.password,
    token,
    display_name: saved.data.display_name || user.profile.display_name,
    gender: user.profile.gender,
    country: user.profile.country,
    birth_date: user.profile.birth_date,
    occupation: user.profile.occupation,
    education: user.profile.education,
    hobbies: user.profile.hobbies,
    preferences: user.profile.preferences,
    tags: user.criteria.tags,
    exclusions: user.criteria.exclusions,
    intent: user.criteria.intent,
    mutual_constraints: user.criteria.mutual_constraints,
    embedding_dimensions: user.vector.length,
    rag_chunks: buildRagChunks(userId, user.profile, user.criteria),
  };
}

export async function seedUsers({
  baseUrl = 'http://127.0.0.1:8080',
  count = 1000,
  concurrency = 25,
  manifestPath = new URL('../fixtures/test-users-1000.json', import.meta.url),
} = {}) {
  const base = baseUrl.replace(/\/$/, '');
  const allUsers = buildUsers(count);
  const results = new Array(allUsers.length);

  for (let offset = 0; offset < allUsers.length; offset += concurrency) {
    const batch = allUsers.slice(offset, offset + concurrency);
    const settled = await Promise.all(
      batch.map((u) => seedSingleUser(base, u))
    );
    for (let i = 0; i < settled.length; i++) {
      results[offset + i] = settled[i];
    }
  }

  if (manifestPath) {
    await mkdir(new URL('.', manifestPath), { recursive: true });
    await writeFile(
      manifestPath,
      JSON.stringify(
        {
          synthetic: true,
          generated_at: new Date().toISOString(),
          base_url: base,
          count: results.length,
          users: results,
        },
        null,
        2
      ),
      'utf8'
    );
  }

  return results;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const count = Number(process.env.SEED_COUNT || '1000');
    if (process.argv.includes('--generate-only')) {
      console.log(JSON.stringify(buildUsers(count), null, 2));
    } else {
      const users = await seedUsers({
        baseUrl: process.env.BASE_URL || 'http://127.0.0.1:8080',
        count,
      });
      console.log(
        JSON.stringify(
          {
            synthetic: true,
            count: users.length,
            manifest: 'fixtures/test-users-1000.json',
            sample_users: users.slice(0, 5).map(({ token, ...rest }) => ({
              ...rest,
              token_ready: Boolean(token),
            })),
          },
          null,
          2
        )
      );
    }
  } catch (error) {
    console.error(`Seed failed: ${error.message}`);
    process.exitCode = 1;
  }
}
