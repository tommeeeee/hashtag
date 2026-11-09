/**
 * scripts/verify-mock-users.mjs
 *
 * Standalone Automated Verification Script (Milestone 3 & 4):
 * Validates the generated 200-user JSON dataset (`data/mock_users_200.json`) for:
 *   1. Exact cardinality (200 distinct user profiles: 100 men, 100 women).
 *   2. 100% uniqueness across user_id, phone, email, avatar_url, push_token, and self_prompt.
 *   3. Recursive zero-null schema completeness across all required fields.
 *   4. Rich Prompt 1 (`self_prompt`) & Partner Prompt (`partner_prompt`) quality (4–6 sentences,
 *      500–800 chars, TTR >= 0.60, no placeholder templates).
 *   5. 6-Layer Persona (`schema_version: 3`) verbatim evidence grounding & provenance isolation,
 *      plus 4-aspect RAG chunks format & decomposition.
 *   6. Asynchronous HTTP 200 reachability, `image/jpeg` Content-Type, binary JPEG SOI/EOI markers,
 *      and 200 unique SHA-256 image hashes across all 200 Cloudflare R2 / Media CDN URLs.
 *
 * Usage:
 *   node scripts/verify-mock-users.mjs [path_to_json]
 */

import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { createHash } from 'node:crypto';

import { ensureLocalMediaServer, verifyPhotoUrl, getR2Config } from './lib/r2-uploader.mjs';
import { validateJpegBytes } from './lib/scraper.mjs';
import { validateNarrativeQuality, MBTI_TYPES } from './lib/persona-generator.mjs';
import {
  validateCompleteDataset,
  decomposeProfileToChunks,
} from './lib/schema-builder.mjs';

const DEFAULT_DATASET_PATH = resolve(process.cwd(), 'data/mock_users_200.json');
const DEFAULT_MEDIA_DIR = resolve(process.cwd(), 'data/media');

function sourceHas(source, fragment) {
  const s = String(source || '').toLowerCase();
  const f = String(fragment || '').trim().toLowerCase();
  if (!f) return false;

  let startIndex = 0;
  while (startIndex <= s.length - f.length) {
    const idx = s.indexOf(f, startIndex);
    if (idx === -1) break;
    const end = idx + f.length;

    const firstCharAlnum = /^[a-z0-9]/i.test(f[0]);
    const lastCharAlnum = /[a-z0-9]$/i.test(f[f.length - 1]);

    const leftOk = !firstCharAlnum || idx === 0 || !/[a-z0-9]/i.test(s[idx - 1]);
    const rightOk = !lastCharAlnum || end === s.length || !/[a-z0-9]/i.test(s[end]);

    if (leftOk && rightOk) return true;
    startIndex = idx + 1;
  }
  return false;
}

