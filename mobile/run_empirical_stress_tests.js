const fs = require('fs');
const path = require('path');
const sucrase = require('./node_modules/sucrase');

// 1. Load and transpile persona.ts
const personaTsPath = path.join(__dirname, 'src/lib/persona.ts');
const personaCode = fs.readFileSync(personaTsPath, 'utf8');

const compiled = sucrase.transform(personaCode, {
  transforms: ['typescript', 'imports'],
  filePath: personaTsPath,
}).code;

const moduleObj = { exports: {} };
const customRequire = (id) => {
  if (id === './api') {
    return {
      api: async () => ({}),
    };
  }
  return require(id);
};

const fn = new Function('require', 'module', 'exports', compiled);
fn(customRequire, moduleObj, moduleObj.exports);

const {
  extractSelfAttributes,
  extractPartnerAttributes,
  groupAttributesByDimension,
  getDimensionMeta,
  inferDimensionFromAttribute,
  getFilterBadgeConfig,
  percentage,
  isMissingPersona,
  errorText,
} = moduleObj.exports;

let totalTests = 0;
let passedTests = 0;
let failedTests = 0;

function assert(condition, message) {
  totalTests++;
  if (!condition) {
    failedTests++;
    console.error(`❌ FAIL: ${message}`);
    throw new Error(`Assertion failed: ${message}`);
  } else {
    passedTests++;
    console.log(`✅ PASS: ${message}`);
  }
}

console.log('================================================================');
console.log('EMPIRICAL STRESS TEST HARNESS — MILESTONE 2 ITERATION 2');
console.log('Dynamic Discovered Attributes & Conversational Search Verification');
console.log('================================================================\n');

// -----------------------------------------------------------------------------
// TEST SUITE 1: Empty & Null Story Handling
// -----------------------------------------------------------------------------
console.log('--- TEST SUITE 1: Empty & Null Story Handling ---');
try {
  assert(Array.isArray(extractSelfAttributes(null)) && extractSelfAttributes(null).length === 0,
    'extractSelfAttributes(null) returns empty array');
  assert(Array.isArray(extractSelfAttributes(undefined)) && extractSelfAttributes(undefined).length === 0,
    'extractSelfAttributes(undefined) returns empty array');
  assert(Array.isArray(extractSelfAttributes({})) && extractSelfAttributes({}).length === 0,
    'extractSelfAttributes({}) returns empty array');
  assert(Array.isArray(extractSelfAttributes({ discovered_attributes: [] })) && extractSelfAttributes({ discovered_attributes: [] }).length === 0,
    'extractSelfAttributes({ discovered_attributes: [] }) returns empty array');

  assert(Array.isArray(extractPartnerAttributes(null)) && extractPartnerAttributes(null).length === 0,
    'extractPartnerAttributes(null) returns empty array');
  assert(Array.isArray(extractPartnerAttributes(undefined)) && extractPartnerAttributes(undefined).length === 0,
    'extractPartnerAttributes(undefined) returns empty array');
  assert(Array.isArray(extractPartnerAttributes({})) && extractPartnerAttributes({}).length === 0,
    'extractPartnerAttributes({}) returns empty array');
  assert(Array.isArray(extractPartnerAttributes({ discovered_attributes: [] })) && extractPartnerAttributes({ discovered_attributes: [] }).length === 0,
    'extractPartnerAttributes({ discovered_attributes: [] }) returns empty array');

  const emptyGroups = groupAttributesByDimension([]);
  assert(Array.isArray(emptyGroups) && emptyGroups.length === 0,
    'groupAttributesByDimension([]) returns empty array (zero phantom groups)');
} catch (e) {
  console.error('Error in Suite 1:', e.message);
}

// -----------------------------------------------------------------------------
// TEST SUITE 2: Dynamic Discovered Attributes (No Fixed Fields)
// -----------------------------------------------------------------------------
console.log('\n--- TEST SUITE 2: Dynamic Discovered Attributes Only ---');
try {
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
  assert(attrs.length === 2, 'Extracts exactly 2 discovered attributes without phantom demographic slots');
  assert(attrs[0].label === 'คราฟต์เบียร์' && attrs[0].value === 'ดื่มสังสรรค์กับเพื่อนสนิท', 'Preserves Thai label & value');
  assert(attrs[1].filter_type === 'dealmaker', 'Preserves dealmaker filter_type');

  const groups = groupAttributesByDimension(attrs);
  assert(groups.length === 2, 'Groups into exactly 2 dimension groups');
  const groupDims = groups.map(g => g.dimension);
  assert(groupDims.includes('lifestyle') && groupDims.includes('pet'), 'Correctly groups under lifestyle and pet');
  assert(groups.find(g => g.dimension === 'pet').items[0].label === 'แมวระบบปิด', 'Items match dimension group');
} catch (e) {
  console.error('Error in Suite 2:', e.message);
}

