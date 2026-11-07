# Handoff Report: Mobile Dynamic Discovered Attributes UI Architecture

**Author**: explorer_dyn_ui (Role: Mobile Dynamic Discovered Attributes UI Explorer)  
**Date**: 2026-11-06T07:53:00Z  
**Status**: Ready for Implementation  
**Working Directory**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_dyn_ui/`

---

## 1. Observation

### 1.1 Direct Codebase Audit of Existing Files

1. **`mobile/src/lib/persona.ts` (lines 19–33, lines 90–97)**:
   - Lines 21–30 hardcode a static 7-field demographic object inside `self_profile`:
     ```ts
     export type Persona = {
       schema_version?: number;
       self_profile: {
         display_name?: string | null;
         age?: number | null;
         gender?: string | null;
         country?: string | null;
         education?: string | null;
         occupation?: string | null;
         mbti?: string | null;
         traits: EvidenceTrait[];
       };
       partner_preferences: {criteria: Criterion[]};
       follow_up_questions: string[];
     };
     ```
   - Lines 90–96 define a closed dictionary of 15 static Thai string keys:
     ```ts
     export const attributeLabels: Record<string, string> = {
       display_name: 'ชื่อที่ใช้', age: 'อายุ', gender: 'เพศ', country: 'ประเทศ',
       education: 'การศึกษา', occupation: 'งานที่ทำ', mbti: 'MBTI ที่บอกไว้',
       pet_affinity: 'สัตว์เลี้ยง', smoking: 'การสูบบุหรี่', drinking: 'การดื่ม',
       relationship_goal: 'ความสัมพันธ์ที่มองหา', hobby: 'ความสนใจ',
       hobbies: 'ความสนใจ', values: 'สิ่งที่ให้ความสำคัญ', personality: 'บุคลิกที่บอกไว้',
     };
     ```
   - Missing: No `DiscoveredAttribute` type with `dimension`, open-ended `label`, `evidence`, `confidence`, `filter_type` (`flexible` | `soft_preference` | `dealmaker` | `dealbreaker`), `ontology_path`, and `vibe_vector`.

2. **`mobile/src/screens/PersonaScreen.tsx` (lines 88–106, lines 118–120)**:
   - Line 88 renders the offensive demo banner:
     ```tsx
     {draft?.mode.includes('demo') && <Text style={s.demo}>โหมดสาธิต · ตัวสกัดข้อมูลแบบจำกัด</Text>}
     ```
   - Line 89 renders the fixed demographic card via `Facts`:
     ```tsx
     <View style={ui.card}>
       <Text style={s.cardEyebrow}>ตัวคุณ · สิ่งที่เล่าไว้</Text>
       <Facts persona={persona}/>
     ...
     ```
   - Lines 98–102 iterate over the 7 hardcoded slots and force `"ยังไม่ได้ระบุ"` whenever a field is empty:
     ```tsx
     function Facts({persona}: {persona: Persona}) {
       const profile = persona.self_profile;
       const entries: [string, string | number | null | undefined][] = [
         ['display_name', profile.display_name], ['age', profile.age],
         ['gender', profile.gender], ['country', profile.country],
         ['education', profile.education], ['occupation', profile.occupation],
         ['mbti', profile.mbti]
       ];
       return <View>{entries.map(([key, value]) => (
         <View key={key} style={s.fact}>
           <Text style={s.factLabel}>{attributeLabel(key)}</Text>
           <Text style={[s.factValue, (value === undefined || value === null || value === '') && s.unknown]}>
             {value === undefined || value === null || value === '' ? 'ยังไม่ได้ระบุ' : String(value)}
           </Text>
         </View>
       ))}</View>;
     }
     ```
   - Line 90 & lines 103–106 render partner preferences strictly from `Criterion[]` with only hard/soft binary badge, failing to support 4-tier filter types (`dealbreaker`, `dealmaker`, `soft_preference`, `flexible`) or dimensional grouping.
   - Line 92 displays:
     ```tsx
     <Text style={s.note}>ข้อมูลที่ไม่ได้เล่าจะคงเป็น “ยังไม่ทราบ” เราไม่เติมข้อเท็จจริงแทนคุณ</Text>
     ```
     which codifies the expectation of "unknown/empty" placeholders instead of hiding unmentioned attributes.

3. **`mobile/src/screens/PersonaMatchesScreen.tsx` (lines 26–32, line 43, line 49)**:
   - Lines 26–32 hardcode demographic checks on the matches screen:
     ```tsx
     const profile = saved.persona.self_profile;
     setMissingSelf([
       profile.age == null ? 'อายุ' : '',
       profile.country == null ? 'ประเทศ' : '',
       profile.gender == null ? 'เพศ' : '',
     ].filter(Boolean));
     ```
   - Line 43 renders:
     ```tsx
     {response.mode?.includes('demo') && <Text style={s.demo}>โหมดสาธิต · ยังไม่ได้ใช้โมเดลภายนอก</Text>}
     ```
   - Line 49 displays:
     ```tsx
     {!!missingSelf.length && <Text style={s.methodText}>เรื่องราวของคุณยังไม่ได้ระบุ {missingSelf.join(' / ')} ซึ่งอีกฝ่ายอาจกำหนดเป็นเงื่อนไข “ต้องตรง” ระบบจึงยังยืนยันให้ไม่ได้ — เพิ่มข้อมูลนี้แล้วค้นหาอีกครั้ง</Text>}
     ```
     This forces the user to see complaints about unmentioned `age`, `country`, and `gender`.

---

## 2. Logic Chain

1. **User Anger Cause**: The user stated:
   > "ตอนนี้ทุกอย่างห้าม Hardcode fillter !!! มันต้องมาจาก LLM Extraction user เห็นไหมว่าตอนนี้มัน Filler โง่ๆ แล้ว รูปที่สอง มันจะต้องไม่ฟิคหัวข้อ มันจะขึ้นตามที่ agent มันเห็นจาก user stories เท่านั้น!!! ทั้งตัวตน user และ คนที่มันต้องการหา!!!! มันต้องไม่ Hardcode map !!"
   
   Direct cause: The UI literally instantiated a 7-row table (`display_name`, `age`, `gender`, `country`, `education`, `occupation`, `mbti`) with 6 of the 7 rows displaying `"ยังไม่ได้ระบุ"`, while the demo keyword extractor jammed mixed text into `education = "จุฬา กินเหล้าหนักๆ"`.

2. **Schema Incompatibility**: The current TypeScript types in `persona.ts` do not recognize `DiscoveredAttribute`. The backend is refactoring to an open-ended generic array `discovered_attributes: Vec<DiscoveredAttribute>` across both `self_profile` and `partner_preferences`. The mobile types must mirror this structure precisely so that attributes flow directly from LLM JSON to the view without client-side loss or translation into rigid legacy keys.

3. **Dynamic Presentation Model**:
   - Discard the fixed 7-row table `Facts` and all `"ยังไม่ได้ระบุ"` placeholders entirely.
   - If an attribute was not mentioned in the story, **zero** elements are rendered for it.
   - For attributes that *were* discovered by the LLM:
     - Group dynamically by the LLM-provided `dimension` (e.g. `identity`, `education`, `career`, `lifestyle`, `habit`, `pet`, `cultural_taste`, `values`, `personality`, `relationship`).
     - Render each attribute in an editorial card containing:
       - LLM Thai label (`label`) + Extracted value (`value`)
       - Filter type badge (`dealbreaker` [Red], `dealmaker` [Green], `soft_preference` [Champagne], `flexible` [Slate])
       - Confidence pill (`มั่นใจ 95%`)
       - Verbatim quoted evidence span (`“{attribute.evidence}”`)
       - Optional ontology path chip (`🏷 {attribute.ontology_path}`)
   - Remove the `"โหมดสาธิต · ตัวสกัดข้อมูลแบบจำกัด"` banner in `PersonaScreen.tsx` and `"โหมดสาธิต · ยังไม่ได้ใช้โมเดลภายนอก"` in `PersonaMatchesScreen.tsx`.

4. **Zero-Breakage Backward Compatibility**:
   - Ensure the UI normalizer functions (`extractSelfAttributes`, `extractPartnerAttributes`) handle live `discovered_attributes` directly, while gracefully falling back to legacy `traits` and non-empty legacy strings if older fixtures or responses are loaded during migration.

---

## 3. Caveats

- **External Model Dependency**: When live LLM extraction is run (OpenAI or Gemini AI Studio), the extracted dimensions and labels are produced directly by the model in Thai/English. The UI must handle arbitrary dimension strings gracefully (fallback icon `✦` and auto-capitalized label), not crash if the model produces a novel dimension like `astrology` or `finance`.
- **Empty Story Edge Case**: If a user submits completely empty or uninterpretable text, the UI must display a helpful editorial guidance note ("ยังไม่พบรายละเอียดที่สกัดได้จากเรื่องราวของคุณ ลองเล่าเพิ่มเติม..."), NEVER fallback to empty placeholder rows.
- **Scope Boundary**: As an Explorer, this report contains the complete architectural proposal, TypeScript types, and code diffs. Implementation should be carried out by the assigned Worker.

---

## 4. Conclusion & Proposed Architecture

### 4.1 Type Definitions (`mobile/src/lib/persona.ts`)

```ts
export type AttributeFilterType = 'flexible' | 'soft_preference' | 'dealmaker' | 'dealbreaker';