export async function verifyMockUsersDataset(jsonPath = DEFAULT_DATASET_PATH, options = {}) {
  const targetPath = resolve(process.cwd(), jsonPath || DEFAULT_DATASET_PATH);
  const mediaDir = resolve(process.cwd(), options.mediaDir || DEFAULT_MEDIA_DIR);
  const concurrency = options.concurrency || 25;

  console.log('================================================================');
  console.log('🔍 HASTAG 200 MOCK USER DATASET VERIFICATION SUITE');
  console.log(`📂 Target File: ${targetPath}`);
  console.log('================================================================\n');

  // 1. Load & Parse JSON
  const rawContent = await readFile(targetPath, 'utf8');
  const records = JSON.parse(rawContent);

  const errors = [];

  // 2. Dataset Schema & Zero-Null Validation
  console.log('1️⃣  Checking cardinality, uniqueness, and zero-null schema completeness...');
  const schemaCheck = validateCompleteDataset(records);
  if (!schemaCheck.valid) {
    errors.push(...schemaCheck.errors);
  } else {
    console.log(`   ✅ 200/200 records present (${schemaCheck.maleCount} male, ${schemaCheck.femaleCount} female).`);
    console.log('   ✅ 200/200 unique user_id, phone, email, avatar_url, and push_token.');
    console.log('   ✅ Recursive zero-null check passed across all fields.');
  }

  // 3. Prompt 1 Narrative Quality, 6-Layer Persona Grounding & 4-Aspect RAG Chunks
  console.log('\n2️⃣  Checking Prompt 1 narratives, 6-layer Persona evidence grounding, and RAG chunks...');
  const uniqueSelfPrompts = new Set();
  const observedMbti = new Set();

  for (let i = 0; i < records.length; i++) {
    const rec = records[i];
    const idx = i + 1;
    uniqueSelfPrompts.add(rec.self_prompt);
    if (rec.persona?.self_profile?.mbti) {
      observedMbti.add(rec.persona.self_profile.mbti);
    }

    const q = validateNarrativeQuality(rec.self_prompt, rec.partner_prompt, {
      age: rec.age,
      mbti: rec.persona?.self_profile?.mbti,
    });
    if (!q.valid) {
      errors.push(`Record #${idx} narrative quality failure: ${q.errors.join('; ')}`);
    }

    const sp = rec.persona?.self_profile;
    const pp = rec.persona?.partner_preferences;
    if (!sp || !pp) {
      errors.push(`Record #${idx} missing persona.self_profile or persona.partner_preferences`);
      continue;
    }

    const selfEvidences = [
      ...(sp.traits || []).map((x) => x.evidence),
      ...(sp.discovered_attributes || []).map((x) => x.evidence),
      ...(sp.gumo_triples || []).map((x) => x.evidence),
      ...(sp.psychometrics?.neo_pi_r_facets || []).map((x) => x.evidence),
      ...(sp.psychometrics?.hexaco_honesty_humility || []).map((x) => x.evidence),
      sp.psychometrics?.relationship_readiness?.evidence,
      ...(sp.schwartz_values || []).map((x) => x.evidence),
      ...(sp.lifestyle_aio || []).map((x) => x.evidence),
    ].filter(Boolean);

    for (const ev of selfEvidences) {
      if (!sourceHas(rec.self_prompt, ev)) {
        errors.push(`Record #${idx} self evidence "${ev}" not found in self_prompt`);
      }
      if (sourceHas(rec.partner_prompt, ev)) {
        errors.push(`Record #${idx} provenance violation: self evidence "${ev}" leaked into partner_prompt`);
      }
    }

    const partnerEvidences = [
      ...(pp.criteria || []).map((x) => x.evidence),
      ...(pp.discovered_attributes || []).map((x) => x.evidence),
      ...(pp.ism_criteria || []).map((x) => x.evidence),
      ...(pp.dealmakers || []).map((x) => x.evidence),
      ...(pp.dealbreakers || []).map((x) => x.evidence),
    ].filter(Boolean);

    for (const ev of partnerEvidences) {
      if (!sourceHas(rec.partner_prompt, ev)) {
        errors.push(`Record #${idx} partner evidence "${ev}" not found in partner_prompt`);
      }
      if (sourceHas(rec.self_prompt, ev)) {
        errors.push(`Record #${idx} provenance violation: partner evidence "${ev}" leaked into self_prompt`);
      }
    }

    const chunks = decomposeProfileToChunks(rec);
    if (chunks.length !== 4) {
      errors.push(`Record #${idx} expected 4 RAG chunks, got ${chunks.length}`);
    }
  }

  if (uniqueSelfPrompts.size !== 200) {
    errors.push(`Expected 200 unique self_prompt narratives, found ${uniqueSelfPrompts.size}`);
  }
  if (observedMbti.size !== 16) {
    errors.push(`Expected all 16 MBTI types across dataset, found ${observedMbti.size}`);
  }

  if (errors.length === 0) {
    console.log('   ✅ 200/200 distinct Prompt 1 narratives verified (4–6 sentences, 500–800 chars, TTR >= 0.60).');
    console.log('   ✅ 200/200 6-layer Personas verified with 100% verbatim evidence & provenance isolation.');
    console.log('   ✅ 800/800 multi-aspect RAG chunks verified (4 aspects × 200 profiles).');
    console.log(`   ✅ All ${observedMbti.size}/${MBTI_TYPES.length} MBTI personality types represented.`);
  }

  // 4. Asynchronous HTTP 200 & Binary JPEG Reachability Check
  console.log('\n3️⃣  Probing HTTP 200 reachability & binary JPEG integrity for all 200 photo URLs...');
  const r2Config = getR2Config();
  let mediaServer = null;

  const needsLocalServer = records.some(
    (r) => r.avatar_url.startsWith('http://127.0.0.1:') || r.avatar_url.startsWith('http://localhost:')
  );

  if (needsLocalServer) {
    mediaServer = await ensureLocalMediaServer({ port: r2Config.port || 8787, mediaDir });
  }

  const imageHashes = new Set();
  const probeFailures = [];
  const queue = records.map((rec, i) => ({ rec, index: i + 1 }));

  try {
    async function probeWorker() {
      while (queue.length > 0) {
        const item = queue.shift();
        if (!item) break;
        const { rec, index } = item;

        try {
          const res = await fetch(rec.avatar_url, {
            method: 'GET',
            signal: AbortSignal.timeout(8000),
          });
          const contentType = res.headers.get('content-type') || '';
          const buffer = Buffer.from(await res.arrayBuffer());

          if (res.status !== 200) {
            probeFailures.push(`Record #${index} (${rec.avatar_url}): HTTP ${res.status}`);
            continue;
          }
          if (!contentType.includes('image/jpeg')) {
            probeFailures.push(`Record #${index} (${rec.avatar_url}): Unexpected Content-Type "${contentType}"`);
            continue;
          }

          const jpegInfo = validateJpegBytes(buffer);
          if (!jpegInfo.valid) {
            probeFailures.push(`Record #${index} (${rec.avatar_url}): Invalid JPEG structure`);
            continue;
          }

          const sha256 = createHash('sha256').update(buffer).digest('hex');
          imageHashes.add(sha256);
        } catch (err) {
          probeFailures.push(`Record #${index} (${rec.avatar_url}): ${err.message}`);
        }
      }
    }

    const workers = Array.from({ length: Math.min(concurrency, records.length) }, () => probeWorker());
    await Promise.all(workers);
  } finally {
    if (mediaServer?.close) {
      await mediaServer.close();
    }
  }

  if (probeFailures.length > 0) {
    errors.push(...probeFailures);
  }
  if (imageHashes.size !== 200) {
    errors.push(`Expected 200 unique image SHA-256 hashes across HTTP responses, got ${imageHashes.size}`);
  }

  if (probeFailures.length === 0 && imageHashes.size === 200) {
    console.log('   ✅ 200/200 photo URLs returned HTTP 200 OK with Content-Type: image/jpeg.');
    console.log('   ✅ 200/200 binary JPEG payloads validated (SOI 0xFFD8FF, EOI 0xFFD9, 100% unique SHA-256 hashes).');
  }

  // Final Verdict
  console.log('\n================================================================');
  if (errors.length === 0) {
    console.log('🎉 VERIFICATION PASSED: All 200 mock user profiles passed 100% of checks!');
    console.log('================================================================\n');
    return {
      ok: true,
      recordCount: records.length,
      uniqueImages: imageHashes.size,
      errors: [],
    };
  } else {
    console.error(`❌ VERIFICATION FAILED with ${errors.length} error(s):`);
    for (const err of errors.slice(0, 20)) {
      console.error(`  - ${err}`);
    }
    console.log('================================================================\n');
    return {
      ok: false,
      recordCount: records.length,
      uniqueImages: imageHashes.size,
      errors,
    };
  }
}

if (process.argv[1] && process.argv[1].endsWith('verify-mock-users.mjs')) {
  const customPath = process.argv[2] || DEFAULT_DATASET_PATH;
  verifyMockUsersDataset(customPath)
    .then((res) => {
      process.exit(res.ok ? 0 : 1);
    })
    .catch((err) => {
      console.error('❌ Verification runner encountered a fatal error:', err);
      process.exit(1);
    });
}
