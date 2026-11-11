#!/usr/bin/env node
/** Re-analyze existing synthetic accounts exclusively through authenticated backend APIs. */
import {readFile, writeFile, mkdir, access} from 'node:fs/promises';
import {createHash} from 'node:crypto';

const base = process.env.API_URL || 'http://127.0.0.1:8080';
if (!['localhost', '127.0.0.1'].includes(new URL(base).hostname)) throw new Error('This migration is restricted to local development');
const manifestPath = process.env.PERSONA_MANIFEST || '.tmp/local-users-200.json';
const reportPath = process.env.MIGRATION_REPORT || '.tmp/provider-migration-200.json';
const limit = Number(process.env.MIGRATION_LIMIT || '200');
const concurrency = Math.min(4, Math.max(1, Number(process.env.MIGRATION_CONCURRENCY || '4')));
// The configured free tier allows 15 generation requests/minute. Leave room for UI calls.
const intervalMs = Number(process.env.MIGRATION_REQUEST_INTERVAL_MS || '6000');
let nextExtractionAt = 0;
async function paceExtraction() {
  const scheduled = Math.max(Date.now(), nextExtractionAt);
  nextExtractionAt = scheduled + intervalMs;
  await new Promise(resolve => setTimeout(resolve, Math.max(0, scheduled - Date.now())));
}
try {
  await access(manifestPath);
} catch {
  console.error(
    `Persona manifest not found: ${manifestPath}\n` +
      'Generate it first with `npm run seed` (writes fixtures/test-users-1000.json), then run:\n' +
      '  PERSONA_MANIFEST=fixtures/test-users-1000.json npm run seed:provider:200'
  );
  process.exit(1);
}
const source = JSON.parse(await readFile(manifestPath, 'utf8'));
if (!source.synthetic && !source.users?.every(user => user.confirmed)) throw new Error('Expected an explicitly synthetic fixture manifest');
const users = source.users.slice(0, limit);
const behaviors = [
  'I organize small gatherings so my friends feel included, and I check in when someone seems quiet.',
  'I keep a training journal and follow a weekly routine even when nobody is watching.',
  'I try unfamiliar creative projects for the pleasure of learning, even when the results are imperfect.',
  'I often choose activities mainly because the photos make my life look impressive online; I worry about getting enough likes.',
  'I prefer a few close friendships and need quiet time alone after a busy social weekend.',
  'When a disagreement happens, I ask what the other person meant before explaining my own view.',
  'I volunteer to help people without posting about it because the practical help matters more to me than recognition.',
  'I like spontaneous adventures and can change plans easily, though I sometimes forget small details.',
  'I tend to plan ahead, arrive on time, and follow through on commitments to my friends.',
  'I make content to teach others what I have learned, and I enjoy answering thoughtful questions more than tracking likes.',
  'I sometimes hide my own preferences to fit the group, and I am learning to speak up kindly.',
  'I am proud of ambitious work goals, but I try to keep evenings free for people close to me.',
];
await mkdir('.tmp', {recursive: true});
let report = {synthetic: true, base_url: base, requested: users.length, users: [], failures: []};
try { report = {...report, ...JSON.parse(await readFile(reportPath, 'utf8'))}; } catch {}
report.requested = users.length;
report.base_url = base;
report.failures = [];
const byId = new Map(report.users.map(user => [user.user_id, user]));
let writing = Promise.resolve();
const save = () => {
  report.users = [...byId.values()].sort((a, b) => a.index - b.index);
  const snapshot = JSON.stringify(report, null, 2);
  writing = writing.then(() => writeFile(reportPath, snapshot));
  return writing;
};
async function api(path, method, body, token) {
  const response = await fetch(`${base}${path}`, {
    method,
    headers: {'Content-Type': 'application/json', ...(token ? {Authorization: `Bearer ${token}`} : {})},
    ...(body === undefined ? {} : {body: JSON.stringify(body)}),
    signal: AbortSignal.timeout(95_000),
  });
  const data = await response.json();
  if (!response.ok) throw new Error(`${path}: ${response.status} ${data.error || 'Request failed'}`);
  return data;
}
let cursor = 0;
let finished = 0;
async function worker() {
  while (cursor < users.length) {
    const user = users[cursor++];
    try {
      const auth = await api('/v1/auth/login', 'POST', {email: user.email, password: user.password});
      let saved = await api('/v2/persona', 'GET', undefined, auth.token);
      const syntheticIdentity = /^Local\d+$/.test(saved.persona.self_profile.display_name || '');
      let selfPrompt = saved.self_prompt;
      const behavior = behaviors[(user.index - 1) % behaviors.length];
      if (syntheticIdentity && !behaviors.some(text => selfPrompt.includes(text))) selfPrompt += ` ${behavior}`;
      const partnerPrompt = saved.partner_prompt || '';
      const inputHash = createHash('sha256').update(`${selfPrompt.trim()}\0${partnerPrompt.trim()}`).digest('hex');
      const valid = value => value.mode === 'provider'
        && value.embedding_model && !value.embedding_model.includes('demo')
        && value.persona?.analysis?.provenance?.schema_version === 'personality-v1'
        && value.persona.analysis.provenance.input_hash === inputHash;
      if (!valid(saved)) {
        let error;
        for (let attempt = 0; attempt < 3; attempt++) {
          try {
            await paceExtraction();
            const draft = await api('/v2/persona/extract', 'POST', {self_prompt: selfPrompt, partner_prompt: partnerPrompt, adult_confirmed: true}, auth.token);
            if (draft.mode !== 'provider' || draft.persona?.analysis?.provenance?.mode !== 'provider') throw new Error('Backend is not using the real LLM provider');
            await api('/v2/persona/confirm', 'POST', {draft_id: draft.draft_id, accept_personality_observations: syntheticIdentity}, auth.token);
            saved = await api('/v2/persona', 'GET', undefined, auth.token);
            if (!valid(saved)) throw new Error('Published provider persona or semantic embeddings could not be verified');
            error = null;
            break;
          } catch (e) {
            error = e;
            if (/not using the real/.test(e.message)) break;
            if (/429|quota|rate.limit/i.test(e.message)) {
              nextExtractionAt = Math.max(nextExtractionAt, Date.now() + 60_000);
            }
            await new Promise(resolve => setTimeout(resolve, (attempt + 1) * 1500));
          }
        }
        if (error) throw error;
      }
      const analysis = saved.persona.analysis;
      for (const observation of analysis.personality_observations) {
        if (!observation.evidence.length || observation.evidence.some(quote => !saved.self_prompt.includes(quote))) throw new Error('Evidence ownership verification failed');
      }
      byId.set(user.user_id, {index: user.index, user_id: user.user_id, status: 'published', mode: saved.mode, embedding_model: saved.embedding_model, provenance: analysis.provenance, self_summary: analysis.self_summary, partner_summary: analysis.partner_summary, observations: analysis.personality_observations.length, evidence_verified: true, observations_reviewed: analysis.observations_reviewed});
    } catch (error) {
      report.failures.push({index: user.index, user_id: user.user_id, error: error.message});
    }
    finished++;
    await save();
    if (finished % 5 === 0 || report.failures.length) console.log(`Processed ${finished}/${users.length}; published ${byId.size}; failures ${report.failures.length}`);
  }
}
await Promise.all(Array.from({length: concurrency}, worker));
await save();
console.log(JSON.stringify({requested: users.length, verified: users.filter(user => byId.has(user.user_id)).length, failures: report.failures, report: reportPath}));
if (report.failures.length) process.exitCode = 1;