export interface DiscoveredAttribute {
  dimension: string;        // e.g. "lifestyle", "education", "values", "pet", "habit", "cultural_taste"
  label: string;            // e.g. "สถาบันการศึกษา", "สัตว์เลี้ยง", "การดื่มแอลกอฮอล์" (LLM Thai label)
  value: string;            // e.g. "จุฬาลงกรณ์มหาวิทยาลัย", "แมว 2 ตัว", "ดื่มหนักสังสรรค์"
  evidence: string;         // verbatim quote from source prompt
  confidence: number;       // 0.0 .. 1.0
  filter_type: AttributeFilterType;
  ontology_path?: string;   // e.g. "lifestyle/social/drinking"
  vibe_vector?: [number, number, number, number]; // continuous 4D cultural disposition
}

export type EvidenceTrait = {
  attribute: string;
  value: string;
  evidence: string;
  confidence: number;
  ontology_path: string[];
};

export type Criterion = {
  attribute: string;
  value: string;
  kind: 'hard' | 'soft';
  weight: number;
  evidence: string;
  min?: number | null;
  max?: number | null;
};

export interface SelfProfile {
  // Primary dynamic discovered attributes from LLM
  discovered_attributes?: DiscoveredAttribute[];
  // Legacy fields for backward compatibility only
  traits?: EvidenceTrait[];
  display_name?: string | null;
  age?: number | null;
  gender?: string | null;
  country?: string | null;
  education?: string | null;
  occupation?: string | null;
  mbti?: string | null;
}