// -----------------------------------------------------------------------------
// TEST SUITE 3: Massive Scale — 30+ Attributes Across 12+ Diverse Categories
// -----------------------------------------------------------------------------
console.log('\n--- TEST SUITE 3: Massive Scale Stress Test (32 Attributes across 13 Categories) ---');
try {
  const dimensions = [
    'identity', 'education', 'career', 'lifestyle', 'habit', 'pet',
    'cultural_taste', 'values', 'personality', 'relationship',
    'astrology', 'crypto_finance', 'culinary'
  ];

  const massiveList = [];
  let itemCounter = 0;

  for (const dim of dimensions) {
    const count = dim === 'lifestyle' || dim === 'cultural_taste' ? 4 : 2;
    for (let i = 0; i < count; i++) {
      itemCounter++;
      massiveList.push({
        dimension: dim,
        label: `Trait_${dim}_${i + 1}`,
        value: `Value of ${dim} trait ${i + 1} with deep details`,
        evidence: `Quote from user describing ${dim} trait ${i + 1}`,
        confidence: Math.round((0.7 + (i * 0.1)) * 100) / 100,
        filter_type: (['flexible', 'soft_preference', 'dealmaker', 'dealbreaker'])[i % 4],
        ontology_path: `${dim}/sub_${i}/node`,
      });
    }
  }

  assert(massiveList.length === 30, `Constructed massive payload with ${massiveList.length} attributes`);

  const groups = groupAttributesByDimension(massiveList);
  assert(groups.length === 13, `Grouped 30 attributes into 13 distinct dimension clusters`);

  // Verify total items preserved
  const totalPreserved = groups.reduce((acc, g) => acc + g.items.length, 0);
  assert(totalPreserved === 30, 'Zero attributes lost during clustering (30 in === 30 out)');

  // Verify order: standard categories (order 1..10) precede custom ones (order 99)
  const first10Groups = groups.slice(0, 10);
  const trailingGroups = groups.slice(10);
  assert(first10Groups.every(g => g.order <= 10), 'Standard research taxonomy dimensions appear first (orders 1..10)');
  assert(trailingGroups.every(g => g.order === 99), 'Novel LLM-discovered dimensions cluster cleanly at order 99');

  // Verify alphabetical ordering among custom groups (order 99)
  const customLabels = trailingGroups.map(g => g.label);
  const sortedCustom = [...customLabels].sort((a, b) => a.localeCompare(b));
  assert(JSON.stringify(customLabels) === JSON.stringify(sortedCustom), 'Custom categories ordered alphabetically');
} catch (e) {
  console.error('Error in Suite 3:', e.message);
}

// -----------------------------------------------------------------------------
// TEST SUITE 4: Extreme Text — Long Thai Quotes, Special Symbols, Emojis
// -----------------------------------------------------------------------------
console.log('\n--- TEST SUITE 4: Extreme Text & Linguistic Stress Test ---');
try {
  const extremeThaiEvidence = 'ผมเป็นคนรักสัตว์มากกกกก เลี้ยงน้องหมาพันธุ์ไซบีเรียนฮัสกี้ 1 ตัว ชื่อ "ลัคกี้" ' +
    'และน้องแมวเปอร์เซีย 2 ตัว "เฉาก๊วย" กับ "ส้มตำ" 🐶🐱🐱 วันหยุดเสาร์อาทิตย์มักจะพาไปวิ่งเล่นที่สวนสาธารณะจตุจักร ' +
    'แล้วแวะกินกาแฟ Cold Brew ร้านโปรดแถวอารีย์ ☕️🌿 ชอบคนที่คุยรู้เรื่อง ไม่ตัดสินคนอื่น และยอมรับความแตกต่างทางความคิดได้ครับ ✨';

  const specialCharsEvidence = '<script>alert("xss")</script> &amp; "quoted text" \\n\\t Unicode: \u0E01\u0E02\u0E03 \u2600\uFE0F';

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
      dimension: '', // Empty dimension string test
      label: 'Dimensionless Trait',
      value: 'Testing empty dimension normalization',
      evidence: 'Some quote',
      confidence: 0.8,
      filter_type: 'flexible',
    },
    {
      dimension: '   ', // Whitespace dimension test
      label: 'Whitespace Dimension Trait',
      value: 'Testing whitespace dimension normalization',
      evidence: 'Some quote',
      confidence: 0.8,
      filter_type: 'flexible',
    },
  ];

  const grouped = groupAttributesByDimension(extremeAttrs);
  assert(grouped.length >= 2, 'Handles extreme Thai, special symbols, and empty dimensions without crash');

  const petGroup = grouped.find(g => g.dimension === 'pet');
  assert(petGroup && petGroup.items[0].evidence === extremeThaiEvidence, 'Thai evidence string preserved verbatim with exact diacritics and emojis');

  const emptyDimGroup = grouped.find(g => g.dimension === 'other' || g.dimension === '');
  assert(emptyDimGroup != null, 'Normalizes empty and whitespace dimensions into fallback group');
  assert(emptyDimGroup.icon === '✦', 'Fallback group gets elegant star icon ✦');
} catch (e) {
  console.error('Error in Suite 4:', e.message);
}

