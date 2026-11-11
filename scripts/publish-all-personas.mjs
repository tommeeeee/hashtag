#!/usr/bin/env node
/**
 * scripts/publish-all-personas.mjs
 *
 * Reads all 200 mock users, generates real Google Gemini 1536-dimensional embeddings,
 * and publishes them into `persona_profiles` and `profile_vectors` on Railway Postgres.
 */

import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const { resolveApiBase } = await import('./lib/api-target.mjs');
const API_BASE = resolveApiBase();
const GEMINI_KEY = process.env.GEMINI_API_KEY || '';
const GEMINI_EMBED_URL = 'https://generativelanguage.googleapis.com/v1beta/openai/embeddings';

function getEmbeddingTexts(user) {
  const persona = user.persona || {};
  const profile = persona.self_profile || {};
  const prefs = persona.partner_preferences || {};

  const selfFacts = {
    age: profile.age,
    gender: profile.gender,
    country: profile.country,
    education: profile.education,
    occupation: profile.occupation,
    mbti: profile.mbti,
    traits: (profile.traits || []).map(t => ({ attribute: t.attribute, value: t.value })),
    nodes: (profile.discovered_attributes || []).map(n => ({
      dimension: n.dimension,
      label: n.label,
      value: n.value,
      ontology_path: n.ontology_path,
    })),
  };

  const wanted = (prefs.criteria || []).map(c => ({
    attribute: c.attribute,
    value: c.value,
    min: c.min,
    max: c.max,
    kind: c.kind,
  }));

  const wantedNodes = (prefs.discovered_attributes || []).map(n => ({
    dimension: n.dimension,
    label: n.label,
    value: n.value,
    filter_type: n.filter_type,
    ontology_path: n.ontology_path,
  }));

  const analysis = persona.analysis || {};
  const selfText = `Person's stated attributes: ${JSON.stringify(selfFacts)}. Reviewed summary and observations: ${JSON.stringify({
    summary: analysis.self_summary || user.self_prompt || '',
    observations: analysis.personality_observations || [],
  })}`;

  const partnerText = `Desired partner criteria: ${JSON.stringify({ criteria: wanted, nodes: wantedNodes })}`;

  return [selfText, partnerText];
}

async function fetchGeminiEmbeddings(texts, attempt = 1) {
  try {
    const res = await fetch(GEMINI_EMBED_URL, {
      method: 'POST',
      headers: {
        'Authorization': `Bearer ${GEMINI_KEY}`,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        model: 'gemini-embedding-001',
        input: texts,
        dimensions: 1536,
      }),
    });

    if (res.status === 429 && attempt <= 5) {
      console.warn(`  ⏳ Rate limit (429); waiting 10s before retry (attempt ${attempt}/5)...`);
      await new Promise(r => setTimeout(r, 10000));
      return fetchGeminiEmbeddings(texts, attempt + 1);
    }

    if (!res.ok) {
      const err = await res.text();
      throw new Error(`Gemini embedding error (${res.status}): ${err}`);
    }

    const data = await res.json();
    return data.data.map(d => d.embedding);
  } catch (err) {
    if (attempt <= 5) {
      console.warn(`  ⚠️ Network/quota retry (${err.message}); waiting 10s...`);
      await new Promise(r => setTimeout(r, 10000));
      return fetchGeminiEmbeddings(texts, attempt + 1);
    }
    throw err;
  }
}

async function main() {
  console.log('================================================================');
  console.log('🚀 PUBLISHING ALL 200 PERSONAS WITH REAL GEMINI EMBEDDINGS');
  console.log(`Backend API: ${API_BASE}`);
  console.log('================================================================\n');

  const datasetPath = resolve(process.cwd(), 'data/mock_users_200.json');
  const users = JSON.parse(await readFile(datasetPath, 'utf8'));
  console.log(`Loaded ${users.length} mock users.`);

  // Prepare batch items
  const BATCH_SIZE = 5;
  for (let i = 0; i < users.length; i += BATCH_SIZE) {
    const chunk = users.slice(i, i + BATCH_SIZE);
    console.log(`\n📦 Processing users [${i + 1}..${i + chunk.length}] of ${users.length}...`);

    // Flatten all embedding texts for this chunk: 2 texts per user (self + preference)
    const texts = [];
    for (const u of chunk) {
      const [selfText, partnerText] = getEmbeddingTexts(u);
      texts.push(selfText);
      texts.push(partnerText);
    }

    // Call Gemini API for all 20 texts in this batch
    process.stdout.write(`  🤖 Generating ${texts.length} real Gemini embeddings... `);
    const t0 = Date.now();
    const embeddings = await fetchGeminiEmbeddings(texts);
    console.log(`done (${Date.now() - t0}ms)`);

    // Build payload for /v2/persona/batch-publish
    const items = chunk.map((u, idx) => ({
      user_id: u.user_id,
      self_prompt: u.self_prompt || '',
      partner_prompt: u.partner_prompt || '',
      persona: u.persona || {},
      self_embedding: embeddings[idx * 2],
      preference_embedding: embeddings[idx * 2 + 1],
    }));

    // Post to Railway
    process.stdout.write(`  💾 Publishing to persona_profiles & profile_vectors... `);
    const pubRes = await fetch(`${API_BASE}/v2/persona/batch-publish`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        ...(process.env.ADMIN_API_KEY ? { 'x-admin-key': process.env.ADMIN_API_KEY } : {}),
      },
      body: JSON.stringify(items),
    });

    if (!pubRes.ok) {
      const errText = await pubRes.text();
      console.error(`\n❌ Failed to publish batch: ${pubRes.status} - ${errText}`);
      process.exit(1);
    }

    const pubData = await pubRes.json();
    console.log(`✅ Published ${pubData.published} personas.`);

    // Rate-limit safety: 1 second delay between batches
    await new Promise(r => setTimeout(r, 1000));
  }

  console.log('\n================================================================');
  console.log('🎉 ALL 200 USERS SUCCESSFULLY PUBLISHED WITH REAL GEMINI EMBEDDINGS!');
  console.log('================================================================');
}

main().catch(err => {
  console.error('Fatal error:', err);
  process.exit(1);
});