export interface PartnerPreferences {
  // Primary dynamic discovered attributes from LLM
  discovered_attributes?: DiscoveredAttribute[];
  // Legacy criteria for backward compatibility only
  criteria?: Criterion[];
}

export type Persona = {
  schema_version?: number;
  self_profile: SelfProfile;
  partner_preferences: PartnerPreferences;
  follow_up_questions: string[];
};
```

### 4.2 Dimension & Filter Metadata Helper Utilities (`mobile/src/lib/persona.ts`)

```ts
export interface DimensionMeta {
  label: string;
  icon: string;
  order: number;
}

export const DIMENSION_METADATA: Record<string, DimensionMeta> = {
  identity: {label: 'ตัวตนและพื้นฐาน', icon: '👤', order: 1},
  demographics: {label: 'ตัวตนและพื้นฐาน', icon: '👤', order: 1},
  basic: {label: 'ข้อมูลพื้นฐาน', icon: '👤', order: 1},
  education: {label: 'การศึกษา', icon: '🎓', order: 2},
  career: {label: 'การงานและอาชีพ', icon: '💼', order: 3},
  occupation: {label: 'การงานและอาชีพ', icon: '💼', order: 3},
  work: {label: 'การงานและอาชีพ', icon: '💼', order: 3},
  lifestyle: {label: 'ไลฟ์สไตล์และกิจกรรม', icon: '🌿', order: 4},
  habit: {label: 'พฤติกรรมและการใช้ชีวิต', icon: '☕', order: 5},
  habits: {label: 'พฤติกรรมและการใช้ชีวิต', icon: '☕', order: 5},
  pet: {label: 'สัตว์เลี้ยง', icon: '🐾', order: 6},
  pets: {label: 'สัตว์เลี้ยง', icon: '🐾', order: 6},
  cultural_taste: {label: 'รสนิยมและความชอบ', icon: '🎨', order: 7},
  taste: {label: 'รสนิยมและความชอบ', icon: '🎨', order: 7},
  values: {label: 'ค่านิยมและสิ่งสำคัญ', icon: '🧭', order: 8},
  worldview: {label: 'ค่านิยมและสิ่งสำคัญ', icon: '🧭', order: 8},
  personality: {label: 'บุคลิกและลักษณะนิสัย', icon: '✨', order: 9},
  psychometrics: {label: 'บุคลิกและลักษณะนิสัย', icon: '✨', order: 9},
  relationship: {label: 'ความสัมพันธ์ที่มองหา', icon: '🤍', order: 10},
  dating_intent: {label: 'ความสัมพันธ์ที่มองหา', icon: '🤍', order: 10},
};

