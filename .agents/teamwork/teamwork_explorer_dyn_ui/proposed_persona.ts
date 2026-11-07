import {api} from './api';

export type AttributeFilterType = 'flexible' | 'soft_preference' | 'dealmaker' | 'dealbreaker';

export interface DiscoveredAttribute {
  dimension: string;
  label: string;
  value: string;
  evidence: string;
  confidence: number;
  filter_type: AttributeFilterType;
  ontology_path?: string;
  vibe_vector?: [number, number, number, number];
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
  // Legacy / backward-compat fields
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
  // Legacy criteria for backward compatibility
  criteria?: Criterion[];
}

export type Persona = {
  schema_version?: number;
  self_profile: SelfProfile;
  partner_preferences: PartnerPreferences;
  follow_up_questions: string[];
};

export type SavedPersona = {
  self_prompt: string;
  partner_prompt: string;
  persona: Persona;
  mode?: string;
};

export type PersonaDraft = {
  draft_id: string;
  persona: Persona;
  mode: string;
};

export type ScoreComponent = {
  direction: string;
  attribute: string;
  desired: string;
  actual?: string | null;
  status: string;
  score: number;
  weight: number;
  evidence?: string | null;
};

export type PersonaMatch = {
  profile: {
    id: string;
    display_name: string;
    education?: string | null;
    occupation?: string | null;
    country?: string | null;
    traits: string[];
  };
  match_percent: number;
  forward_percent: number;
  reverse_percent: number;
  coverage: number;
  reason: string;
  components: ScoreComponent[];
  tier: string;
  thresholds: {primary: number; also_like: number};
};

export type PersonaMatchResponse = {
  matches: PersonaMatch[];
  also_like: PersonaMatch[];
  thresholds: {primary: number; also_like: number};
  score_label: string;
  pool_size: number;
  mode?: string;
};

export const personaApi = {
  get: () => api<SavedPersona>('/v2/persona'),
  extract: (self_prompt: string, partner_prompt: string) =>
    api<PersonaDraft>('/v2/persona/extract', 'POST', {
      self_prompt,
      partner_prompt,
      adult_confirmed: true,
    }),
  confirm: (draft_id: string) => api<SavedPersona>('/v2/persona/confirm', 'POST', {draft_id}),
  matches: () => api<PersonaMatchResponse>('/v2/matches', 'POST', {}),
};

// Fallback dictionary for legacy raw keys only
export const attributeLabels: Record<string, string> = {
  display_name: 'ชื่อที่ใช้', age: 'อายุ', gender: 'เพศ', country: 'ประเทศ',
  education: 'การศึกษา', occupation: 'งานที่ทำ', mbti: 'MBTI ที่บอกไว้',
  pet_affinity: 'สัตว์เลี้ยง', smoking: 'การสูบบุหรี่', drinking: 'การดื่ม',
  relationship_goal: 'ความสัมพันธ์ที่มองหา', hobby: 'ความสนใจ',
  hobbies: 'ความสนใจ', values: 'สิ่งที่ให้ความสำคัญ', personality: 'บุคลิกที่บอกไว้',
};

export const attributeLabel = (key: string) => attributeLabels[key] || key.replace(/_/g, ' ');
export const errorText = (error: unknown) => error instanceof Error ? error.message : 'เกิดข้อผิดพลาด กรุณาลองอีกครั้ง';
export const isMissingPersona = (error: unknown) => /not found|404|persona.*not|complete.*persona|no.*persona|tell us about|yourself first/i.test(errorText(error));
export const percentage = (value: number) => Number.isFinite(value) ? `${Math.round(Math.max(0, Math.min(100, value)))}%` : '—';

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
