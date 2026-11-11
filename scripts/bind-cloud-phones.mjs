#!/usr/bin/env node
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const ADMIN_API_KEY = process.env.ADMIN_API_KEY || '';
const DATASET_PATH = resolve(process.cwd(), 'data/mock_users_200.json');

async function main() {
  console.log('Reading 200 mock users...');
  const users = JSON.parse(await readFile(DATASET_PATH, 'utf8'));
  const items = users.map(u => ({ email: u.email, phone: u.phone }));

  console.log(`Sending ${items.length} phones to ${API_BASE}/v1/auth/bind-phones...`);
  const headers = { 'Content-Type': 'application/json' };
  if (ADMIN_API_KEY) {
    headers['x-admin-key'] = ADMIN_API_KEY;
  }
  const res = await fetch(`${API_BASE}/v1/auth/bind-phones`, {
    method: 'POST',
    headers,
    body: JSON.stringify({ items }),
  });

  const data = await res.json();
  console.log('Result:', res.status, data);
}

main().catch(err => {
  console.error('Error:', err);
  process.exit(1);
});

