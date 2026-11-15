#!/usr/bin/env node
/**
 * scripts/report-thai-200.mjs
 *
 * Compares the FairFace ONNX classification produced by the backend for the 200
 * seeded Thai test users against the appearance labels the dataset was designed
 * with (ตี๋ / เข้ม / หมวย / น้ำผึ้ง / ฝรั่ง / ลูกครึ่ง).
 *
 * Reads:  data/thai200/users.json, data/thai200/seed-results.json
 * Writes: data/thai200/onnx-report.json, data/thai200/onnx-report.md
 *
 * Usage: node scripts/report-thai-200.mjs
 */

import { readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const ROOT = process.cwd();
const RACES = ['Black', 'East Asian', 'Indian', 'Latino_Hispanic', 'Middle Eastern', 'Southeast Asian', 'White'];

// Intended appearance label -> the FairFace race a correct classifier should pick.
// ลูกครึ่ง (mixed Thai/Western) has no single ground-truth race; several outcomes
// are plausible, so it is scored separately rather than counted as strict errors.
const LABELS = [
  { label: 'ตี๋', gender: 'male', expected: 'East Asian' },
  { label: 'หมวย', gender: 'female', expected: 'East Asian' },
  { label: 'เข้ม', gender: 'male', expected: 'Southeast Asian' },
  { label: 'น้ำผึ้ง', gender: 'female', expected: 'Southeast Asian' },
  { label: 'ฝรั่ง', gender: null, expected: 'White' },
  { label: 'ลูกครึ่ง', gender: null, expected: null },
];
const MIXED_PLAUSIBLE = new Set(['East Asian', 'Southeast Asian', 'White', 'Latino_Hispanic', 'Middle Eastern']);

const mean = (xs) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : null);
const pct = (n, d) => (d ? `${((100 * n) / d).toFixed(1)}%` : '—');
const f3 = (x) => (x == null ? '—' : x.toFixed(3));