export function getDimensionMeta(dimension: string): DimensionMeta {
  const norm = (dimension || '').toLowerCase().trim();
  if (DIMENSION_METADATA[norm]) return DIMENSION_METADATA[norm];
  const formatted = norm ? norm.charAt(0).toUpperCase() + norm.slice(1).replace(/_/g, ' ') : 'เรื่องอื่น ๆ';
  return {label: formatted, icon: '✦', order: 99};
}

export interface DimensionGroup {
  dimension: string;
  label: string;
  icon: string;
  order: number;
  items: DiscoveredAttribute[];
}

export function groupAttributesByDimension(attributes: DiscoveredAttribute[]): DimensionGroup[] {
  const groups: Record<string, DiscoveredAttribute[]> = {};
  for (const attr of attributes) {
    const dim = (attr.dimension || 'other').toLowerCase().trim();
    if (!groups[dim]) groups[dim] = [];
    groups[dim].push(attr);
  }
  return Object.entries(groups)
    .map(([dim, items]) => {
      const meta = getDimensionMeta(dim);
      return {dimension: dim, label: meta.label, icon: meta.icon, order: meta.order, items};
    })
    .sort((a, b) => a.order - b.order || a.label.localeCompare(b.label));
}

export function extractSelfAttributes(selfProfile?: SelfProfile | null): DiscoveredAttribute[] {
  if (!selfProfile) return [];
  if (Array.isArray(selfProfile.discovered_attributes) && selfProfile.discovered_attributes.length > 0) {
    return selfProfile.discovered_attributes;
  }
  const list: DiscoveredAttribute[] = [];
  if (Array.isArray(selfProfile.traits)) {
    for (const t of selfProfile.traits) {
      list.push({
        dimension: inferDimensionFromAttribute(t.attribute),
        label: attributeLabel(t.attribute),
        value: t.value,
        evidence: t.evidence || '',
        confidence: t.confidence ?? 0.9,
        filter_type: 'flexible',
        ontology_path: Array.isArray(t.ontology_path) ? t.ontology_path.join('/') : undefined,
      });
    }
  }
  const flatFields: Array<keyof Omit<SelfProfile, 'discovered_attributes' | 'traits'>> = [
    'education', 'occupation', 'mbti', 'gender', 'country', 'age', 'display_name'
  ];
  for (const field of flatFields) {
    const val = selfProfile[field];
    if (val !== undefined && val !== null && String(val).trim() !== '') {
      const lbl = attributeLabel(field);
      if (!list.some(item => item.label === lbl || item.dimension === field)) {
        list.push({
          dimension: inferDimensionFromAttribute(field),
          label: lbl,
          value: String(val),
          evidence: '',
          confidence: 0.9,
          filter_type: 'flexible',
        });
      }
    }
  }
  return list;
}

export function extractPartnerAttributes(prefs?: PartnerPreferences | null): DiscoveredAttribute[] {
  if (!prefs) return [];
  if (Array.isArray(prefs.discovered_attributes) && prefs.discovered_attributes.length > 0) {
    return prefs.discovered_attributes;
  }
  if (Array.isArray(prefs.criteria)) {
    return prefs.criteria.map(c => ({
      dimension: inferDimensionFromAttribute(c.attribute),
      label: attributeLabel(c.attribute),
      value: c.value + (c.min != null || c.max != null ? ` (${c.min ?? '…'}–${c.max ?? '…'})` : ''),
      evidence: c.evidence || '',
      confidence: 0.9,
      filter_type: c.kind === 'hard' ? 'dealbreaker' : 'soft_preference',
    }));
  }
  return [];
}

