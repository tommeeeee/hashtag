#!/usr/bin/env node
/**
 * scripts/sync-200-visual-profiles.mjs
 *
 * Synchronizes the exact FairFace YOLOv8 visual archetypes and Thai summaries
 * for all 200 mock users into the database (via PUT /v1/profile).
 */

import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const DATASET_PATH = resolve(process.cwd(), 'data/mock_users_200.json');

async function syncOne(user, idx, total) {
  const email = user.email;
  const password = user.password || 'SecurePassword123!';

  // 1. Login
  const loginRes = await fetch(`${API_BASE}/v1/auth/login`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ email, password }),
  });

  if (!loginRes.ok) {
    throw new Error(`Login failed for ${email} (${loginRes.status})`);
  }
  const auth = await loginRes.json();
  const token = auth.token;

  // 2. PUT Profile
  const putRes = await fetch(`${API_BASE}/v1/profile`, {
    method: 'PUT',
    headers: {
      'Content-Type': 'application/json',
      'Authorization': `Bearer ${token}`,
    },
    body: JSON.stringify({
      display_name: user.display_name,
      status: user.status || 'Available',
      education: user.education || '',
      birth_date: user.birth_date || '1998-01-01',
      gender: user.gender || 'other',
      occupation: user.occupation || '',
      hobbies: user.hobbies || [],
      preferences: user.preferences || '',
      country: user.country || 'Thailand',
      birth_chart: '',
      visual_archetypes: user.visual_archetypes || [],
      visual_summary: user.visual_summary || '',
    }),
  });

  if (!putRes.ok) {
    const err = await putRes.text();
    throw new Error(`Profile PUT failed for ${email}: ${putRes.status} - ${err}`);
  }

  const tag = (user.visual_archetypes || []).join(', ');
  console.log(`[${idx + 1}/${total}] ✅ Synced ${user.display_name} -> [${tag}]`);
}

async function main() {
  console.log('================================================================');
  console.log(`✨ SYNCING 200 VISUAL ARCHETYPES TO BACKEND DB: ${API_BASE}`);
  console.log('================================================================\n');

  const raw = await readFile(DATASET_PATH, 'utf8');
  const users = JSON.parse(raw);
  console.log(`Loaded ${users.length} mock users from dataset.`);

  const CONCURRENCY = 10;
  let currentIdx = 0;
  let successCount = 0;
  let failCount = 0;

  const workers = Array.from({ length: CONCURRENCY }, async () => {
    while (currentIdx < users.length) {
      const idx = currentIdx++;
      try {
        await syncOne(users[idx], idx, users.length);
        successCount++;
      } catch (err) {
        console.error(`[${idx + 1}/${users.length}] ❌ Error: ${err.message}`);
        failCount++;
      }
    }
  });

  await Promise.all(workers);
  console.log('\n================================================================');
  console.log(`🎉 COMPLETED: ${successCount} updated successfully, ${failCount} failed.`);
  console.log('================================================================');
}

main().catch(err => {
  console.error('Fatal error:', err);
  process.exit(1);
});