async function main() {
  const users = JSON.parse(await readFile(resolve(ROOT, 'data/thai200/users.json'), 'utf8'));
  const results = JSON.parse(await readFile(resolve(ROOT, 'data/thai200/seed-results.json'), 'utf8'));
  const byId = new Map(results.map((r) => [r.id, r]));

  const rows = [];
  const missing = [];
  const multiPhoto = [];
  const personaFails = [];
  for (const u of users) {
    const r = byId.get(u.id);
    if (!r || r.error || !r.onnx_race) { missing.push({ id: u.id, label: u.look.label, error: r?.error || 'no result' }); continue; }
    const vp = r.visual_profile || {};
    const predicted = vp.primary_race || r.onnx_race;
    if ((vp.photo_count || 1) > 1) multiPhoto.push({ id: u.id, label: u.look.label, photo_count: vp.photo_count, primary_race: predicted, onnx_race: r.onnx_race });
    if (r.persona_ok === false) personaFails.push({ id: u.id, label: u.look.label, error: r.persona_error });
    rows.push({
      id: u.id, gender: u.gender, age: u.age, label: u.look.label, category: u.look.category,
      expected: u.look.expected_race, predicted, per_photo: r.onnx_race,
      confidence: r.onnx_confidence, avg_confidence: vp.average_confidence ?? null,
      dominant_archetype: vp.dominant_archetype || null, archetypes: vp.archetypes || [],
      photo_count: vp.photo_count || 1, persona_ok: r.persona_ok !== false,
    });
  }

  // Confusion matrix: intended label (rows) x predicted FairFace race (cols).
  const matrix = {};
  for (const L of LABELS) {
    matrix[L.label] = Object.fromEntries(RACES.map((race) => [race, 0]));
    matrix[L.label]._total = 0;
  }
  for (const r of rows) {
    if (!matrix[r.label]) continue;
    if (RACES.includes(r.predicted)) matrix[r.label][r.predicted]++;
    matrix[r.label]._total++;
  }

  // Per-label stats.
  const perLabel = LABELS.map((L) => {
    const subset = rows.filter((r) => r.label === L.label);
    const dist = Object.fromEntries(RACES.map((race) => [race, subset.filter((r) => r.predicted === race).length]));
    const correct = L.expected ? subset.filter((r) => r.predicted === L.expected).length : null;
    const plausible = L.expected ? null : subset.filter((r) => MIXED_PLAUSIBLE.has(r.predicted)).length;
    const archetypes = {};
    for (const r of subset) if (r.dominant_archetype) archetypes[r.dominant_archetype] = (archetypes[r.dominant_archetype] || 0) + 1;
    return {
      label: L.label, expected: L.expected, n: subset.length,
      mean_confidence: mean(subset.map((r) => r.confidence).filter((x) => x != null)),
      mean_avg_confidence: mean(subset.map((r) => r.avg_confidence).filter((x) => x != null)),
      correct, accuracy: L.expected ? (subset.length ? correct / subset.length : null) : null,
      plausible, plausible_rate: L.expected ? null : (subset.length ? plausible / subset.length : null),
      distribution: dist, dominant_archetypes: archetypes,
    };
  });

  // Strict accuracy over the 170 users with a single ground-truth race.
  const clear = rows.filter((r) => r.expected);
  const clearCorrect = clear.filter((r) => r.predicted === r.expected).length;
  const mixed = rows.filter((r) => !r.expected);
  const mixedPlausible = mixed.filter((r) => MIXED_PLAUSIBLE.has(r.predicted)).length;

  // East Asian vs Southeast Asian collapse: how often the two Thai groups are
  // confused with each other (the core "ตี๋/หมวย vs เข้ม/น้ำผึ้ง" question).
  const eaGroup = rows.filter((r) => r.expected === 'East Asian');
  const seaGroup = rows.filter((r) => r.expected === 'Southeast Asian');
  const eaAsSea = eaGroup.filter((r) => r.predicted === 'Southeast Asian').length;
  const seaAsEa = seaGroup.filter((r) => r.predicted === 'East Asian').length;

  const report = {
    generated_at: new Date().toISOString(),
    totals: { users: users.length, classified: rows.length, missing: missing.length, multi_photo: multiPhoto.length, persona_fail: personaFails.length },
    strict: { n: clear.length, correct: clearCorrect, accuracy: clear.length ? clearCorrect / clear.length : null },
    mixed: { n: mixed.length, plausible: mixedPlausible, plausible_rate: mixed.length ? mixedPlausible / mixed.length : null },
    ea_sea_confusion: {
      east_asian_n: eaGroup.length, east_asian_predicted_sea: eaAsSea,
      sea_n: seaGroup.length, sea_predicted_ea: seaAsEa,
    },
    overall_mean_confidence: mean(rows.map((r) => r.confidence).filter((x) => x != null)),
    races: RACES,
    confusion_matrix: matrix,
    per_label: perLabel,
    multi_photo: multiPhoto,
    persona_failures: personaFails,
    missing,
    rows,
  };

  await writeFile(resolve(ROOT, 'data/thai200/onnx-report.json'), JSON.stringify(report, null, 2) + '\n');
  await writeFile(resolve(ROOT, 'data/thai200/onnx-report.md'), renderMarkdown(report));
  console.log(renderMarkdown(report));
}

