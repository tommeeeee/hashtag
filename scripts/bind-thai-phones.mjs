#!/usr/bin/env node
/**
 * scripts/bind-thai-phones.mjs
 *
 * Links the 200 thai200 phone numbers to their seeded accounts so mobile phone
 * OTP login resolves to the seeded persona (instead of creating a new empty
 * user). Uses /v1/auth/bind-phones with {phone, email}; the backend resolves the
 * email to the seeded UUID and writes phone_account[phone] = UUID.
 *
 * Required env: ADMIN_API_KEY (admin endpoint), API_URL / ALLOW_PRODUCTION.
 */

import { readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const ADMIN_KEY = process.env.ADMIN_API_KEY || '';
const DATA_DIR = process.env.DATA_DIR || 'data/thai200';
const USERS_PATH = resolve(process.cwd(), DATA_DIR, 'users.json');

async function main() {
  if (!ADMIN_KEY) { console.error('ADMIN_API_KEY is required to bind phones.'); process.exit(1); }
  const users = JSON.parse(await readFile(USERS_PATH, 'utf8'));
  console.log(`Binding ${users.length} phones (per-phone, conflict-tolerant) -> ${API_BASE}`);

  let bound = 0;
  const conflicts = [];
  const errors = [];
  for (const u of users) {
    const res = await fetch(`${API_BASE}/v1/auth/bind-phones`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'x-admin-key': ADMIN_KEY },
      body: JSON.stringify({ items: [{ phone: u.phone, email: u.email, display_name: u.display_name }] }),
    });
    const data = await res.json().catch(() => ({}));
    if (res.ok) { bound += data.bound || 1; }
    else if (/Identity conflict/i.test(JSON.stringify(data))) { conflicts.push({ id: u.id, phone: u.phone, email: u.email }); }
    else { errors.push({ id: u.id, status: res.status, err: JSON.stringify(data).slice(0, 120) }); }
  }
  console.log(`\nBound: ${bound}/${users.length}`);
  console.log(`Conflicts (phone held by stray user): ${conflicts.length}`);
  if (conflicts.length) console.log(conflicts.map((c) => `${c.id} ${c.phone}`).join('\n'));
  if (errors.length) { console.log(`Other errors: ${errors.length}`); console.log(JSON.stringify(errors.slice(0, 10), null, 2)); }
  await writeFile(resolve(process.cwd(), DATA_DIR, 'phone-conflicts.json'), JSON.stringify({ bound, conflicts, errors }, null, 2) + '\n');
}

main().catch((e) => { console.error('Fatal:', e); process.exit(1); });