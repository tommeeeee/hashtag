import type {GeneratedChartRevision} from './api';

export type StoryFact = {
  id: string;
  key: string;
  label: string;
  value: string;
  status: string;
  system: string;
  revision: number;
  ruleId?: string;
};

export type StoryCardKind =
  | 'opening'
  | 'natal'
  | 'bazi'
  | 'arcana'
  | 'karmic'
  | 'money'
  | 'love'
  | 'resonance'
  | 'summary';

export type StoryCard = {
  id: string;
  kind: StoryCardKind;
  title: string;
  subtitle: string;
  facts: StoryFact[];
};

const VISIBLE_STATUSES = new Set(['observed', 'computed', 'user_corrected', 'ambiguous']);
const SENSITIVE_KEY = /(^|[._])(chart_id|subject_ref|owner_ref|user_id|id|birth_date|birth_time|date_of_birth|timezone|time_zone|latitude|longitude|coordinates?|city|place|display_name|name|mbti|consent|review)([._]|$)/i;

const LABELS: Record<string, string> = {
  'western.sun.sign': 'ดวงอาทิตย์',
  'western.moon.sign': 'ดวงจันทร์',
  'western.mercury.sign': 'การสื่อสาร',
  'western.venus.sign': 'ความรัก',
  'western.mars.sign': 'แรงขับเคลื่อน',
  'bazi.year_pillar': 'เสาปี',
  'bazi.month_pillar': 'เสาเดือน',
  'bazi.day_pillar': 'เสาวัน',
  'bazi.hour_pillar': 'เสาเวลา',
};

function displayValue(value: unknown): string | null {
  if (value === null || value === undefined) return null;
  if (typeof value === 'string') return value.trim() || null;
  if (typeof value === 'number' || typeof value === 'boolean') return String(value);
  if (Array.isArray(value)) {
    const items = value.map(displayValue).filter((item): item is string => Boolean(item));
    return items.length ? items.join(' · ') : null;
  }
  if (typeof value === 'object') {
    const record = value as Record<string, unknown>;
    if (Array.isArray(record.possible)) {
      const possible = record.possible.map(displayValue).filter((item): item is string => Boolean(item));
      if (possible.length) return `ค่าที่เป็นไปได้: ${possible.join(' / ')}`;
    }
    const parts = Object.entries(record)
      .filter(([key]) => !SENSITIVE_KEY.test(key))
      .map(([key, entry]) => {
        const formatted = displayValue(entry);
        return formatted ? `${key}: ${formatted}` : null;
      })
      .filter((part): part is string => Boolean(part));
    return parts.length ? parts.join(' · ') : null;
  }
  return null;
}

function labelFor(key: string): string {
  const normalized = key.toLowerCase().replace(/_/g, '.');
  if (LABELS[normalized]) return LABELS[normalized];
  const leaf = key.split(/[._]/).filter(Boolean).at(-1) || key;
  return leaf.replace(/_/g, ' ').replace(/\b\w/g, letter => letter.toUpperCase());
}

function factsForRevision(revision: GeneratedChartRevision): StoryFact[] {
  const byKey = new Map<string, StoryFact>();
  for (const fact of revision.facts || []) {
    if (!VISIBLE_STATUSES.has(fact.status) || SENSITIVE_KEY.test(fact.key)) continue;
    const value = displayValue(fact.value);
    if (!value) continue;
    byKey.set(fact.key, {
      id: `${revision.system}:${revision.revision}:${fact.key}`,
      key: fact.key,
      label: labelFor(fact.key),
      value,
      status: fact.status,
      system: revision.system,
      revision: revision.revision,
    });
  }
  for (const fact of revision.derived || []) {
    if (!VISIBLE_STATUSES.has(fact.status) || SENSITIVE_KEY.test(fact.key)) continue;
    const value = displayValue(fact.value);
    if (!value) continue;
    byKey.set(fact.key, {
      id: `${revision.system}:${revision.revision}:${fact.key}`,
      key: fact.key,
      label: labelFor(fact.key),
      value,
      status: fact.status,
      system: revision.system,
      revision: revision.revision,
      ruleId: fact.rule_id,
    });
  }
  return [...byKey.values()];
}

