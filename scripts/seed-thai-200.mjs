#!/usr/bin/env node
/**
 * scripts/seed-thai-200.mjs
 *
 * Seeds the 200 Thai test users from data/thai200/users.json into the local
 * backend: email auth -> profile -> profile photo (triggers FairFace ONNX) ->
 * two-prompt persona extract+confirm. Idempotent/resumable: existing accounts
 * log in, users with a ready photo skip re-upload.
 *
 * Results (incl. the ONNX visual_profile per user) -> data/thai200/seed-results.json
 *
 * Usage: node scripts/seed-thai-200.mjs            (local 127.0.0.1:8080)
 *        API_URL=... node scripts/seed-thai-200.mjs
 */

import { readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const ROOT = process.cwd();
const DATA_DIR = process.env.DATA_DIR || 'data/thai200';
const USERS_PATH = resolve(ROOT, DATA_DIR, 'users.json');
const RESULTS_PATH = resolve(ROOT, DATA_DIR, 'seed-results.json');
const CONCURRENCY = Number(process.env.CONCURRENCY || 1);
// Pace Gemini calls: one user at a time with a steady gap so the extract/embed
// quota window is never exhausted. 429/503 still trigger a long backoff in seedPersona.
const SEED_DELAY_MS = Number(process.env.SEED_DELAY_MS || 5000);
const TRANSIENT = /fetch failed|ECONNRESET|EPIPE|ETIMEDOUT|socket hang up|502|503/i;

async function api(path, method = 'GET', body, token) {
  const headers = { 'content-type': 'application/json' };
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

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Transient client/network failures (R2 PUT or API fetch dropping the socket)
// are not the user's fault; retry the whole seedOne with backoff before giving up.
async function withTransientRetry(fn, label, attempts = 4) {
  let lastErr;
  for (let i = 0; i < attempts; i++) {
    try {
      return await fn();
    } catch (e) {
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
  // R2 presigned URLs authenticate via the query string; sending our bearer
  // Authorization header alongside that signature makes R2 reject the PUT (400).
  // Only the local sandbox endpoint needs the bearer token (mirrors mobile media.ts).
  if (up.url.includes('/v1/media-sandbox/')) headers.authorization = `Bearer ${token}`;
  const put = await fetch(up.url, { method: 'PUT', headers, body: bytes });
  if (!put.ok) throw new Error(`storage PUT ${put.status} ${(await put.text().catch(() => '')).slice(0, 160)}`);
  await must(`/v1/profile/photos/${up.asset_id}/finalize`, 'POST', undefined, token);
  return up.asset_id;
}

async function waitForVisual(token, assetId, tries = 60) {
  // The asset flips to "ready" before ONNX inference finishes; polling on ready
  // alone captures the heuristic fallback. Wait for the persisted per-photo
  // analysis (the real FairFace output) to appear on the profile record.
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

async function seedPersona(token, u) {
  let lastErr;
  for (let attempt = 0; attempt < 8; attempt++) {
    try {
      const ex = await must('/v2/persona/extract', 'POST', {
        self_prompt: u.self_prompt,
        partner_prompt: u.partner_prompt,
        adult_confirmed: true,
      }, token);
      await must('/v2/persona/confirm', 'POST', {
        draft_id: ex.draft_id,
        accept_personality_observations: true,
      }, token);
      return;
    } catch (e) {
      lastErr = e;
      // Three retryable classes: (1) Gemini quota/demand (502 wrapping HTTP 429
      // "exceeded your current quota" / 503 "high demand"), (2) write-lock
      // contention (502 "Cannot publish" / database is locked), (3) persona
      // evidence validation (400) — Gemini extraction is non-deterministic.
      const quota = /429|quota|503|high demand|rate.?limit/i.test(e.message);
      if (!quota && !/502|locked|Cannot publish|\b400\b/i.test(e.message)) throw e;
      // Quota windows are per-minute; a sub-second backoff just re-hits the same
      // exhausted quota. Wait long enough for the window to reset before retrying.
      const wait = quota
        ? 18000 + Math.random() * 14000
        : 400 * (attempt + 1) + Math.random() * 400;
      console.warn(`  [persona retry ${attempt + 1}/8] ${u.id}: ${e.message.slice(0, 70)} (wait ${Math.round(wait / 1000)}s)`);
      await sleep(wait);
    }
  }
  throw lastErr;
}

async function seedOne(u, idx, total) {
  const { token, userId } = await authUser(u);

  const profRes = await api('/v1/profile', 'GET', undefined, token);
  const profile = profRes.ok ? profRes.data : null;
  const existing = await api('/v1/profile/photos', 'GET', undefined, token);
  const assets = existing.ok ? (existing.data.assets || []) : [];
  const readyAsset = assets.find((a) => a.status === 'ready');
  const analyses = profile?.visual_photo_analyses || {};

  // profile_put is a full-record overwrite that drops visual_photo_analyses.
  // Only write the profile when it isn't already complete, otherwise a resume
  // would wipe the ONNX cache and the ready asset would never re-analyze.
  if (profile?.display_name !== u.display_name) {
    await must('/v1/profile', 'PUT', {
      display_name: u.display_name,
      status: u.status,
      education: u.education,
      birth_date: u.birth_date,
      gender: u.gender,
      occupation: u.occupation,
      hobbies: u.hobbies,
      preferences: u.preferences,
      country: u.country,
      birth_chart: '',
    }, token);
  }

  let visual;
  let analysis;
  if (readyAsset && analyses[readyAsset.id]) {
    analysis = analyses[readyAsset.id];
    visual = existing.data.visual_profile;
  } else {
    // No ready asset, or a ready asset whose analysis was wiped: upload a fresh
    // photo so the worker re-runs FairFace ONNX and persists the result.
    const assetId = await uploadPhoto(token, u.photo.file);
    ({ visual, analysis } = await waitForVisual(token, assetId));
  }

  let personaOk = true;
  let personaErr = '';
  // Resume-safe: a persona confirmed in a prior run needs no re-extraction.
  // Skipping it avoids spending Gemini quota again on users already done.
  const personaRes = await api('/v2/persona', 'GET', undefined, token);
  const alreadyConfirmed = personaRes.ok && !!personaRes.data?.persona;
  if (!alreadyConfirmed) {
    try { await seedPersona(token, u); } catch (e) { personaOk = false; personaErr = e.message; }
  }

  const result = {
    id: u.id, user_id: userId, email: u.email, display_name: u.display_name,
    gender: u.gender, age: u.age, look: u.look,
    onnx_race: analysis?.primary_race ?? null,
    onnx_confidence: analysis?.race_confidence ?? null,
    visual_profile: visual, persona_ok: personaOk, persona_error: personaErr,
    persona_cached: alreadyConfirmed,
  };
  const race = analysis?.primary_race || '?';
  const conf = analysis?.race_confidence?.toFixed(3) ?? '?';
  const arch = visual?.dominant_archetype || '?';
  const personaTag = alreadyConfirmed ? ' | persona cached' : (personaOk ? '' : ' | persona FAIL');
  console.log(`[${idx + 1}/${total}] ${u.id} ${u.display_name} (${u.look.label}) -> ${race} ${conf} | ${arch}${personaTag}`);
  return result;
}

async function main() {
  let users = JSON.parse(await readFile(USERS_PATH, 'utf8'));
  const limit = Number(process.env.LIMIT || 0);
  if (limit > 0) users = users.slice(0, limit);

  // Surgical recovery: re-run only the persona step for users whose previous
  // run failed (e.g. SQLite write-lock contention), at low concurrency.
  if (process.env.RETRY_FAILED) {
    const prev = JSON.parse(await readFile(RESULTS_PATH, 'utf8'));
    const failedIds = new Set(prev.filter((r) => r.persona_ok === false).map((r) => r.id));
    const targets = users.filter((u) => failedIds.has(u.id));
    const byId = new Map(prev.map((r) => [r.id, r]));
    console.log(`Retrying persona for ${targets.length} failed users -> ${API_BASE}\n`);
    let cursor = 0, fixed = 0, still = 0;
    const retryConcurrency = Number(process.env.RETRY_CONCURRENCY || 1);
    const workers = Array.from({ length: retryConcurrency }, async () => {
      while (cursor < targets.length) {
        const u = targets[cursor++];
        const rec = byId.get(u.id);
        try {
          const { token } = await authUser(u);
          await seedPersona(token, u);
          if (rec) { rec.persona_ok = true; rec.persona_error = ''; }
          fixed++;
          console.log(`[retry] ${u.id} ${u.display_name} persona OK`);
        } catch (e) {
          still++;
          if (rec) rec.persona_error = e.message;
          console.error(`[retry] ${u.id} still FAIL: ${e.message}`);
        }
      }
    });
    await Promise.all(workers);
    const merged = [...byId.values()].sort((a, b) => a.id.localeCompare(b.id));
    await writeFile(RESULTS_PATH, JSON.stringify(merged, null, 2) + '\n');
    console.log(`\nRetry done: ${fixed} fixed, ${still} still failing. Results -> ${RESULTS_PATH}`);
    return;
  }

  console.log(`Seeding ${users.length} Thai users -> ${API_BASE}\n`);
  const results = [];
  let cursor = 0;
  let failures = 0;
  const workers = Array.from({ length: CONCURRENCY }, async () => {
    while (cursor < users.length) {
      const i = cursor++;
      try {
        results.push(await withTransientRetry(() => seedOne(users[i], i, users.length), users[i].id));
      } catch (e) {
        failures++;
        console.error(`[${i + 1}] ${users[i].id} FAILED: ${e.message}`);
        results.push({ id: users[i].id, email: users[i].email, look: users[i].look, error: e.message });
      }
      if (SEED_DELAY_MS > 0 && cursor < users.length) await sleep(SEED_DELAY_MS);
    }
  });
  await Promise.all(workers);
  results.sort((a, b) => a.id.localeCompare(b.id));
  await writeFile(RESULTS_PATH, JSON.stringify(results, null, 2) + '\n');
  console.log(`\nDone: ${results.length - failures} ok, ${failures} failed. Results -> ${RESULTS_PATH}`);
}

main().catch((e) => { console.error('Fatal:', e); process.exit(1); });