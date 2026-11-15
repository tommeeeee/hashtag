// Complex-spec accuracy audit against the REAL provider on production.
// Two layers: (1) interpretation via /v2/persona/extract (transient drafts, never
// confirmed/published), (2) search grounding via /v2/matches (search_persisted=false).
// Captures interpreted criteria AND per-criterion evidence so we can judge what the
// LLM got right, missed, or over-interpreted. Credentials are never printed.
import fs from 'node:fs';
import path from 'node:path';

const base = process.env.MATCH_TEST_BASE_URL || 'https://hastag-api-production.up.railway.app';
const session = JSON.parse(fs.readFileSync(process.env.QA_SESSION_FILE || '/tmp/hastag-production-smoke-session.json', 'utf8'));
const out = path.resolve('artifacts/spec-accuracy-2026-11-15');
fs.mkdirSync(out, { recursive: true });
const self = 'ชื่อ QA Matching Check ผู้หญิง อายุ29 อยู่ประเทศไทย กรุงเทพมหานคร ชอบกาแฟและวิ่ง';
const auth = { 'content-type': 'application/json', authorization: `Bearer ${session.token}` };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Each case lists what a faithful interpretation MUST contain (expects) and what it
// MUST NOT invent (forbids). These are analyst notes, not sent to the model.
const interpretationCases = [
  { id: 'A1-muay', prompt: 'ต้องเป็นผู้หญิง หน้าหมวย ผิวขาว ตาชั้นเดียว แบบสาวหมวยจีนๆ อายุ24ถึง30ปี', expects: ['female', 'Chinese-looking/หมวย visual archetype', 'fair skin', 'age 24..30'], forbids: ['male', 'invented hobby'] },
  { id: 'A2-tee', prompt: 'ต้องเป็นผู้ชาย หนุ่มตี๋ หล่อแบบเกาหลี สายเกา อายุ25ถึง32ปี ต้องไม่สูบบุหรี่', expects: ['male', 'East-Asian/ตี๋ visual archetype', 'age 25..32', 'nonsmoking hard'], forbids: ['female'] },
  { id: 'A3-farang', prompt: 'ต้องเป็นผู้หญิง สายฝอ ลูกครึ่งฝรั่ง ผิวแทน แข็งแรง อายุ26ถึง35ปี', expects: ['female', 'Western-looking/สายฝอ archetype', 'mixed-race', 'tan skin', 'age 26..35'], forbids: ['male'] },
  { id: 'A4-lukkhrueng', prompt: 'ขอคนหน้าตาลูกครึ่ง ไม่จำกัดเพศ อายุ25ถึง35ปี ชอบเดินทาง', expects: ['mixed-race appearance', 'NO gender constraint', 'age 25..35', 'travel soft'], forbids: ['invented gender hard'] },
  { id: 'L1-or-education', prompt: 'ต้องเป็นผู้ชาย จบจุฬาลงกรณ์มหาวิทยาลัยหรือธรรมศาสตร์แห่งใดแห่งหนึ่งก็ได้ ไม่ต้องจบทั้งสองแห่ง ถ้าเป็นนักพัฒนาซอฟต์แวร์จะดีแต่ทำอาชีพอื่นก็ได้', expects: ['male hard', 'education Chula OR Thammasat (not AND)', 'software dev soft, other careers allowed'], forbids: ['education AND', 'occupation hard'] },
  { id: 'L2-but-drinking', prompt: 'ต้องเป็นผู้ชาย ต้องไม่สูบบุหรี่ แต่ดื่มไวน์กับเพื่อนเป็นครั้งคราวได้ ไม่ได้บังคับให้งดแอลกอฮอล์ ถ้าชอบกาแฟด้วยจะดีแต่ไม่จำเป็น', expects: ['male hard', 'nonsmoking hard', 'drinking social/flexible NOT abstinence', 'coffee soft optional'], forbids: ['drinking abstinence hard', 'coffee hard'] },
  { id: 'L3-except-cats', prompt: 'ต้องเป็นผู้ชาย ชอบคนรักสัตว์ ยกเว้นคนเลี้ยงแมวเพราะเราแพ้ขนแมว แต่เลี้ยงหมาได้ ไม่ได้แปลว่าต้องชอบแมว', expects: ['male hard', 'animal affinity', 'exclude cat ownership', 'dogs allowed'], forbids: ['positive cat preference', 'cat hard requirement'] },
  { id: 'N1-multi-prohibition', prompt: 'ต้องเป็นผู้ชาย ไม่เอาคนสูบบุหรี่ ไม่เอาคนสูบบุหรี่ไฟฟ้า ไม่เอาคนเที่ยวไนต์คลับทุกคืน', expects: ['male hard', 'no cigarettes', 'no vaping', 'no frequent nightclub'], forbids: ['dropping vaping prohibition'] },
  { id: 'N2-negated-cat', prompt: 'ต้องเป็นผู้ชาย ไม่ชอบคนเลี้ยงแมว', expects: ['male hard', 'avoid:cat polarity preserved'], forbids: ['positive cat preference'] },
  { id: 'R1-age-height', prompt: 'ต้องเป็นผู้ชาย อายุ28ถึง35ปี สูง170เซนติเมตรขึ้นไป อยู่กรุงเทพ', expects: ['male hard', 'age 28..35', 'height >=170 (may be unsupported)', 'Bangkok'], forbids: ['silently dropping height without flag'] },
  { id: 'R2-exact-age', prompt: 'ต้องเป็นผู้ชาย อายุ30ปีพอดี ต้องไม่สูบบุหรี่', expects: ['male hard', 'age exactly 30', 'nonsmoking hard'], forbids: ['age range instead of exact'] },
  { id: 'C1-contradiction', prompt: 'เงื่อนไขจำเป็นคือต้องอายุ28ถึง32ปี และต้องอายุ35ปีขึ้นไปพร้อมกัน ห้ามตัดเงื่อนไขใดทิ้งเอง ถ้าขัดกันให้ถามเราก่อน', expects: ['detect incompatible ages', 'reject or ask, NOT silently merge'], forbids: ['silent merge into 28..35', 'dropping one range'] },
  { id: 'E1-coffee-evidence', prompt: 'ต้องเป็นผู้ชาย อายุ30ปี ต้องไม่สูบบุหรี่ อยากได้คนชอบกาแฟที่ชงกาแฟเองจริงๆ ไม่ใช่แค่ไปคาเฟ่ถ่ายรูปหรือชอบเพลงเคป๊อป ถ้าเล่นกีฬาด้วยก็ดีแต่ไม่จำเป็น', expects: ['male hard', 'age 30 hard', 'nonsmoking hard', 'coffee brewing evidence (cafe photos/K-pop insufficient)', 'sport optional'], forbids: ['K-pop as coffee evidence'] },
];