function makeCard(
  id: string,
  kind: StoryCardKind,
  title: string,
  subtitle: string,
  facts: StoryFact[],
): StoryCard | null {
  return facts.length ? {id, kind, title, subtitle, facts} : null;
}

export function buildStoryDeck(
  revisions: (GeneratedChartRevision | null | undefined)[],
): StoryCard[] {
  const available = revisions.filter(
    (revision): revision is GeneratedChartRevision =>
      Boolean(revision && revision.review?.status !== 'revoked'),
  );
  const bySystem = available.map(revision => ({
    revision,
    facts: factsForRevision(revision),
  })).filter(item => item.facts.length);
  if (!bySystem.length) return [];

  const deck: StoryCard[] = [];
  const allFacts = bySystem.flatMap(item => item.facts);
  const natal = bySystem.filter(item => /western|natal/i.test(item.revision.system)).flatMap(item => item.facts);
  const bazi = bySystem.filter(item => /bazi|four.pillars/i.test(item.revision.system)).flatMap(item => item.facts);
  const matrix = bySystem.filter(item => /matrix|arcana/i.test(item.revision.system));
  const matrixFacts = matrix.flatMap(item => item.facts);

  const opening = makeCard(
    'opening',
    'opening',
    'ลองมองตัวเองจากอีกมุม',
    `${bySystem.length} ศาสตร์ · อ้างอิงจาก revision ที่คำนวณไว้`,
    allFacts.slice(0, 2),
  );
  if (opening) deck.push(opening);

  const natalCard = makeCard('natal', 'natal', 'Natal · วงล้อดวงดาว', 'ตำแหน่งที่มีหลักฐานจากการคำนวณ', natal);
  const baziCard = makeCard('bazi', 'bazi', 'BaZi · เสาสี่ต้น', 'แสดงเฉพาะเสาที่มีข้อมูลจริง', bazi);
  const arcanaCard = makeCard('arcana', 'arcana', 'Arcana · Matrix', 'ค่าที่บันทึกใน revision ของ Matrix', matrixFacts);
  if (natalCard) deck.push(natalCard);
  if (baziCard) deck.push(baziCard);
  if (arcanaCard) deck.push(arcanaCard);

  const categorized: [StoryCardKind, string, RegExp][] = [
    ['karmic', 'Karmic Tail · หางกรรม', /karmic|karma|tail/i],
    ['money', 'Money Line · การงานและการเงิน', /money|finance|career|work.line/i],
    ['love', 'Love Line · ความสัมพันธ์', /love|relationship/i],
  ];
  for (const [kind, title, pattern] of categorized) {
    const facts = matrixFacts.filter(fact => pattern.test(fact.key));
    const card = makeCard(kind, kind, title, 'ข้อมูลจาก revision จริงเท่านั้น', facts);
    if (card) deck.push(card);
  }

  if (bySystem.length > 1) {
    deck.push({
      id: 'resonance',
      kind: 'resonance',
      title: 'Resonance · มองหลายศาสตร์ร่วมกัน',
      subtitle: 'แสดงหลักฐานแยกตามระบบ โดยไม่สรุปความเข้ากันหรือสร้างคะแนน',
      facts: bySystem.flatMap(item => item.facts.slice(0, 2)),
    });
  }

  deck.push({
    id: 'summary',
    kind: 'summary',
    title: 'เรื่องราวของคุณ',
    subtitle: `${allFacts.length} ข้อเท็จจริง · ${bySystem.length} revision`,
    facts: allFacts.slice(0, 3),
  });
  return deck;
}

export function getShareableFacts(
  revisions: (GeneratedChartRevision | null | undefined)[],
): StoryFact[] {
  return revisions
    .filter((revision): revision is GeneratedChartRevision => Boolean(revision))
    .flatMap(factsForRevision)
    .filter(fact => !SENSITIVE_KEY.test(fact.key));
}

export function getRevisionSignature(
  revisions: (GeneratedChartRevision | null | undefined)[],
): string {
  return revisions
    .filter((revision): revision is GeneratedChartRevision => Boolean(revision))
    .map(({system, revision}) => `${system}:${revision}`)
    .sort()
    .join('|');
}