export function inferDimensionFromAttribute(attr: string): string {
  const norm = attr.toLowerCase();
  if (/education|degree|university|school|study/i.test(norm)) return 'education';
  if (/occupation|job|career|work|profession/i.test(norm)) return 'career';
  if (/age|gender|country|location|city|display_name|name/i.test(norm)) return 'identity';
  if (/pet|cat|dog|animal/i.test(norm)) return 'pet';
  if (/drink|smoke|diet|sleep|habit/i.test(norm)) return 'habit';
  if (/hobby|hobbies|music|movie|art|taste|book/i.test(norm)) return 'cultural_taste';
  if (/value|moral|religion|belief|philosophy/i.test(norm)) return 'values';
  if (/mbti|personality|trait|energy|introvert|extrovert/i.test(norm)) return 'personality';
  if (/relation|marriage|dating|partner/i.test(norm)) return 'relationship';
  return 'lifestyle';
}

export interface FilterBadgeConfig {
  label: string;
  shortLabel: string;
  bgColor: string;
  borderColor: string;
  textColor: string;
}

export function getFilterBadgeConfig(filterType?: AttributeFilterType | null): FilterBadgeConfig {
  switch (filterType) {
    case 'dealbreaker':
      return {
        label: 'เงื่อนไขเด็ดขาด · Dealbreaker',
        shortLabel: 'ต้องตรง (Dealbreaker)',
        bgColor: '#FEF2F2',
        borderColor: '#FECACA',
        textColor: '#991B1B',
      };
    case 'dealmaker':
      return {
        label: 'จุดสำคัญมาก · Dealmaker',
        shortLabel: 'อยากให้มี (Dealmaker)',
        bgColor: '#F0FDF4',
        borderColor: '#BBF7D0',
        textColor: '#15803D',
      };
    case 'soft_preference':
      return {
        label: 'ความชอบ · Soft Preference',
        shortLabel: 'ความชอบ',
        bgColor: '#FAF6EC',
        borderColor: '#E6DEC8',
        textColor: '#9A7B3E',
      };
    case 'flexible':
    default:
      return {
        label: 'ยืดหยุ่น · Flexible',
        shortLabel: 'ยืดหยุ่น',
        bgColor: '#F4F1EA',
        borderColor: '#E6E2DA',
        textColor: '#52525B',
      };
  }
}
```

### 4.3 Component Implementation (`mobile/src/screens/PersonaScreen.tsx`)

Replace the review step (Step 2) and eliminate `Facts`:

```tsx
// Inside PersonaScreen step === 2:
{step === 2 && persona && (
  <View>
    <View style={s.reviewHeader}>
      <Text style={ui.title}>เราเข้าใจคุณแบบนี้</Text>
      <Text style={ui.subtitle}>
        สิ่งที่เราสกัดได้จากเรื่องราวของคุณ ตรวจสอบว่าความหมายตรงกับที่ตั้งใจไหม ถ้ายังไม่ใช่ กลับไปแก้เรื่องราวแล้วให้เราอ่านใหม่ได้
      </Text>
    </View>

    {/* 1. Self Discovered Attributes Card */}
    <View style={ui.card}>
      <Text style={s.cardEyebrow}>ตัวคุณ · สิ่งที่เล่าไว้</Text>
      <DiscoveredAttributesSection
        attributes={extractSelfAttributes(persona.self_profile)}
        showFilterBadge={false}
        emptyText="ยังไม่พบรายละเอียดที่สกัดได้จากเรื่องราวของคุณ ลองเล่าเพิ่มเติมเกี่ยวกับตัวคุณ เช่น ไลฟ์สไตล์ การศึกษา หรือสัตว์เลี้ยง"
      />
      <Pressable accessibilityRole="button" accessibilityLabel="Edit about you" style={s.linkButton} onPress={() => edit(0)}>
        <Text style={s.link}>แก้เรื่องของคุณ</Text>
      </Pressable>
    </View>

    {/* 2. Partner Preferences Discovered Attributes Card */}
    <View style={ui.card}>
      <Text style={s.cardEyebrow}>คนที่อยากเจอ · สิ่งที่ให้ความสำคัญ</Text>
      <DiscoveredAttributesSection
        attributes={extractPartnerAttributes(persona.partner_preferences)}
        showFilterBadge={true}
        emptyText="ยังไม่มีเงื่อนไขที่ยืนยันได้จากเรื่องนี้ ลองบอกสิ่งที่ชอบ หรือสิ่งที่ไม่ชอบเพิ่มเติมได้"
      />
      <Pressable accessibilityRole="button" accessibilityLabel="Edit ideal person" style={s.linkButton} onPress={() => edit(1)}>
        <Text style={s.link}>แก้เรื่องคนที่อยากเจอ</Text>
      </Pressable>
    </View>

    {/* 3. Follow-up Clarification Questions */}
    {!!persona.follow_up_questions?.length && (
      <View style={[ui.card, s.followup]}>
        <Text style={s.itemTitle}>ถ้าอยากให้รู้จักคุณอีกนิด</Text>
        <Text style={s.note}>ไม่จำเป็นต้องตอบตอนนี้ เพิ่มคำตอบลงในเรื่องราวเมื่อพร้อมได้เลย</Text>
        {persona.follow_up_questions.slice(0, 2).map((question, index) => (
          <Text key={index} style={s.question}>↳ {question}</Text>
        ))}
      </View>
    )}

    <Text style={s.note}>เราแสดงเฉพาะสิ่งที่คุณเล่าไว้ในเรื่องราว และไม่คาดเดาข้อมูลที่คุณไม่ได้บอก</Text>

    <Pressable
      accessibilityRole="button"
      accessibilityLabel="Confirm and find matches"
      disabled={busy}
      style={[ui.button, busy && s.disabled]}
      onPress={() => void confirm()}
    >
      {busy ? (
        <ActivityIndicator color={colors.white} />
      ) : (
        <Text style={ui.buttonText}>
          {draft ? 'ยืนยันความเข้าใจ แล้วค้นหาคนที่ใช่ →' : 'ค้นหาจากเรื่องราวนี้ →'}
        </Text>
      )}
    </Pressable>
  </View>
)}
```

#### New Sub-Components in `PersonaScreen.tsx`:

```tsx
function DiscoveredAttributesSection({
  attributes,
  showFilterBadge = false,
  emptyText,
}: {
  attributes: DiscoveredAttribute[];
  showFilterBadge?: boolean;
  emptyText: string;
}) {
  if (!attributes || attributes.length === 0) {
    return (
      <View style={s.emptyBox}>
        <Text style={s.emptyNote}>{emptyText}</Text>
      </View>
    );
  }

  const groups = groupAttributesByDimension(attributes);

  return (
    <View style={s.attributeGroups}>
      {groups.map(group => (
        <View key={group.dimension} style={s.dimGroup}>
          <View style={s.dimHeader}>
            <Text style={s.dimIcon}>{group.icon}</Text>
            <Text style={s.dimTitle}>{group.label}</Text>
            <View style={s.dimCountBadge}>
              <Text style={s.dimCountText}>{group.items.length}</Text>
            </View>
          </View>
          <View style={s.dimCardsList}>
            {group.items.map((attr, idx) => (
              <DiscoveredCard
                key={`${attr.dimension}-${attr.label}-${idx}`}
                attribute={attr}
                showFilterBadge={showFilterBadge}
              />
            ))}
          </View>
        </View>
      ))}
    </View>
  );
}