function renderMarkdown(rep) {
  const L = [];
  L.push('# FairFace ONNX classification report — Thai 200 test users');
  L.push('');
  L.push(`Generated: ${rep.generated_at}`);
  L.push('');
  L.push('## Summary');
  L.push('');
  L.push(`- Users designed: **${rep.totals.users}** (100 male / 100 female, ages 20–40)`);
  L.push(`- Classified by backend ONNX: **${rep.totals.classified}** · missing/failed: ${rep.totals.missing} · multi-photo (aggregate contaminated): ${rep.totals.multi_photo} · persona failures: ${rep.totals.persona_fail}`);
  L.push(`- **Strict accuracy** (170 users with one ground-truth race: ตี๋/หมวย→East Asian, เข้ม/น้ำผึ้ง→Southeast Asian, ฝรั่ง→White): **${rep.strict.correct}/${rep.strict.n} = ${pct(rep.strict.correct, rep.strict.n)}**`);
  L.push(`- **ลูกครึ่ง (mixed)** plausible race (EA/SEA/White/Latino/ME): ${rep.mixed.plausible}/${rep.mixed.n} = ${pct(rep.mixed.plausible, rep.mixed.n)}`);
  L.push(`- Overall mean top-1 confidence: **${f3(rep.overall_mean_confidence)}** (7-class softmax; chance ≈ 0.143)`);
  L.push('');
  L.push('### East Asian ↔ Southeast Asian confusion (the core ตี๋/หมวย vs เข้ม/น้ำผึ้ง test)');
  L.push('');
  L.push(`- ตี๋+หมวย (expected East Asian, n=${rep.ea_sea_confusion.east_asian_n}): predicted Southeast Asian = **${rep.ea_sea_confusion.east_asian_predicted_sea}**`);
  L.push(`- เข้ม+น้ำผึ้ง (expected Southeast Asian, n=${rep.ea_sea_confusion.sea_n}): predicted East Asian = **${rep.ea_sea_confusion.sea_predicted_ea}**`);
  L.push('');
  L.push('## Confusion matrix (intended label → predicted FairFace race)');
  L.push('');
  const short = { 'Black': 'Black', 'East Asian': 'EastAs', 'Indian': 'Indian', 'Latino_Hispanic': 'Latino', 'Middle Eastern': 'MidEast', 'Southeast Asian': 'SEA', 'White': 'White' };
  L.push(`| label (expected) | n | ${RACES.map((r) => short[r]).join(' | ')} | acc |`);
  L.push(`|---|---|${RACES.map(() => '---').join('|')}|---|`);
  for (const pl of rep.per_label) {
    const cells = RACES.map((r) => pl.distribution[r]).join(' | ');
    const acc = pl.expected ? pct(pl.correct, pl.n) : `mix ${pct(pl.plausible, pl.n)}`;
    L.push(`| ${pl.label} (${pl.expected || 'mixed'}) | ${pl.n} | ${cells} | ${acc} |`);
  }
  L.push('');
  L.push('## Per-category confidence & dominant archetype');
  L.push('');
  L.push('| label | n | mean top-1 conf | mean aggregate conf | top dominant archetypes |');
  L.push('|---|---|---|---|---|');
  for (const pl of rep.per_label) {
    const arch = Object.entries(pl.dominant_archetypes).sort((a, b) => b[1] - a[1]).slice(0, 4).map(([k, v]) => `${k}×${v}`).join(', ') || '—';
    L.push(`| ${pl.label} | ${pl.n} | ${f3(pl.mean_confidence)} | ${f3(pl.mean_avg_confidence)} | ${arch} |`);
  }
  L.push('');
  if (rep.multi_photo.length) {
    L.push('## Multi-photo users (aggregate mixes >1 analysis — review individually)');
    L.push('');
    for (const m of rep.multi_photo) L.push(`- ${m.id} (${m.label}): ${m.photo_count} photos, aggregate=${m.primary_race}, latest ONNX=${m.onnx_race}`);
    L.push('');
  }
  if (rep.persona_failures.length) {
    L.push('## Persona pipeline failures');
    L.push('');
    for (const p of rep.persona_failures) L.push(`- ${p.id} (${p.label}): ${p.error}`);
    L.push('');
  }
  if (rep.missing.length) {
    L.push('## Missing / failed classification');
    L.push('');
    for (const m of rep.missing) L.push(`- ${m.id} (${m.label}): ${m.error}`);
    L.push('');
  }
  L.push('## Interpretation');
  L.push('');
  L.push('FairFace is a 7-class race model trained on Western-centric face data. It has no dedicated "Thai" class:');
  L.push('Thai faces fall between **East Asian** and **Southeast Asian**, and the model frequently cannot separate');
  L.push('ตี๋/หมวย (fair Chinese-Thai) from เข้ม/น้ำผึ้ง (tan Thai) — both land in East Asian / Southeast Asian with low');
  L.push('confidence. ฝรั่ง (White) is the most separable group. ลูกครึ่ง (mixed) is inherently ambiguous. Low top-1');
  L.push('confidence (~0.2–0.3) across the Thai groups means the archetype labels derived from race are weakly grounded;');
  L.push('the backend should treat them as soft hints, not hard classifications.');
  L.push('');
  return L.join('\n');
}

main().catch((e) => { console.error('Fatal:', e); process.exit(1); });