import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripTypeScriptTypes } from 'node:module';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const mobileRoot = path.resolve(__dirname, '../../..');

// Load and strip TypeScript types from persona.ts using Node 24 native stripTypeScriptTypes
const personaTsPath = path.join(mobileRoot, 'src/lib/persona.ts');
const personaCode = fs.readFileSync(personaTsPath, 'utf8');

const stripped =
  stripTypeScriptTypes(personaCode)
    .replace(/import\s+\{[^}]*\}\s+from\s+['"]\.\/api['"];?/, 'const api = async () => ({});')
    .replace(/export\s+async\s+function\s+/g, 'async function ')
    .replace(/export\s+function\s+/g, 'function ')
    .replace(/export\s+const\s+/g, 'const ') +
  '\nObject.assign(exports, { extractSelfAttributes, extractPartnerAttributes, groupAttributesByDimension, getDimensionMeta, inferDimensionFromAttribute, getFilterBadgeConfig, percentage, isMissingPersona, errorText });';

const moduleObj = { exports: {} };
const fn = new Function('module', 'exports', stripped);
fn(moduleObj, moduleObj.exports);

const {
  extractSelfAttributes,
  extractPartnerAttributes,
  groupAttributesByDimension,
  getFilterBadgeConfig,
} = moduleObj.exports;

test('Suite 1: Empty & Null Story Handling', () => {
  assert.deepEqual(extractSelfAttributes(null), []);
  assert.deepEqual(extractSelfAttributes(undefined), []);
  assert.deepEqual(extractSelfAttributes({}), []);
  assert.deepEqual(extractSelfAttributes({ discovered_attributes: [] }), []);

  assert.deepEqual(extractPartnerAttributes(null), []);
  assert.deepEqual(extractPartnerAttributes(undefined), []);
  assert.deepEqual(extractPartnerAttributes({}), []);
  assert.deepEqual(extractPartnerAttributes({ discovered_attributes: [] }), []);

  assert.deepEqual(groupAttributesByDimension([]), []);
});

test('Suite 2: Dynamic Discovered Attributes Only', () => {
  const dynamicStory = {
    discovered_attributes: [
      {
        dimension: 'lifestyle',
        label: 'คราฟต์เบียร์',
        value: 'ดื่มสังสรรค์กับเพื่อนสนิท',
        evidence: 'ชอบนั่งคุยเรื่องปรัชญาจิบคราฟต์เบียร์ชิวๆ',
        confidence: 0.94,
        filter_type: 'flexible',
        ontology_path: 'lifestyle/social/craft_beer',
      },
      {
        dimension: 'pet',
        label: 'แมวระบบปิด',
        value: 'เลี้ยง 2 ตัว (นำโชค กับ มั่งมี)',
        evidence: 'มีแมวส้มกับแมวดำสองตัวนอนด้วยกันทุกคืน',
        confidence: 0.98,
        filter_type: 'dealmaker',
        ontology_path: 'pet/domestic/cats',
      },
    ],
  };

  const attrs = extractSelfAttributes(dynamicStory);
  assert.equal(attrs.length, 2);
  assert.equal(attrs[0].label, 'คราฟต์เบียร์');
  assert.equal(attrs[0].value, 'ดื่มสังสรรค์กับเพื่อนสนิท');
  assert.equal(attrs[1].filter_type, 'dealmaker');

  const groups = groupAttributesByDimension(attrs);
  assert.equal(groups.length, 2);
  const groupDims = groups.map((g) => g.dimension);
  assert.ok(groupDims.includes('lifestyle') && groupDims.includes('pet'));
  assert.equal(groups.find((g) => g.dimension === 'pet').items[0].label, 'แมวระบบปิด');
});

test('Suite 3: Massive Scale Stress Test (30 Attributes across 13 Categories)', () => {
  const dimensions = [
    'identity', 'education', 'career', 'lifestyle', 'habit', 'pet',
    'cultural_taste', 'values', 'personality', 'relationship',
    'astrology', 'crypto_finance', 'culinary',
  ];

  const massiveList = [];
  for (const dim of dimensions) {
    const count = dim === 'lifestyle' || dim === 'cultural_taste' ? 4 : 2;
    for (let i = 0; i < count; i++) {
      massiveList.push({
        dimension: dim,
        label: `Trait_${dim}_${i + 1}`,
        value: `Value of ${dim} trait ${i + 1} with deep details`,
        evidence: `Quote from user describing ${dim} trait ${i + 1}`,
        confidence: Math.round((0.7 + i * 0.1) * 100) / 100,
        filter_type: ['flexible', 'soft_preference', 'dealmaker', 'dealbreaker'][i % 4],
        ontology_path: `${dim}/sub_${i}/node`,
      });
    }
  }

  assert.equal(massiveList.length, 30);

  const groups = groupAttributesByDimension(massiveList);
  assert.equal(groups.length, 13);

  const totalPreserved = groups.reduce((acc, g) => acc + g.items.length, 0);
  assert.equal(totalPreserved, 30);

  const first10Groups = groups.slice(0, 10);
  const trailingGroups = groups.slice(10);
  assert.ok(first10Groups.every((g) => g.order <= 10));
  assert.ok(trailingGroups.every((g) => g.order === 99));

  const customLabels = trailingGroups.map((g) => g.label);
  const sortedCustom = [...customLabels].sort((a, b) => a.localeCompare(b));
  assert.deepEqual(customLabels, sortedCustom);
});

test('Suite 4: Extreme Text & Linguistic Stress Test', () => {
  const extremeThaiEvidence =
    'ผมเป็นคนรักสัตว์มากกกกก เลี้ยงน้องหมาพันธุ์ไซบีเรียนฮัสกี้ 1 ตัว ชื่อ "ลัคกี้" ' +
    'และน้องแมวเปอร์เซีย 2 ตัว "เฉาก๊วย" กับ "ส้มตำ" 🐶🐱🐱 วันหยุดเสาร์อาทิตย์มักจะพาไปวิ่งเล่นที่สวนสาธารณะจตุจักร ' +
    'แล้วแวะกินกาแฟ Cold Brew ร้านโปรดแถวอารีย์ ☕️🌿 ชอบคนที่คุยรู้เรื่อง ไม่ตัดสินคนอื่น และยอมรับความแตกต่างทางความคิดได้ครับ ✨';

  const specialCharsEvidence =
    '<script>alert("xss")</script> &amp; "quoted text" \\n\\t Unicode: \u0E01\u0E02\u0E03 \u2600\uFE0F';

  const extremeAttrs = [
    {
      dimension: 'pet',
      label: 'สัตว์เลี้ยงคู่ใจ (สุนัข & แมว)',
      value: 'สุนัขไซบีเรียน 1 + แมวเปอร์เซีย 2',
      evidence: extremeThaiEvidence,
      confidence: 0.99,
      filter_type: 'dealbreaker',
      ontology_path: 'lifestyle/pets/multi_species_household',
    },
    {
      dimension: 'security_special_chars',
      label: 'HTML & Special Symbols <>&"\'',
      value: 'Sanitized value: <test>',
      evidence: specialCharsEvidence,
      confidence: 0.85,
      filter_type: 'flexible',
      ontology_path: 'meta/special/chars',
    },
    {
      dimension: '',
      label: 'Dimensionless Trait',
      value: 'Testing empty dimension normalization',
      evidence: 'Some quote',
      confidence: 0.8,
      filter_type: 'flexible',
    },
    {
      dimension: '   ',
      label: 'Whitespace Dimension Trait',
      value: 'Testing whitespace dimension normalization',
      evidence: 'Some quote',
      confidence: 0.8,
      filter_type: 'flexible',
    },
  ];

  const grouped = groupAttributesByDimension(extremeAttrs);
  assert.ok(grouped.length >= 2);

  const petGroup = grouped.find((g) => g.dimension === 'pet');
  assert.equal(petGroup?.items[0].evidence, extremeThaiEvidence);

  const emptyDimGroup = grouped.find((g) => g.dimension === 'other' || g.dimension === '');
  assert.ok(emptyDimGroup != null);
  assert.equal(emptyDimGroup.icon, '✦');
});

test('Suite 5: Filter Badge Color Scheme & Fallbacks', () => {
  const dealbreaker = getFilterBadgeConfig('dealbreaker');
  assert.equal(dealbreaker.textColor, '#991B1B');
  assert.equal(dealbreaker.bgColor, '#FEF2F2');

  const dealmaker = getFilterBadgeConfig('dealmaker');
  assert.equal(dealmaker.textColor, '#15803D');
  assert.equal(dealmaker.bgColor, '#F0FDF4');

  const soft = getFilterBadgeConfig('soft_preference');
  assert.equal(soft.textColor, '#9A7B3E');
  assert.equal(soft.bgColor, '#FAF6EC');

  const flexible = getFilterBadgeConfig('flexible');
  assert.equal(flexible.textColor, '#52525B');
  assert.equal(flexible.bgColor, '#F4F1EA');

  assert.equal(getFilterBadgeConfig(null).shortLabel, 'Flexible');
  assert.equal(getFilterBadgeConfig('unrecognized_kind').shortLabel, 'Flexible');
});

test('Suite 6: Backward Compatibility Fallback', () => {
  const legacyProfile = {
    display_name: 'Nut',
    age: 29,
    gender: 'non-binary',
    country: 'TH',
    education: 'Chulalongkorn University',
    occupation: 'UX Designer',
    mbti: 'ENFP',
    traits: [
      {
        attribute: 'coffee_preference',
        value: 'Pour-over specialty',
        evidence: 'I grind my own Ethiopian beans every morning',
        confidence: 0.95,
        ontology_path: ['lifestyle', 'drink', 'specialty_coffee'],
      },
    ],
  };

  const fallbackAttrs = extractSelfAttributes(legacyProfile);
  assert.equal(fallbackAttrs.length, 8);
  assert.equal(fallbackAttrs[0].label, 'coffee preference');
  assert.equal(fallbackAttrs[0].ontology_path, 'lifestyle/drink/specialty_coffee');

  const sparseProfile = { education: 'Thammasat University' };
  const sparseAttrs = extractSelfAttributes(sparseProfile);
  assert.equal(sparseAttrs.length, 1);
  assert.equal(sparseAttrs[0].label, 'Education');
  assert.equal(sparseAttrs[0].value, 'Thammasat University');
});

test('Suite 7 & 8: Codebase Contract (Dynamic Discovered Attributes & Conversational Search)', () => {
  const personaScreenCode = fs.readFileSync(
    path.join(mobileRoot, 'src/screens/PersonaScreen.tsx'),
    'utf8'
  );
  const agentChatCode = fs.readFileSync(
    path.join(mobileRoot, 'src/screens/AgentMatchmakerScreen.tsx'),
    'utf8'
  );
  const matchResultsCode = fs.readFileSync(
    path.join(mobileRoot, 'src/screens/MatchResultsScreen.tsx'),
    'utf8'
  );
  const personaLibCode = fs.readFileSync(personaTsPath, 'utf8');

  assert.ok(!/ยังไม่ได้ระบุ/.test(personaScreenCode));
  assert.ok(!/ยังไม่ได้ระบุ/.test(agentChatCode));
  assert.ok(!/ยังไม่ได้ระบุ/.test(matchResultsCode));
  assert.ok(!/ยังไม่ได้ระบุ/.test(personaLibCode));

  assert.ok(/DiscoveredAttributesSection/.test(personaScreenCode));
  assert.ok(/groupAttributesByDimension/.test(personaScreenCode));
  // The agent chat carries preferences plus an optional 2x2 people grid; search lives in the center nav button.
  assert.ok(/personaApi\.agentChat/.test(agentChatCode));
  assert.ok(!/agentSearch/.test(agentChatCode));
  assert.ok(/normalizePersonaMatch/.test(agentChatCode));
  assert.ok(!/ready_to_search/.test(agentChatCode));
  assert.ok(!/open-match-results/.test(agentChatCode));
  // Results page stacks batches and excludes everyone already shown.
  assert.ok(/personaApi\.matches/.test(matchResultsCode));
  assert.ok(/exclude/.test(personaLibCode));
});