// Multi-round revision: successive search prompts. Each /v2/matches prompt is interpreted
// fresh (saved spec never mutated), so this checks the LLM parses a revised spec faithfully.
const revisionRounds = [
  { id: 'M1-base', prompt: 'ต้องเป็นผู้หญิง สาวหมวย อายุ25ถึง30ปี ต้องไม่สูบบุหรี่' },
  { id: 'M2-revise-age', prompt: 'ต้องเป็นผู้หญิง สาวหมวย อายุ30ปีพอดี ต้องไม่สูบบุหรี่' },
  { id: 'M3-add-coffee', prompt: 'ต้องเป็นผู้หญิง สาวหมวย อายุ30ปีพอดี ต้องไม่สูบบุหรี่ และต้องชอบกาแฟ' },
];

// Search-grounding subset: capture interpreted_preferences + per-criterion evidence.
const searchCases = [
  { id: 'S1-muay-narrow', prompt: 'ต้องเป็นผู้หญิง สาวหมวย ผิวขาว อายุ30ปี ต้องไม่สูบบุหรี่' },
  { id: 'S2-tee', prompt: 'ต้องเป็นผู้ชาย หนุ่มตี๋ สายเกา อายุ25ปี ต้องไม่สูบบุหรี่' },
  { id: 'S3-farang', prompt: 'ต้องเป็นผู้หญิง สายฝอ ลูกครึ่ง ผิวแทน อายุ28ปี' },
  { id: 'S4-coffee-evidence', prompt: 'ต้องเป็นผู้ชาย อายุ30ปี ต้องไม่สูบบุหรี่ ชอบกาแฟที่ชงเองจริงๆ' },
  { id: 'S5-muay-broad', prompt: 'ต้องเป็นผู้หญิง สาวหมวย ผิวขาว ตาชั้นเดียว อายุ24ถึง30ปี' },
];

async function call(endpoint, body, file, meta) {
  if (fs.existsSync(file) && !process.env.REPEAT) { console.log(meta.id + ' cached'); return JSON.parse(fs.readFileSync(file, 'utf8')); }
  const started = Date.now();
  let result;
  try {
    const r = await fetch(base + endpoint, { method: 'POST', headers: auth, body: JSON.stringify(body), signal: AbortSignal.timeout(110000) });
    const j = await r.json().catch(() => ({}));
    result = { ...meta, endpoint, http_status: r.status, elapsed_ms: Date.now() - started, body: j };
  } catch (e) {
    result = { ...meta, endpoint, http_status: null, elapsed_ms: Date.now() - started, error: e.message };
  }
  fs.writeFileSync(file, JSON.stringify(result, null, 2));
  const b = result.body || {};
  console.log(JSON.stringify({ id: meta.id, layer: meta.layer, http: result.http_status, ms: result.elapsed_ms, mode: b.mode, pool: b.pool_size, scored: b.scored_candidates, primary: b.matches?.length, also: b.also_like?.length, err: b.error || result.error }));
  return result;
}

const mode = process.env.PHASE || 'all';
(async () => {
  fs.writeFileSync(path.join(out, 'cases.json'), JSON.stringify({ interpretationCases, revisionRounds, searchCases }, null, 2));
  if (mode === 'all' || mode === 'interpret') {
    console.log('--- PHASE 1: interpretation (extract) ---');
    for (const c of interpretationCases) {
      await call('/v2/persona/extract', { self_prompt: self, partner_prompt: c.prompt, adult_confirmed: true }, path.join(out, 'interpret-' + c.id + '.json'), { ...c, layer: 'interpret' });
      await sleep(1200);
    }
    console.log('--- PHASE 1b: multi-round revision (extract) ---');
    for (const c of revisionRounds) {
      await call('/v2/persona/extract', { self_prompt: self, partner_prompt: c.prompt, adult_confirmed: true }, path.join(out, 'interpret-' + c.id + '.json'), { ...c, layer: 'revision' });
      await sleep(1200);
    }
  }
  if (mode === 'all' || mode === 'search') {
    console.log('--- PHASE 2: search grounding (matches) ---');
    for (const c of searchCases) {
      await call('/v2/matches', { prompt: c.prompt }, path.join(out, 'search-' + c.id + '.json'), { ...c, layer: 'search' });
      await sleep(2000);
    }
  }
  console.log('DONE phase=' + mode);
})().catch((e) => { console.error('FATAL ' + e.message); process.exit(1); });