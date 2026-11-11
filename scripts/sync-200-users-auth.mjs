#!/usr/bin/env node
/**
 * scripts/sync-200-users-auth.mjs
 *
 * Ensures all 200 verified users from `data/mock_users_200.json` have their canonical
 * `users` row and `phone_account` record in Railway Postgres, repairing any orphaned
 * or diverged ghost accounts.
 */

import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const DATASET_PATH = resolve(process.cwd(), 'data/mock_users_200.json');

async function main() {
  console.log('================================================================');
  console.log('🔄 SYNCHRONIZING ALL 200 USERS AUTH & CANONICAL IDENTITIES');
  console.log(`Backend API: ${API_BASE}`);
  console.log('================================================================\n');

  const raw = await readFile(DATASET_PATH, 'utf8');
  const users = JSON.parse(raw);
  console.log(`Loaded ${users.length} mock users from ${DATASET_PATH}`);

  const items = users.map(u => ({
    phone: u.phone,
    user_id: u.user_id,
    display_name: u.display_name,
    email: u.email,
  }));

  const CHUNK_SIZE = 50;
  let totalBound = 0;
  for (let i = 0; i < items.length; i += CHUNK_SIZE) {
    const chunk = items.slice(i, i + CHUNK_SIZE);
    process.stdout.write(`Binding users [${i + 1}..${i + chunk.length}]... `);
    const headers = { 'Content-Type': 'application/json' };
    if (process.env.ADMIN_API_KEY) {
      headers['x-admin-key'] = process.env.ADMIN_API_KEY;
    }
    const res = await fetch(`${API_BASE}/v1/auth/bind-phones`, {
      method: 'POST',
      headers,
      body: JSON.stringify({ items: chunk }),
    });

    if (!res.ok) {
      const err = await res.text();
      console.error(`\n❌ Failed to bind batch: ${res.status} - ${err}`);
      process.exit(1);
    }

    const data = await res.json();
    totalBound += data.bound || 0;
    console.log(`✅ (${data.bound} bound)`);
  }

  console.log(`\n🎉 Total users bound / updated: ${totalBound}`);

  console.log('\n--- Verifying Hrithik G. (+66810000056) ---');
  const hrithikReq = await fetch(`${API_BASE}/v1/auth/otp/request`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ phone: '+66810000056' }),
  });
  console.log('OTP request status:', hrithikReq.status);

  const hrithikVerify = await fetch(`${API_BASE}/v1/auth/otp/verify`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ phone: '+66810000056', code: '123456' }),
  });
  const hrithikData = await hrithikVerify.json();
  console.log('Verified user:', hrithikData.user);

  const expectedHrithikId = '3965a2ae-de99-40c5-b5ba-d8e253552d83';
  if (hrithikData.user?.id === expectedHrithikId) {
    console.log('✅ Hrithik G. resolved to CANONICAL UUID:', expectedHrithikId);
  } else {
    console.error(`❌ Mismatch! Got ${hrithikData.user?.id}, expected ${expectedHrithikId}`);
  }

  // Check persona
  const personaRes = await fetch(`${API_BASE}/v2/persona`, {
    headers: { Authorization: `Bearer ${hrithikData.token}` },
  });
  console.log('/v2/persona status:', personaRes.status);
  if (personaRes.ok) {
    const pData = await personaRes.json();
    console.log('✅ Persona loaded:', pData.persona?.self_profile?.display_name || pData.identity?.first_name);
  } else {
    console.error('❌ Persona load failed:', await personaRes.text());
  }

  // Check notifications
  const notifRes = await fetch(`${API_BASE}/v1/notifications`, {
    headers: { Authorization: `Bearer ${hrithikData.token}` },
  });
  console.log('/v1/notifications status:', notifRes.status);
  if (notifRes.ok) {
    const nData = await notifRes.json();
    console.log('✅ Notifications count:', nData.notifications?.length, nData.notifications);
  }

  console.log('\n--- Verifying Charlie R. (+66810000001) ---');
  const charlieVerify = await fetch(`${API_BASE}/v1/auth/otp/verify`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ phone: '+66810000001', code: '123456' }),
  });
  const charlieData = await charlieVerify.json();
  console.log('Verified user:', charlieData.user);
  const expectedCharlieId = 'cadf7f50-d096-4aa7-8306-f544a5877ff3';
  if (charlieData.user?.id === expectedCharlieId) {
    console.log('✅ Charlie R. resolved to CANONICAL UUID:', expectedCharlieId);
  } else {
    console.error(`❌ Mismatch! Got ${charlieData.user?.id}, expected ${expectedCharlieId}`);
  }
}

main().catch(err => {
  console.error('Fatal error:', err);
  process.exit(1);
});