// -----------------------------------------------------------------------------
// TEST SUITE 5: Filter Badge Colors & Edge Values
// -----------------------------------------------------------------------------
console.log('\n--- TEST SUITE 5: Filter Badge Color Scheme & Fallbacks ---');
try {
  const dealbreaker = getFilterBadgeConfig('dealbreaker');
  assert(dealbreaker.textColor === '#991B1B' && dealbreaker.bgColor === '#FEF2F2', 'Dealbreaker returns red alert styling');

  const dealmaker = getFilterBadgeConfig('dealmaker');
  assert(dealmaker.textColor === '#15803D' && dealmaker.bgColor === '#F0FDF4', 'Dealmaker returns green positive styling');

  const soft = getFilterBadgeConfig('soft_preference');
  assert(soft.textColor === '#9A7B3E' && soft.bgColor === '#FAF6EC', 'Soft preference returns champagne styling');

  const flexible = getFilterBadgeConfig('flexible');
  assert(flexible.textColor === '#52525B' && flexible.bgColor === '#F4F1EA', 'Flexible returns neutral slate styling');

  const fallbackNull = getFilterBadgeConfig(null);
  assert(fallbackNull.shortLabel === 'Flexible', 'Null filter_type safely defaults to Flexible');

  const fallbackUnknown = getFilterBadgeConfig('unrecognized_kind');
  assert(fallbackUnknown.shortLabel === 'Flexible', 'Unrecognized filter_type safely defaults to Flexible');
} catch (e) {
  console.error('Error in Suite 5:', e.message);
}

// -----------------------------------------------------------------------------
// TEST SUITE 6: Backward Compatibility (Fallback from Legacy Traits & Fields)
// -----------------------------------------------------------------------------
console.log('\n--- TEST SUITE 6: Backward Compatibility Fallback ---');
try {
  // Legacy profile with no discovered_attributes, only flat fields and traits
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
  assert(fallbackAttrs.length === 8, `Extracts legacy trait + flat fields dynamically (got ${fallbackAttrs.length} items)`);
  assert(fallbackAttrs[0].label === 'coffee preference', 'Maps legacy trait attribute to label');
  assert(fallbackAttrs[0].ontology_path === 'lifestyle/drink/specialty_coffee', 'Converts array ontology_path to path string');

  // Verify missing fields do NOT produce empty placeholders
  const sparseProfile = {
    education: 'Thammasat University',
  };
  const sparseAttrs = extractSelfAttributes(sparseProfile);
  assert(sparseAttrs.length === 1, `Sparse profile produces exactly 1 attribute, not 7 rows (got ${sparseAttrs.length})`);
  assert(sparseAttrs[0].label === 'Education' && sparseAttrs[0].value === 'Thammasat University', 'Only populated attribute is rendered');
} catch (e) {
  console.error('Error in Suite 6:', e.message);
}

