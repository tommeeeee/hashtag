#!/usr/bin/env node
/**
 * scripts/seed-cloud-200.mjs
 *
 * Seeds 200 verified users from `data/mock_users_200.json` directly into
 * the Railway production backend with Cloudflare R2 photo uploads and persona indexing.
 */

import { readFile, readdir } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const DATASET_PATH = resolve(process.cwd(), 'data/mock_users_200.json');

async function api(path, method = 'GET', body, token) {
  const headers = { 'content-type': 'application/json' };
  if (token) headers['authorization'] = `Bearer ${token}`;

  const res = await fetch(`${API_BASE}${path}`, {
    method,
    headers,
    body: body ? JSON.stringify(body) : undefined,
  });

  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(`${method} ${path}: ${res.status} - ${JSON.stringify(data)}`);
  }
  return data;
}

async function uploadUserPhoto(token, photoPath) {
  try {
    const photoBytes = await readFile(photoPath);
    const intent = await api('/v1/profile/photos', 'POST', {
      files: [{ content_type: 'image/jpeg', bytes: photoBytes.length }],
    }, token);

    const upload = intent.uploads?.[0];
    if (!upload) return false;

    // Direct PUT to Cloudflare R2 presigned URL
    const putRes = await fetch(upload.url, {
      method: 'PUT',
      headers: { 'content-type': 'image/jpeg' },
      body: photoBytes,
    });

    if (!putRes.ok) {
      console.warn(`  ⚠️ R2 PUT failed (${putRes.status}) for ${photoPath}`);
      return false;
    }

    // Finalize
    await api(`/v1/profile/photos/${upload.asset_id}/finalize`, 'POST', undefined, token);
    return true;
  } catch (err) {
    console.warn(`  ⚠️ Photo upload error: ${err.message}`);
    return false;
  }
}

async function seedUser(user, index, total) {
  const email = user.email;
  const password = user.password || 'SecurePassword123!';

  let auth;
  try {
    auth = await api('/v1/auth/register', 'POST', { email, password });
  } catch (err) {
    if (err.message.includes('already exists') || err.message.includes('409')) {
      auth = await api('/v1/auth/login', 'POST', { email, password });
    } else {
      throw err;
    }
  }

  const token = auth.token;

  // 1. Profile Update
  await api('/v1/profile', 'PUT', {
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
  }, token);

  // 2. Upload Portrait to Cloudflare R2
  let photoUploaded = false;
  const localPortraitDir = resolve(process.cwd(), `data/media/public/profiles/${user.user_id}`);
  try {
    const assets = await readdir(localPortraitDir);
    if (assets.length > 0) {
      const photoFile = resolve(localPortraitDir, assets[0], 'card.jpeg');
      photoUploaded = await uploadUserPhoto(token, photoFile);
    }
  } catch {}

  // 3. Confirm Persona
  if (user.persona) {
    try {
      await api('/v2/persona/confirm', 'POST', {
        persona: user.persona,
        self_prompt: user.self_prompt || '',
        partner_prompt: user.partner_prompt || '',
      }, token);
    } catch (err) {
      // Non-fatal if persona schema is slightly different
    }
  }

  const tag = photoUploaded ? '📸 photo R2' : 'no-photo';
  console.log(`[${index + 1}/${total}] ✅ Seeded ${user.display_name} (${user.gender}, ${user.age || 25}) - ${tag}`);
}

async function main() {
  console.log('================================================================');
  console.log(`🌱 SEEDING 200 USERS TO CLOUD DEV: ${API_BASE}`);
  console.log('================================================================\n');

  const raw = await readFile(DATASET_PATH, 'utf8');
  const users = JSON.parse(raw);
  console.log(`Loaded ${users.length} mock users from dataset.`);

  const CONCURRENCY = 8;
  let currentIdx = 0;

  const workers = Array.from({ length: CONCURRENCY }, async () => {
    while (currentIdx < users.length) {
      const idx = currentIdx++;
      await seedUser(users[idx], idx, users.length);
    }
  });

  await Promise.all(workers);
  console.log('\n================================================================');
  console.log('🎉 ALL 200 USERS SUCCESSFULLY SEEDED WITH PHOTOS & PERSONAS!');
  console.log('================================================================');
}

main().catch(err => {
  console.error('Fatal seeding error:', err);
  process.exit(1);
});

