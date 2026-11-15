#!/usr/bin/env node
/**
 * scripts/batch-seed-thai-200.mjs
 *
 * Fast batched seed for data/thai200. Two phases:
 *   1. Per user (concurrent): auth -> profile -> photo (FairFace ONNX) -> persona
 *      extract via the backend (real Gemini + semantic grounding, no hardcode).
 *      Extracted personas are cached to data/thai200/personas.json (resumable).
 *   2. Bulk publish: chunk the cached personas, generate ONE batched Gemini
 *      embeddings call per chunk, then POST /v2/persona/batch-publish with the
 *      pre-computed vectors (the backend does zero Gemini work at publish time).
 *
 * Required env:
 *   ADMIN_API_KEY   admin key for /v2/persona/batch-publish (production secret)
 *   GEMINI_API_KEY  key for batched embeddings (same model the backend uses)
 *   API_URL / ALLOW_PRODUCTION  target (see lib/api-target.mjs)
 * Tunables: EXTRACT_CONCURRENCY (default 3), BATCH_SIZE (default 10), LIMIT.
 */

import { readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const ROOT = process.cwd();
const USERS_PATH = resolve(ROOT, 'data/thai200/users.json');
const PERSONAS_PATH = resolve(ROOT, 'data/thai200/personas.json');
const RESULTS_PATH = resolve(ROOT, 'data/thai200/seed-results.json');
const ADMIN_KEY = process.env.ADMIN_API_KEY || '';
const GEMINI_KEY = process.env.GEMINI_API_KEY || '';
const EXTRACT_CONCURRENCY = Number(process.env.EXTRACT_CONCURRENCY || 3);
const BATCH_SIZE = Number(process.env.BATCH_SIZE || 10);
const GEMINI_EMBED_URL = 'https://generativelanguage.googleapis.com/v1beta/openai/embeddings';
const TRANSIENT = /fetch failed|ECONNRESET|EPIPE|ETIMEDOUT|socket hang up|502|503/i;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function api(path, method = 'GET', body, token, extraHeaders) {
  const headers = { 'content-type': 'application/json', ...(extraHeaders || {}) };
  if (token) headers.authorization = `Bearer ${token}`;
  const res = await fetch(`${API_BASE}${path}`, {
    method, headers, body: body ? JSON.stringify(body) : undefined,
  });
  const data = await res.json().catch(() => ({}));
  return { ok: res.ok, status: res.status, data };
}

async function must(path, method, body, token) {
  const r = await api(path, method, body, token);
  if (!r.ok) throw new Error(`${method} ${path}: ${r.status} ${JSON.stringify(r.data).slice(0, 200)}`);
  return r.data;
}

async function withTransientRetry(fn, label, attempts = 4) {
  let lastErr;
  for (let i = 0; i < attempts; i++) {
    try { return await fn(); } catch (e) {
      lastErr = e;
      if (!TRANSIENT.test(e.message)) throw e;
      const wait = 800 * (i + 1) + Math.random() * 600;
      console.warn(`  [retry ${i + 1}/${attempts}] ${label}: ${e.message.slice(0, 80)} (wait ${Math.round(wait)}ms)`);
      await sleep(wait);
    }
  }
  throw lastErr;
}

async function authUser(u) {
  let r = await api('/v1/auth/register', 'POST', { email: u.email, password: u.password });
  if (!r.ok && (r.status === 409 || /exists/i.test(JSON.stringify(r.data)))) {
    r = await api('/v1/auth/login', 'POST', { email: u.email, password: u.password });
  }
  if (!r.ok) throw new Error(`auth ${u.email}: ${r.status} ${JSON.stringify(r.data).slice(0, 160)}`);
  return { token: r.data.token, userId: r.data.user_id || r.data.user?.id };
}

async function uploadPhoto(token, file) {
  const bytes = await readFile(resolve(ROOT, file));
  const intent = await must('/v1/profile/photos', 'POST', {
    files: [{ content_type: 'image/jpeg', bytes: bytes.length }],
  }, token);
  const up = intent.uploads?.[0];
  if (!up) throw new Error('no upload intent returned');
  const headers = { 'content-type': 'image/jpeg', ...(up.headers || {}) };
  if (up.url.includes('/v1/media-sandbox/')) headers.authorization = `Bearer ${token}`;
  const put = await fetch(up.url, { method: 'PUT', headers, body: bytes });
  if (!put.ok) throw new Error(`storage PUT ${put.status} ${(await put.text().catch(() => '')).slice(0, 160)}`);
  await must(`/v1/profile/photos/${up.asset_id}/finalize`, 'POST', undefined, token);
  return up.asset_id;
}

async function waitForVisual(token, assetId, tries = 60) {
  for (let i = 0; i < tries; i++) {
    const prof = await api('/v1/profile', 'GET', undefined, token);
    const analysis = prof.ok ? prof.data.visual_photo_analyses?.[assetId] : null;
    if (analysis) {
      const photos = await api('/v1/profile/photos', 'GET', undefined, token);
      return { visual: photos.ok ? photos.data.visual_profile : null, analysis };
    }
    await sleep(750);
  }
  throw new Error('ONNX analysis timed out');
}

// Extract a persona via the backend (real LLM + grounding). Quota/demand (502
// wrapping 429/503) and non-deterministic validation (400) are retryable.
async function extractPersona(token, u, alsoConfirm) {
  let lastErr;
  for (let attempt = 0; attempt < 8; attempt++) {
    try {
      const ex = await must('/v2/persona/extract', 'POST', {
        self_prompt: u.self_prompt, partner_prompt: u.partner_prompt, adult_confirmed: true,
      }, token);
      if (alsoConfirm) {
        await must('/v2/persona/confirm', 'POST', {
          draft_id: ex.draft_id, accept_personality_observations: true,
        }, token);
      }
      return ex;
    } catch (e) {
      lastErr = e;
      const quota = /429|quota|503|high demand|rate.?limit/i.test(e.message);
      if (!quota && !/502|locked|Cannot publish|\b400\b/i.test(e.message)) throw e;
      const wait = quota ? 18000 + Math.random() * 14000 : 400 * (attempt + 1) + Math.random() * 400;
      console.warn(`  [extract retry ${attempt + 1}/8] ${u.id}: ${e.message.slice(0, 70)} (wait ${Math.round(wait / 1000)}s)`);
      await sleep(wait);
    }
  }
  throw lastErr;
}

// Faithful JS replica of backend embedding_texts (usecases/persona.rs:686) so
// batched vectors are identical to what confirm would produce.
function getEmbeddingTexts(persona) {
  const profile = persona.self_profile || {};
  const prefs = persona.partner_preferences || {};
  const selfFacts = {
    age: profile.age, gender: profile.gender, country: profile.country,
    education: profile.education, occupation: profile.occupation, mbti: profile.mbti,
    traits: (profile.traits || []).map((t) => ({ attribute: t.attribute, value: t.value })),
    nodes: (profile.discovered_attributes || []).map((n) => ({
      dimension: n.dimension, label: n.label, value: n.value, ontology_path: n.ontology_path,
    })),
  };
  const wanted = (prefs.criteria || []).map((c) => ({
    attribute: c.attribute, value: c.value, min: c.min, max: c.max, kind: c.kind,
  }));
  const wantedNodes = (prefs.discovered_attributes || []).map((n) => ({
    dimension: n.dimension, label: n.label, value: n.value,
    filter_type: n.filter_type, ontology_path: n.ontology_path,
  }));
  const analysis = persona.analysis || {};
  const reviewed = analysis.observations_reviewed
    ? { summary: analysis.self_summary || '', observations: analysis.personality_observations || [] }
    : { summary: analysis.self_summary || '', observations: [] };
  const selfText = `Person's stated attributes: ${JSON.stringify(selfFacts)}. Reviewed summary and observations: ${JSON.stringify(reviewed)}`;
  const partnerText = `Desired partner criteria: ${JSON.stringify({ criteria: wanted, nodes: wantedNodes })}`;
  return [selfText, partnerText];
}

async function fetchGeminiEmbeddings(texts, attempt = 1) {
  try {
    const res = await fetch(GEMINI_EMBED_URL, {
      method: 'POST',
      headers: { Authorization: `Bearer ${GEMINI_KEY}`, 'Content-Type': 'application/json' },
      body: JSON.stringify({ model: 'gemini-embedding-001', input: texts, dimensions: 1536 }),
    });
    if (res.status === 429 && attempt <= 6) {
      const wait = 15000 + Math.random() * 10000;
      console.warn(`  [embed 429] wait ${Math.round(wait / 1000)}s (attempt ${attempt}/6)`);
      await sleep(wait);
      return fetchGeminiEmbeddings(texts, attempt + 1);
    }
    if (!res.ok) throw new Error(`Gemini embedding ${res.status}: ${(await res.text()).slice(0, 160)}`);
    const data = await res.json();
    return data.data.map((d) => d.embedding);
  } catch (err) {
    if (attempt <= 6 && /429|quota|503|fetch failed|ECONNRESET|ETIMEDOUT|socket/i.test(err.message)) {
      await sleep(15000 + Math.random() * 10000);
      return fetchGeminiEmbeddings(texts, attempt + 1);
    }
    throw err;
  }
}

async function loadCache() {
  try { return new Map(Object.entries(JSON.parse(await readFile(PERSONAS_PATH, 'utf8')))); }
  catch { return new Map(); }
}
async function saveCache(map) {
  await writeFile(PERSONAS_PATH, JSON.stringify(Object.fromEntries(map), null, 2) + '\n');
}

async function main() {
  if (!ADMIN_KEY) console.log('No ADMIN_API_KEY -> concurrent extract+confirm via public API (no batch-publish needed).\n');
  else if (!GEMINI_KEY) console.log('GEMINI_API_KEY not set locally -> backend will compute embeddings per item.\n');

  let users = JSON.parse(await readFile(USERS_PATH, 'utf8'));
  const limit = Number(process.env.LIMIT || 0);
  if (limit > 0) users = users.slice(0, limit);

  const cache = await loadCache();
  console.log(`Batch seed ${users.length} users -> ${API_BASE} (extract concurrency ${EXTRACT_CONCURRENCY}, publish batch ${BATCH_SIZE})`);
  console.log(`Cached personas: ${cache.size}\n`);

  // ---- Phase 1: profile + photo + extract (concurrent) ----
  const results = [];
  const toPublish = [];
  let cursor = 0, failures = 0, confirmed = 0, extracted = 0;
  const workers = Array.from({ length: EXTRACT_CONCURRENCY }, async () => {
    while (cursor < users.length) {
      const i = cursor++;
      const u = users[i];
      try {
        const rec = await withTransientRetry(async () => {
          const { token, userId } = await authUser(u);
          const profRes = await api('/v1/profile', 'GET', undefined, token);
          const profile = profRes.ok ? profRes.data : null;
          const existing = await api('/v1/profile/photos', 'GET', undefined, token);
          const assets = existing.ok ? (existing.data.assets || []) : [];
          const readyAsset = assets.find((a) => a.status === 'ready');
          const analyses = profile?.visual_photo_analyses || {};
          if (profile?.display_name !== u.display_name) {
            await must('/v1/profile', 'PUT', {
              display_name: u.display_name, status: u.status, education: u.education,
              birth_date: u.birth_date, gender: u.gender, occupation: u.occupation,
              hobbies: u.hobbies, preferences: u.preferences, country: u.country, birth_chart: '',
            }, token);
          }
          let visual, analysis;
          if (readyAsset && analyses[readyAsset.id]) {
            analysis = analyses[readyAsset.id]; visual = existing.data.visual_profile;
          } else {
            const assetId = await uploadPhoto(token, u.photo.file);
            ({ visual, analysis } = await waitForVisual(token, assetId));
          }
          const personaRes = await api('/v2/persona', 'GET', undefined, token);
          const alreadyConfirmed = personaRes.ok && !!personaRes.data?.persona;
          let personaOk = true, personaErr = '';
          if (alreadyConfirmed) {
            confirmed++;
          } else if (ADMIN_KEY) {
            try {
              let persona;
              if (cache.has(u.id) && cache.get(u.id).user_id === userId) {
                persona = cache.get(u.id).persona;
              } else {
                const ex = await extractPersona(token, u, false);
                persona = ex.persona;
                cache.set(u.id, { user_id: userId, self_prompt: u.self_prompt, partner_prompt: u.partner_prompt, persona });
                await saveCache(cache);
              }
              extracted++;
              toPublish.push({ user_id: userId, self_prompt: u.self_prompt, partner_prompt: u.partner_prompt, persona });
            } catch (e) { personaOk = false; personaErr = e.message; }
          } else {
            try {
              await extractPersona(token, u, true);
              extracted++;
            } catch (e) { personaOk = false; personaErr = e.message; }
          }
          const race = analysis?.primary_race || '?';
          const conf = analysis?.race_confidence?.toFixed(3) ?? '?';
          const arch = visual?.dominant_archetype || '?';
          const tag = alreadyConfirmed ? ' | confirmed' : (personaOk ? (ADMIN_KEY ? ' | extracted' : ' | confirmed') : ' | persona FAIL');
          console.log(`[${i + 1}/${users.length}] ${u.id} ${u.display_name} -> ${race} ${conf} | ${arch}${tag}`);
          return {
            id: u.id, user_id: userId, email: u.email, display_name: u.display_name,
            gender: u.gender, age: u.age, look: u.look,
            onnx_race: analysis?.primary_race ?? null, onnx_confidence: analysis?.race_confidence ?? null,
            visual_profile: visual, persona_ok: personaOk, persona_error: personaErr,
            persona_cached: alreadyConfirmed,
          };
        }, u.id);
        results.push(rec);
      } catch (e) {
        failures++;
        console.error(`[${i + 1}] ${u.id} FAILED: ${e.message}`);
        results.push({ id: u.id, email: u.email, look: u.look, error: e.message });
      }
    }
  });
  await Promise.all(workers);
  console.log(`\nPhase 1 done: ${confirmed} already confirmed, ${extracted} to publish, ${failures} failed.\n`);

  // ---- Phase 2: batched embeddings + bulk publish ----
  let published = 0;
  for (let i = 0; i < toPublish.length; i += BATCH_SIZE) {
    const chunk = toPublish.slice(i, i + BATCH_SIZE);
    const t0 = Date.now();
    let items;
    if (GEMINI_KEY) {
      const texts = [];
      for (const item of chunk) {
        const [s, p] = getEmbeddingTexts(item.persona);
        texts.push(s, p);
      }
      process.stdout.write(`Publishing [${i + 1}..${i + chunk.length}]/${toPublish.length}: ${texts.length} batched embeddings... `);
      const embeddings = await fetchGeminiEmbeddings(texts);
      items = chunk.map((item, idx) => ({
        user_id: item.user_id, self_prompt: item.self_prompt, partner_prompt: item.partner_prompt,
        persona: item.persona, self_embedding: embeddings[idx * 2], preference_embedding: embeddings[idx * 2 + 1],
      }));
    } else {
      process.stdout.write(`Publishing [${i + 1}..${i + chunk.length}]/${toPublish.length}: backend embeddings... `);
      items = chunk.map((item) => ({
        user_id: item.user_id, self_prompt: item.self_prompt, partner_prompt: item.partner_prompt, persona: item.persona,
      }));
    }
    const res = await api('/v2/persona/batch-publish', 'POST', items, undefined, { 'x-admin-key': ADMIN_KEY });
    if (!res.ok) throw new Error(`batch-publish ${res.status}: ${JSON.stringify(res.data).slice(0, 200)}`);
    published += res.data.published || chunk.length;
    console.log(`done (${Date.now() - t0}ms), published ${res.data.published}`);
    await sleep(1000);
  }

  results.sort((a, b) => a.id.localeCompare(b.id));
  await writeFile(RESULTS_PATH, JSON.stringify(results, null, 2) + '\n');
  console.log(`\nDone: ${published} personas batch-published, ${confirmed} already confirmed, ${failures} failed. Results -> ${RESULTS_PATH}`);
}

main().catch((e) => { console.error('Fatal:', e); process.exit(1); });