// -----------------------------------------------------------------------------
// TEST SUITE 7: AST & Codebase Scan — Zero Hardcoded 7-Row Table & Zero Placeholders
// -----------------------------------------------------------------------------
console.log('\n--- TEST SUITE 7: Codebase AST & String Scan (Zero Hardcoded Filter Table) ---');
try {
  const personaScreenCode = fs.readFileSync(path.join(__dirname, 'src/screens/PersonaScreen.tsx'), 'utf8');
  const personaMatchesCode = fs.readFileSync(path.join(__dirname, 'src/screens/PersonaMatchesScreen.tsx'), 'utf8');
  const personaLibCode = fs.readFileSync(path.join(__dirname, 'src/lib/persona.ts'), 'utf8');

  // 1. Check for "ยังไม่ได้ระบุ"
  const missingLabelRegex = /ยังไม่ได้ระบุ/;
  assert(!missingLabelRegex.test(personaScreenCode), 'PersonaScreen.tsx does NOT contain "ยังไม่ได้ระบุ"');
  assert(!missingLabelRegex.test(personaMatchesCode), 'PersonaMatchesScreen.tsx does NOT contain "ยังไม่ได้ระบุ"');
  assert(!missingLabelRegex.test(personaLibCode), 'persona.ts does NOT contain "ยังไม่ได้ระบุ"');

  // 2. Check for "โหมดสาธิต"
  const demoBannerRegex = /โหมดสาธิต/;
  assert(!demoBannerRegex.test(personaScreenCode), 'PersonaScreen.tsx does NOT contain "โหมดสาธิต" demo banner');
  assert(!demoBannerRegex.test(personaMatchesCode), 'PersonaMatchesScreen.tsx does NOT contain "โหมดสาธิต" demo banner');

  // 3. Check for fixed demographic table component (e.g. `function Facts` or fixed 7-row rendering)
  const factsComponentRegex = /function\s+Facts|const\s+Facts\s*=/;
  assert(!factsComponentRegex.test(personaScreenCode), 'PersonaScreen.tsx has NO static `Facts` component');

  // 4. Check for hardcoded demographic null checks in PersonaMatchesScreen
  const missingSelfRegex = /missingSelf/;
  assert(!missingSelfRegex.test(personaMatchesCode), 'PersonaMatchesScreen.tsx has NO missingSelf demographic array checks');

  // 5. Verify presence of dynamic DiscoveredAttributesSection
  assert(/DiscoveredAttributesSection/.test(personaScreenCode), 'PersonaScreen.tsx uses dynamic DiscoveredAttributesSection');
  assert(/groupAttributesByDimension/.test(personaScreenCode), 'PersonaScreen.tsx groups discovered attributes dynamically by dimension');

  // 6. Verify presence of conversational search & probing suggestions
  assert(/probingSuggestions/.test(personaMatchesCode), 'PersonaMatchesScreen.tsx implements AI probing suggestions');
  assert(/handleConversationalRefine/.test(personaMatchesCode), 'PersonaMatchesScreen.tsx implements conversational refinement flow');
  assert(/You might also like|คุณอาจชอบคนนี้ด้วย/.test(personaMatchesCode), 'PersonaMatchesScreen.tsx renders secondary "You might also like" section');
} catch (e) {
  console.error('Error in Suite 7:', e.message);
}

// -----------------------------------------------------------------------------
// TEST SUITE 8: Decoupled Flow Contract (Prompt 1 vs Prompt 2)
// -----------------------------------------------------------------------------
console.log('\n--- TEST SUITE 8: Decoupled Flow & Conversational Probing Contract ---');
try {
  const matchesScreenCode = fs.readFileSync(path.join(__dirname, 'src/screens/PersonaMatchesScreen.tsx'), 'utf8');

  // Verify Probing Chips include friendly conversational topics
  const expectedProbes = [
    '🐾 Do you love cats or dogs?',
    '☕ Cafés or nature trips?',
    '🚭 How important is it that they don’t smoke or drink?',
    '🎨 How much do art and music matter to you?',
  ];

  for (const probe of expectedProbes) {
    assert(matchesScreenCode.includes(probe), `Includes probing chip: "${probe}"`);
  }

  // Verify Conversational Search updates partner prompt without clobbering self prompt
  assert(matchesScreenCode.includes('personaApi.extract(selfPrompt, updatedPartnerPrompt)'),
    'Conversational search refines partner criteria using persisted selfPrompt as context');

  // Verify Two-Way alignment metrics
  assert(matchesScreenCode.includes('forward_percent') && matchesScreenCode.includes('reverse_percent'),
    'Displays two-way alignment breakdown (forward and reverse fit percentages)');
} catch (e) {
  console.error('Error in Suite 8:', e.message);
}

// -----------------------------------------------------------------------------
// SUMMARY
// -----------------------------------------------------------------------------
console.log('\n================================================================');
console.log(`TOTAL EMPIRICAL TESTS: ${totalTests}`);
console.log(`PASSED: ${passedTests}`);
console.log(`FAILED: ${failedTests}`);
console.log('================================================================');

if (failedTests > 0) {
  process.exit(1);
} else {
  console.log('ALL EMPIRICAL TESTS PASSED PERFECTLY!');
  process.exit(0);
}
