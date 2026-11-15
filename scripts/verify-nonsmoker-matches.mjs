#!/usr/bin/env node
/**
 * scripts/verify-nonsmoker-matches.mjs
 *
 * Measures whether the hard "smoking = never" seekers (m010/f001) now get a real
 * opposite-gender, non-smoking match pool after adding the non-smoker-100 cohort,
 * and sanity-checks that a few new users themselves search correctly.
 *
 * For each viewer: login (email) -> POST /v2/matches -> inspect every returned
 * card's profile.gender + smoking trait. Reports match counts, wrong-gender and
 * smoker leakage, and the hard_conflict exclusion count.
 *
 * Usage: API_URL=... ALLOW_PRODUCTION=true node scripts/verify-nonsmoker-matches.mjs
 */

import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const ROOT = process.cwd();

const th = JSON.parse(await readFile(resolve(ROOT, 'data/thai200/users.json'), 'utf8'));
const ns = JSON.parse(await readFile(resolve(ROOT, 'data/nonsmoker100/users.json'), 'utf8'));
const byId = new Map([...th, ...ns].map((u) => [u.id, u]));

const VIEWERS = process.env.VIEWERS ? process.env.VIEWERS.split(',') : ['m010', 'f001', 'm001', 'f030', 'm101', 'f101'];

async function api(path, method = 'GET', body, token) {
  const headers = { 'content-type': 'application/json' };
  if (token) headers.authorization = `Bearer ${token}`;
  const res = await fetch(`${API_BASE}${path}`, { method, headers, body: body ? JSON.stringify(body) : undefined });
  const data = await res.json().catch(() => ({}));
  return { ok: res.ok, status: res.status, data };
}

const smokingOf = (profile) => {
  const t = (profile?.traits || []).find((s) => /^smoking:/i.test(s));
  return t ? t.split(':').slice(1).join(':').trim() : null;
};

async function checkViewer(id) {
  const u = byId.get(id);
  if (!u) return { id, error: 'unknown id' };
  const lr = await api('/v1/auth/login', 'POST', { email: u.email, password: u.password });
  if (!lr.ok) return { id, error: `login ${lr.status}` };
  const token = lr.data.token;
  const persona = await api('/v2/persona', 'GET', undefined, token);
  if (!persona.ok || !persona.data?.persona) return { id, error: 'no persona yet' };
  const mr = await api('/v2/matches', 'POST', {}, token);
  if (!mr.ok) return { id, error: `matches ${mr.status} ${JSON.stringify(mr.data).slice(0, 120)}` };
  const d = mr.data;
  const cards = [...(d.matches || []), ...(d.also_like || [])];
  const wantGender = u.gender === 'male' ? 'female' : 'male';
  let wrongGender = 0;
  let smokers = 0;
  const sample = [];
  for (const c of cards) {
    const p = c.profile || {};
    const g = (p.gender || '').toLowerCase();
    const sm = smokingOf(p);
    if (g && g !== wantGender) wrongGender++;
    if (sm && sm !== 'never' && sm !== 'ไม่สูบ' && sm !== 'non-smoker') smokers++;
    if (sample.length < 5) sample.push(`${p.display_name || c.user_id} g=${g} smoke=${sm} ${c.match_percent}%`);
  }
  return {
    id, gender: u.gender, want: wantGender,
    primary: (d.matches || []).length, also: (d.also_like || []).length,
    pool: d.pool_size, hard_conflict: d.excluded_by_criteria?.hard_conflict,
    wrongGender, smokers, sample,
  };
}

const results = [];
for (const id of VIEWERS) {
  const r = await checkViewer(id);
  results.push(r);
  if (r.error) console.log(`${id}: ERROR ${r.error}`);
  else console.log(`${id} (${r.gender}->${r.want}): primary=${r.primary} also=${r.also} pool=${r.pool} hard_conflict=${r.hard_conflict} wrongGender=${r.wrongGender} smokers=${r.smokers}\n    ` + r.sample.join('\n    '));
}
const seekers = results.filter((r) => !r.error && (r.id === 'm010' || r.id === 'f001'));
const ok = seekers.every((r) => r.primary + r.also > 0 && r.wrongGender === 0 && r.smokers === 0);
console.log(`\nHard-non-smoking seekers get clean opposite-gender pool: ${ok ? 'YES' : 'NO'}`);