function DiscoveredCard({
  attribute,
  showFilterBadge = false,
}: {
  attribute: DiscoveredAttribute;
  showFilterBadge?: boolean;
}) {
  const filterCfg = getFilterBadgeConfig(attribute.filter_type);
  const confidencePercent = Math.round(
    Math.max(0, Math.min(1, attribute.confidence || 0.9)) * 100
  );

  return (
    <View style={s.attrCard}>
      <View style={s.attrTopRow}>
        <View style={s.attrLabelCol}>
          <Text style={s.attrLabel}>{attribute.label}</Text>
          <Text style={s.attrValue}>{attribute.value}</Text>
        </View>
        <View style={s.attrBadges}>
          {showFilterBadge && (
            <View
              style={[
                s.filterBadge,
                {backgroundColor: filterCfg.bgColor, borderColor: filterCfg.borderColor},
              ]}
            >
              <Text style={[s.filterBadgeText, {color: filterCfg.textColor}]}>
                {filterCfg.shortLabel}
              </Text>
            </View>
          )}
          {confidencePercent > 0 && (
            <View style={s.confidencePill}>
              <Text style={s.confidenceText}>มั่นใจ {confidencePercent}%</Text>
            </View>
          )}
        </View>
      </View>

      {!!attribute.evidence && (
        <View style={s.evidenceRow}>
          <Text style={s.evidenceQuote}>“{attribute.evidence}”</Text>
        </View>
      )}

      {!!attribute.ontology_path && (
        <View style={s.metaRow}>
          <Text style={s.ontologyText}>🏷 {attribute.ontology_path}</Text>
        </View>
      )}
    </View>
  );
}
```

### 4.4 Match Screen Updates (`mobile/src/screens/PersonaMatchesScreen.tsx`)

1. **Remove demo banner**:
   Delete `{response.mode?.includes('demo') && <Text style={s.demo}>โหมดสาธิต · ยังไม่ได้ใช้โมเดลภายนอก</Text>}`.
2. **Remove static demographic null checks**:
   Delete `setMissingSelf(...)` and the hardcoded message `เรื่องราวของคุณยังไม่ได้ระบุ อายุ / ประเทศ / เพศ`.
   The empty state simply guides the user:
   ```tsx
   {!response.matches.length && (
     <View style={ui.card}>
       <Text style={s.emptyTitle}>ยังไม่เจอคนที่ถึงเกณฑ์นี้</Text>
       <Text style={s.methodText}>
         เราไม่ลดเงื่อนไขจำเป็นแทนคุณ ลองกลับมาใหม่เมื่อมีเรื่องราวเพิ่มเติม หรือปรับสิ่งที่คุณให้ความสำคัญด้วยตัวเอง
       </Text>
     </View>
   )}
   ```

---

## 5. Verification Method

To verify these changes independently:

1. **Static Typing & Compilation**:
   ```bash
   cd mobile && npm run typecheck
   ```
   Must pass with zero TypeScript errors.

2. **UI Visual Audit**:
   - Step 3 review screen (`เช็กความเข้าใจ`):
     - Assert that the 7 fixed rows (`ชื่อที่ใช้`, `อายุ`, `เพศ`, `ประเทศ`, `การศึกษา`, `งานที่ทำ`, `MBTI ที่บอกไว้`) are completely gone.
     - Assert that no occurrences of `"ยังไม่ได้ระบุ"` appear anywhere on the screen.
     - Assert that attributes extracted from the story (e.g. `ดื่มแอลกอฮอล์ · ดื่มหนักสังสรรค์`, `สัตว์เลี้ยง · แมว 2 ตัว`, `สถาบันการศึกษา · จุฬาลงกรณ์มหาวิทยาลัย`) appear grouped under dimension headers (`🌿 ไลฟ์สไตล์และกิจกรรม`, `🐾 สัตว์เลี้ยง`, `🎓 การศึกษา`).
     - Assert that verbatim quotes (e.g. `“กินเหล้าหนักๆ”`, `“จบจุฬา”`) appear in evidence quote blocks under each card.
     - Assert that partner preference cards display colored filter type badges (`ต้องตรง (Dealbreaker)`, `อยากให้มี (Dealmaker)`, `ความชอบ`, `ยืดหยุ่น`).
     - Assert that the demo banner `"โหมดสาธิต · ตัวสกัดข้อมูลแบบจำกัด"` is absent.

3. **Invalidation Conditions**:
   - If any view renders a hardcoded list of demographic labels regardless of story contents, this architecture is violated.
   - If any view displays `"ยังไม่ได้ระบุ"` for unmentioned fields, this architecture is violated.
   - If the banner `"โหมดสาธิต"` appears during live or mocked extraction review, this architecture is violated.
