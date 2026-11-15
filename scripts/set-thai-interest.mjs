#!/usr/bin/env node
/**
 * scripts/set-thai-interest.mjs
 *
 * Backfills users.interested_in for the 200 thai200 seeded users so matching
 * gates candidates by gender. Default: opposite-gender (male -> female,
 * female -> male). Uses the admin /v1/auth/set-interest endpoint with the
 * seeded user_id directly.
 *
 * Required env: ADMIN_API_KEY, API_URL / ALLOW_PRODUCTION.
 */

import { readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const ADMIN_KEY = process.env.ADMIN_API_KEY || '';
const DATA_DIR = process.env.DATA_DIR || 'data/thai200';
const RESULTS_PATH = resolve(process.cwd(), DATA_DIR, 'seed-results.json');
const CHUNK = 50;

const opposite = (g) => (g === 'male' ? 'female' : g === 'female' ? 'male' : 'both');

async function post(items) {
  const res = await fetch(`${API_BASE}/v1/auth/set-interest`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'x-admin-key': ADMIN_KEY },
    body: JSON.stringify({ items }),
  });
  const data = await res.json().catch(() => ({}));
  return { ok: res.ok, status: res.status, data };
}

async function main() {
  if (!ADMIN_KEY) { console.error('ADMIN_API_KEY is required to set interest.'); process.exit(1); }
  const results = JSON.parse(await readFile(RESULTS_PATH, 'utf8'));
  const items = results
    .filter((r) => r.user_id && r.gender)
    .map((r) => ({ user_id: r.user_id, interested_in: opposite(r.gender) }));
  console.log(`Setting interested_in (opposite-gender) for ${items.length} users -> ${API_BASE}`);

  let updated = 0;
  let skipped = 0;
  const errors = [];
  for (let i = 0; i < items.length; i += CHUNK) {
    const chunk = items.slice(i, i + CHUNK);
    const r = await post(chunk);
    if (r.ok) { updated += r.data.updated || 0; skipped += r.data.skipped || 0; }
    else { errors.push({ chunk: i, status: r.status, err: JSON.stringify(r.data).slice(0, 160) }); }
    console.log(`chunk ${i / CHUNK + 1}: updated=${r.data.updated ?? '?'} skipped=${r.data.skipped ?? '?'} ok=${r.ok}`);
  }
  console.log(`\nTotal updated: ${updated}/${items.length}, skipped: ${skipped}, errors: ${errors.length}`);
  if (errors.length) console.log(JSON.stringify(errors, null, 2));
  await writeFile(resolve(process.cwd(), DATA_DIR, 'interest-results.json'), JSON.stringify({ updated, skipped, errors }, null, 2) + '\n');
}

main().catch((e) => { console.error('Fatal:', e); process.exit(1); });