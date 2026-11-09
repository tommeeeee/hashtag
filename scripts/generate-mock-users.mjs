/**
 * scripts/generate-mock-users.mjs
 *
 * End-to-End Dataset Generation Pipeline (Milestone 3):
 * 1. Scrapes 200 distinct public demographic profiles & portraits (100 men, 100 women).
 * 2. Validates binary JPEG headers, embeds UUID COM disambiguation markers, and uploads to
 *    Cloudflare R2 (or local media CDN staging directory `data/media/public/profiles/...`).
 * 3. Synthesizes rich 4–6 sentence (500–800 char) Prompt 1 (`self_prompt`) and Partner Prompt
 *    (`partner_prompt`) narratives across 7 life dimensions and 16 MBTI types.
 * 4. Extracts the 6-layer behavioral Persona (`schema_version: 3`) and 4-aspect RAG chunks.
 * 5. Populates complete non-null schema fields including dual-credential Login Swap auth
 *    (E.164 phone, email, plain password, Argon2id hash), Expo push notifications, and
 *    WebSocket chat readiness metadata.
 * 6. Exports the validated 200-user dataset to `data/mock_users_200.json`.
 *
 * Usage:
 *   node scripts/generate-mock-users.mjs [output_path]
 */

import { mkdir, writeFile, rm } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';

import { scrapeAndPersistProfiles } from './lib/scraper.mjs';
import { generatePersonaPrompts, validateNarrativeQuality } from './lib/persona-generator.mjs';
import { assembleCompleteUserRecord, validateCompleteDataset } from './lib/schema-builder.mjs';

const DEFAULT_OUTPUT_PATH = resolve(process.cwd(), 'data/mock_users_200.json');
const DEFAULT_MEDIA_DIR = resolve(process.cwd(), 'data/media');

export async function generateMockUsersDataset(options = {}) {
  const outputPath = resolve(process.cwd(), options.outputPath || DEFAULT_OUTPUT_PATH);
  const mediaDir = resolve(process.cwd(), options.mediaDir || DEFAULT_MEDIA_DIR);
  const cleanMedia = options.cleanMedia !== false;

  console.log('================================================================');
  console.log('🚀 HASTAG 200 MOCK USER PROFILES GENERATION PIPELINE');
  console.log('================================================================\n');

  if (cleanMedia) {
    console.log('🧹 Cleaning previous staging portraits in data/media/public/profiles...');
    await rm(resolve(mediaDir, 'public/profiles'), { recursive: true, force: true });
  }

  // Step 1: Scrape 200 distinct profiles & download/upload 200 portraits
  const scrapeSummary = await scrapeAndPersistProfiles({
    count: 200,
    seed: options.seed || 'hastag_200_v1',
    outputMediaDir: mediaDir,
    concurrency: options.concurrency || 20,
  });

  const scrapedProfiles = scrapeSummary.profiles;
  console.log(`\n🧠 Step 4: Synthesizing 6-Layer Personas, Prompt 1 Narratives & Full Schema for ${scrapedProfiles.length} users...`);

  const records = [];
  for (let i = 0; i < scrapedProfiles.length; i++) {
    const demographic = scrapedProfiles[i];
    const index = i + 1;

    const personaData = generatePersonaPrompts(demographic, index);
    const quality = validateNarrativeQuality(personaData.self_prompt, personaData.partner_prompt, {
      age: demographic.age,
      mbti: personaData.persona.self_profile.mbti,
    });

    if (!quality.valid) {
      throw new Error(`Narrative quality check failed for record #${index}: ${quality.errors.join('; ')}`);
    }

    const r2Photo = {
      asset_id: demographic.asset_id,
      url: demographic.avatar_url,
      storage_key: demographic.storage.relative_key,
    };

    const userRecord = await assembleCompleteUserRecord({
      demographic,
      personaData,
      r2Photo,
      index,
    });

    records.push(userRecord);
  }

  console.log('🛡️  Step 5: Running full-dataset schema & zero-null validation...');
  const validation = validateCompleteDataset(records);
  if (!validation.valid) {
    throw new Error(`Dataset validation failed:\n  - ${validation.errors.join('\n  - ')}`);
  }

  console.log('💾 Step 6: Writing canonical dataset to disk...');
  await mkdir(dirname(outputPath), { recursive: true });
  const jsonPayload = JSON.stringify(records, null, 2) + '\n';
  await writeFile(outputPath, jsonPayload, 'utf8');

  console.log('\n================================================================');
  console.log('✅ DATASET EXPORT COMPLETE');
  console.log('================================================================');
  console.log(`  Output File:       ${outputPath}`);
  console.log(`  Total Profiles:    ${validation.recordCount} (${validation.maleCount} male, ${validation.femaleCount} female)`);
  console.log(`  Unique User IDs:   ${validation.uniqueIds}`);
  console.log(`  Unique Phones:     ${validation.uniquePhones}`);
  console.log(`  Unique Emails:     ${validation.uniqueEmails}`);
  console.log(`  Unique Avatars:    ${validation.uniqueAvatars}`);
  console.log(`  Zero-Null Check:   PASSED`);
  console.log('================================================================\n');

  return {
    outputPath,
    records,
    validation,
  };
}

if (process.argv[1] && process.argv[1].endsWith('generate-mock-users.mjs')) {
  const customOut = process.argv[2];
  generateMockUsersDataset({ outputPath: customOut })
    .then(() => process.exit(0))
    .catch((err) => {
      console.error('❌ Dataset generation failed:', err);
      process.exit(1);
    });
}
