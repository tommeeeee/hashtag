/**
 * scripts/tests/test_m2_persona.mjs
 *
 * Automated verification and unit/integration test suite for Milestone 2:
 * Rich Persona & Multi-Aspect Prompt 1 Inference Engine, 6-Layer Behavioral
 * Persona Extraction, 4-Aspect RAG Chunks Decomposition, Auth Credentials,
 * and Recursive Zero-Null Schema Validation across 200 mock user profiles.
 *
 * Execution:
 *   node --test scripts/tests/test_m2_persona.mjs
 */

import { describe, it, before } from 'node:test';
import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';

import {
  generatePersonaPrompts,
  validateNarrativeQuality,
  MBTI_TYPES,
  ARCHETYPES,
} from '../lib/persona-generator.mjs';

import {
  assembleCompleteUserRecord,
  decomposeProfileToChunks,
  assertNoNullsOrUndefined,
  validateUserRecord,
  validateCompleteDataset,
  DEFAULT_PLAIN_PASSWORD,
} from '../lib/schema-builder.mjs';

/**
 * Mirrors Rust backend `source_has(source, fragment)` in `backend/src/domain/persona/validation.rs`.
 */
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

describe('Milestone 2: Rich Persona & Multi-Aspect Prompt 1 Inference Engine', () => {
  const simulatedRecords = [];
  const generatedPersonas = [];

  before(async () => {
    const sampleFirstNamesM = ['Niran', 'Kiet', 'Arthit', 'Tawan', 'Pawat', 'Korn', 'Thana', 'Navin', 'Pakorn', 'Chai'];
    const sampleFirstNamesF = ['Mali', 'Kanya', 'Ploy', 'Nicha', 'Pim', 'Sirin', 'Dao', 'Lalin', 'Araya', 'Chompoo'];
    const sampleLastNames = ['Srisai', 'Charoen', 'Wongsawat', 'Boonmee', 'Rattana', 'Suwan', 'Kasem', 'Phan', 'thep', 'wattana'];

    for (let i = 1; i <= 200; i++) {
      const gender = i % 2 === 1 ? 'male' : 'female';
      const firstPool = gender === 'male' ? sampleFirstNamesM : sampleFirstNamesF;
      const firstName = firstPool[Math.floor((i - 1) / 2) % firstPool.length];
      const lastName = sampleLastNames[(i - 1) % sampleLastNames.length];
      const userId = randomUUID();
      const assetId = randomUUID();
      const age = 22 + ((i * 3) % 24); // 22..45
      const birthYear = 2026 - age;

      const demographic = {
        index: i,
        user_id: userId,
        asset_id: assetId,
        gender,
        first_name: firstName,
        last_name: lastName,
        display_name: `${firstName} ${lastName.charAt(0).toUpperCase()}.`,
        birth_date: `${birthYear}-05-15`,
        age,
        country: 'Thailand',
        avatar_url: `http://127.0.0.1:8787/public/profiles/${userId}/${assetId}/card.jpeg`,
        storage: {
          relative_key: `public/profiles/${userId}/${assetId}/card.jpeg`,
        },
      };

      const personaData = generatePersonaPrompts(demographic, i);
      generatedPersonas.push({ demographic, personaData, index: i });

      const fullRecord = await assembleCompleteUserRecord({
        demographic,
        personaData,
        index: i,
      });

      simulatedRecords.push(fullRecord);
    }
  });

  describe('Suite 1: Prompt 1 & Partner Prompt Narrative Quality', () => {
    it('should generate 200 distinct self_prompt narratives of 4–6 sentences and 500–800 characters', () => {
      assert.equal(generatedPersonas.length, 200);
      const uniqueSelfPrompts = new Set();

      for (const { demographic, personaData, index } of generatedPersonas) {
        const quality = validateNarrativeQuality(personaData.self_prompt, personaData.partner_prompt, {
          age: demographic.age,
          mbti: personaData.persona.self_profile.mbti,
        });

        assert.equal(
          quality.valid,
          true,
          `Record #${index} narrative quality failed: ${quality.errors.join('; ')}`
        );
        assert.ok(
          quality.sentenceCount >= 4 && quality.sentenceCount <= 6,
          `Record #${index} sentence count ${quality.sentenceCount} out of range 4..6`
        );
        assert.ok(
          quality.charCount >= 500 && quality.charCount <= 800,
          `Record #${index} self_prompt length ${quality.charCount} out of range 500..800`
        );
        assert.ok(
          quality.partnerCharCount >= 500 && quality.partnerCharCount <= 800,
          `Record #${index} partner_prompt length ${quality.partnerCharCount} out of range 500..800`
        );
        assert.ok(quality.ttr >= 0.6, `Record #${index} TTR ${quality.ttr} below 0.60`);

        uniqueSelfPrompts.add(personaData.self_prompt);
      }

      assert.equal(uniqueSelfPrompts.size, 200, 'Every self_prompt must be 100% unique across 200 profiles');
    });

    it('should represent all 16 Myers-Briggs (MBTI) types and all 10 cultural archetypes', () => {
      const observedMbti = new Set(simulatedRecords.map((r) => r.persona.self_profile.mbti));
      assert.equal(observedMbti.size, 16, `Expected all 16 MBTI types, got ${observedMbti.size}`);
      for (const m of MBTI_TYPES) {
        assert.ok(observedMbti.has(m), `Missing MBTI type ${m}`);
      }

      const observedArchetypes = new Set(generatedPersonas.map((g) => g.personaData.metadata.archetype));
      assert.equal(observedArchetypes.size, ARCHETYPES.length, 'Expected all 10 archetypes to be represented');
    });
  });

  describe('Suite 2: 6-Layer Persona Completeness & Backend Provenance Isolation', () => {
    it('should populate all 6 persona layers with schema_version 3 and verbatim evidence grounding', () => {
      for (const rec of simulatedRecords) {
        const { self_prompt: selfPrompt, partner_prompt: partnerPrompt, persona } = rec;
        assert.equal(persona.schema_version, 3);

        const sp = persona.self_profile;
        const pp = persona.partner_preferences;

        // Scalar support in self_prompt
        assert.ok(sourceHas(selfPrompt, sp.display_name), `display_name "${sp.display_name}" missing in self_prompt`);
        assert.ok(sourceHas(selfPrompt, sp.country), `country "${sp.country}" missing in self_prompt`);
        assert.ok(sourceHas(selfPrompt, sp.education), `education "${sp.education}" missing in self_prompt`);
        assert.ok(sourceHas(selfPrompt, sp.occupation), `occupation "${sp.occupation}" missing in self_prompt`);
        assert.ok(sourceHas(selfPrompt, sp.mbti), `mbti "${sp.mbti}" missing in self_prompt`);

        // Layer 0: traits & discovered_attributes
        assert.ok(sp.traits.length >= 4, 'Expected >= 4 baseline traits');
        assert.ok(sp.discovered_attributes.length >= 3, 'Expected >= 3 self discovered_attributes');

        // Layer 1: GUMO triples
        assert.ok(sp.gumo_triples.length >= 3, 'Expected >= 3 GUMO triples');

        // Layer 2: Psychometrics
        assert.ok(sp.psychometrics.neo_pi_r_facets.length >= 2);
        assert.ok(sp.psychometrics.hexaco_honesty_humility.length >= 1);
        assert.equal(sp.psychometrics.relationship_readiness.mating_context, 'LONG_TERM_COMMITTED');

        // Layer 3: Schwartz values
        assert.ok(sp.schwartz_values.length >= 2);

        // Layer 4: AIO lifestyle & Bourdieu cultural capital
        assert.ok(sp.lifestyle_aio.length >= 3);
        assert.equal(sp.cultural_capital.habitus, 'CulturalOmnivore');

        // Layers 5 & 6: Partner preferences, ISM criteria, Dealmakers, Dealbreakers
        assert.ok(pp.criteria.length >= 4);
        assert.ok(pp.discovered_attributes.length >= 2);
        assert.ok(pp.ism_criteria.length >= 2);
        assert.ok(pp.dealmakers.length >= 2);
        assert.ok(pp.dealbreakers.length >= 1);
        assert.equal(pp.dealbreakers[0].asymmetric_penalty_multiplier, 3.0);

        // Check every self_profile evidence span is in selfPrompt and NOT in partnerPrompt
        const selfEvidences = [
          ...sp.traits.map((x) => x.evidence),
          ...sp.discovered_attributes.map((x) => x.evidence),
          ...sp.gumo_triples.map((x) => x.evidence),
          ...sp.psychometrics.neo_pi_r_facets.map((x) => x.evidence),
          ...sp.psychometrics.hexaco_honesty_humility.map((x) => x.evidence),
          sp.psychometrics.relationship_readiness.evidence,
          ...sp.schwartz_values.map((x) => x.evidence),
          ...sp.lifestyle_aio.map((x) => x.evidence),
        ];

        for (const ev of selfEvidences) {
          assert.ok(
            sourceHas(selfPrompt, ev),
            `Self evidence "${ev}" not grounded in self_prompt: "${selfPrompt}"`
          );
          assert.ok(
            !sourceHas(partnerPrompt, ev),
            `Cross-contamination: self evidence "${ev}" leaked into partner_prompt`
          );
        }

        // Check every partner_preferences evidence span is in partnerPrompt and NOT in selfPrompt
        const partnerEvidences = [
          ...pp.criteria.map((x) => x.evidence),
          ...pp.discovered_attributes.map((x) => x.evidence),
          ...pp.ism_criteria.map((x) => x.evidence),
          ...pp.dealmakers.map((x) => x.evidence),
          ...pp.dealbreakers.map((x) => x.evidence),
        ];

        for (const ev of partnerEvidences) {
          assert.ok(
            sourceHas(partnerPrompt, ev),
            `Partner evidence "${ev}" not grounded in partner_prompt: "${partnerPrompt}"`
          );
          assert.ok(
            !sourceHas(selfPrompt, ev),
            `Cross-contamination: partner evidence "${ev}" leaked into self_prompt`
          );
        }
      }
    });
  });

  describe('Suite 3: 4-Aspect RAG Chunks Decomposition & Hard Filters', () => {
    it('should decompose each profile into 4 orthogonal RAG chunks with contextual headers and hard filters', () => {
      for (const rec of simulatedRecords) {
        const chunks = decomposeProfileToChunks(rec);
        assert.equal(chunks.length, 4, 'Must produce exactly 4 RAG chunks per user');

        const expectedAspects = [
          'lifestyle_hobbies',
          'personality_values',
          'ideal_partner_criteria',
          'synthesized_persona_tags',
        ];

        chunks.forEach((chunk, idx) => {
          assert.equal(chunk.chunk_index, idx);
          assert.equal(chunk.aspect, expectedAspects[idx]);
          assert.equal(chunk.user_id, rec.user_id);
          assert.ok(chunk.contextual_text.startsWith('[Aspect: '));
          assert.ok(chunk.contextual_text.includes(`Profile: ${rec.display_name}, Age: ${rec.age}`));
          assert.ok(chunk.hashtags.length > 0);
          assert.ok(chunk.hashtags.every((t) => t.startsWith('#') && t === t.toLowerCase()));
          assert.ok(chunk.metadata.target_gender === 'Male' || chunk.metadata.target_gender === 'Female');
          assert.ok(chunk.metadata.min_age >= 18 && chunk.metadata.max_age <= 120);
          assert.equal(chunk.metadata.smoking, 'Never');
        });
      }
    });
  });

  describe('Suite 4: Auth Credentials, Notifications, Chat Readiness & Zero-Null Guarantee', () => {
    it('should validate all 200 simulated records with zero nulls and 100% unique identifiers', () => {
      const datasetValidation = validateCompleteDataset(simulatedRecords);
      assert.equal(
        datasetValidation.valid,
        true,
        `Dataset validation errors: ${datasetValidation.errors.join('; ')}`
      );
      assert.equal(datasetValidation.recordCount, 200);
      assert.equal(datasetValidation.maleCount, 100);
      assert.equal(datasetValidation.femaleCount, 100);
      assert.equal(datasetValidation.uniqueIds, 200);
      assert.equal(datasetValidation.uniquePhones, 200);
      assert.equal(datasetValidation.uniqueEmails, 200);
      assert.equal(datasetValidation.uniqueAvatars, 200);
      assert.equal(datasetValidation.uniquePushTokens, 200);
      assert.equal(datasetValidation.zeroNullsVerified, true);

      for (const rec of simulatedRecords) {
        assert.equal(rec.password, DEFAULT_PLAIN_PASSWORD);
        assert.ok(rec.password_hash.startsWith('$argon2id$v=19$m=19456,t=2,p=1$'));
        assert.equal(rec.notifications.email_notifications, true);
        assert.equal(rec.notifications.chat_notifications, true);
        assert.equal(rec.notifications.match_notifications, true);
        assert.equal(rec.chat_profile.conversation_enabled, true);
        const singleCheck = validateUserRecord(rec);
        assert.equal(singleCheck.valid, true);
      }
    });

    it('should reject records containing null, undefined, NaN, or empty strings in assertNoNullsOrUndefined', () => {
      assert.throws(() => assertNoNullsOrUndefined({ a: null }), /Found null value/);
      assert.throws(() => assertNoNullsOrUndefined({ a: undefined }), /Found undefined value/);
      assert.throws(() => assertNoNullsOrUndefined({ a: Number.NaN }), /Found NaN value/);
      assert.throws(() => assertNoNullsOrUndefined({ a: '   ' }), /Found empty string/);
    });
  });
});
