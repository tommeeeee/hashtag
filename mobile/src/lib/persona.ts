import {api} from './api';
import type {MbtiType} from './api';
import type {Photo} from './media';

export type AttributeFilterType = 'flexible' | 'soft_preference' | 'dealmaker' | 'dealbreaker';

export interface DiscoveredAttribute {
  dimension: string;        // e.g. "lifestyle", "education", "values", "pet", "habit", "cultural_taste"
  label: string;            // e.g. "University", "Pets", "Drinking" (label from the LLM)
  value: string;            // e.g. "Chulalongkorn University", "2 cats", "Social drinker"
  evidence: string;         // verbatim quote from source prompt
  confidence: number;       // 0.0 .. 1.0
  filter_type: AttributeFilterType;
  ontology_path?: string;   // e.g. "lifestyle/social/drinking"
  vibe_vector?: [number, number, number, number]; // continuous 4D cultural disposition
  research_tag?: string;    // e.g. "bourdieu_habitus", "schwartz_hedonism", "hexaco_extraversion"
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
  analysis?: {
    self_summary: string;
    partner_summary: string;
    personality_observations: {
      trait_key: string;
      interpretation: string;
      basis: 'explicit' | 'inferred';
      uncertainty: 'low' | 'medium' | 'high';
      evidence: string[];
      alternative_explanation: string;
    }[];
    unknowns: string[];
    observations_reviewed: boolean;
    provenance?: {mode: string; model: string; schema_version: string; processed_at: string};
  } | null;
};

export type MatchFacts = {
  monthly_thb: number | null;
  university: string;
  interests: string[];
  look: string;
};

export type SavedPersona = {
  match_facts?: MatchFacts | null;
  birth_chart_summary?: string;
  self_prompt: string;
  partner_prompt: string;
  persona: Persona;
  mode?: string;
  identity?: {
    first_name: string;
    last_name: string;
    age: number | null;
    location: string;
    current_activity: string;
  };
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

export type SharedAttribute = {
  kind: string;
  attribute: string;
  value: string;
};

export type ExplanationEntry = {
  label: string;
  text: string;
};

export type MatchExplanation = {
  summary: string;
  score_note: string;
  shared: ExplanationEntry[];
  you_to_them: ExplanationEntry[];
  them_to_you: ExplanationEntry[];
  differences: ExplanationEntry[];
  unknowns: ExplanationEntry[];
  birth_chart?: ExplanationEntry | null;
};

export type PersonaMatch = {
  profile: {
    id: string;
    display_name: string;
    education?: string | null;
    occupation?: string | null;
    country?: string | null;
    traits: string[];
    photos?: Photo[];
    mbti_type?: MbtiType;
  };
  match_percent: number | null;
  forward_percent: number;
  reverse_percent: number | null;
  assessment_mode?: 'reciprocal' | 'one_sided' | 'eligibility_only';
  ranking_available?: boolean;
  coverage: number;
  reason: string;
  components: ScoreComponent[];
  tier: string;
  thresholds: {primary: number; also_like: number};
  shared_attributes?: SharedAttribute[];
  match_explanation?: MatchExplanation;
};

export type PersonaMatchResponse = {
  matches: PersonaMatch[];
  also_like: PersonaMatch[];
  thresholds: {primary: number; also_like: number};
  score_label: string;
  pool_size: number;
  search_limited?: boolean;
  mode?: string;
  search_id?: string;
  match_history_queued?: boolean;
};

// Flat view-model over PersonaMatch: the backend nests identity under `profile`,
// while chat cards consume top-level user_id/display_name/score/photos.
export type NormalizedMatch = PersonaMatch & {
  user_id: string;
  display_name: string;
  score: number;
  photos?: Photo[];
  bio?: string;
  why_matched?: string[];
};

export type NormalizedMatchResponse = Omit<PersonaMatchResponse, 'matches' | 'also_like'> & {
  matches: NormalizedMatch[];
  also_like: NormalizedMatch[];
};

export function normalizePersonaMatch(raw: PersonaMatch): NormalizedMatch {
  const partial = raw as Partial<NormalizedMatch> & PersonaMatch;
  const profile = raw.profile;
  const userId = partial.user_id || profile?.id || '';
  const photos = partial.photos ?? profile?.photos;
  const displayName = partial.display_name || profile?.display_name || `Member ${userId.slice(0, 6)}`;
  const score = typeof partial.score === 'number' ? partial.score : (raw.match_percent ?? 0);
  const whyMatched = partial.why_matched
    ?? (raw.match_explanation
      ? [...(raw.match_explanation.birth_chart ? [raw.match_explanation.birth_chart] : []), ...(raw.match_explanation.shared || []), ...(raw.match_explanation.you_to_them || [])]
          .map((entry) => entry.text || entry.label)
          .filter(Boolean)
      : undefined)
    ?? (raw.shared_attributes || []).map((attr) => `${attributeLabel(attr.attribute)}: ${attr.value}`);
  const bio = partial.bio
    || [profile?.occupation, profile?.country].filter(Boolean).join(' · ')
    || undefined;
  return {...raw, user_id: userId, display_name: displayName, score, photos, bio, why_matched: whyMatched};
}

export type MatchHistoryItem = PersonaMatch & {
  id: string;
  search_id: string;
  candidate_id: string;
  matched_at: string;
  interest_required: boolean;
};

export type MatchHistoryResponse = {
  language: 'en' | 'th';
  title: string;
  empty_text: string;
  note: string;
  count: number;
  items: MatchHistoryItem[];
};

export type MatchInsight = {
  kind: string;
  attribute: string;
  value: string;
  people: number;
  title: string;
  text: string;
};

export type MatchInsightsResponse = {
  language: 'en' | 'th';
  period: 'week';
  week_start: string;
  week_end: string;
  timezone: string;
  title: string;
  headline: string;
  summary: string;
  empty_text: string;
  note: string;
  matched_people: number;
  impression_count: number;
  interest_required: boolean;
  insights: MatchInsight[];
};

export type MatchLanguage = 'en' | 'th';

export const personaApi = {
  get: () => api<SavedPersona>('/v2/persona'),
  extract: (self_prompt: string, partner_prompt: string = '', identity?: NonNullable<SavedPersona['identity']>) =>
    api<PersonaDraft>('/v2/persona/extract', 'POST', {
      self_prompt,
      partner_prompt,
      adult_confirmed: true,
      ...(identity ? {identity} : {}),
    }),
  confirm: (draft_id: string, accept_personality_observations = false) => api<SavedPersona>('/v2/persona/confirm', 'POST', {draft_id, accept_personality_observations}),
  matches: async (prompt?: string, exclude?: string[]): Promise<NormalizedMatchResponse> => {
    const body: Record<string, unknown> = {};
    if (prompt) body.prompt = prompt;
    if (exclude && exclude.length) body.exclude = exclude;
    const res = await api<PersonaMatchResponse>('/v2/matches', 'POST', body);
    return {
      ...res,
      matches: (res.matches || []).map(normalizePersonaMatch),
      also_like: (res.also_like || []).map(normalizePersonaMatch),
    };
  },
  history: (lang: MatchLanguage = 'en', limit = 50) =>
    api<MatchHistoryResponse>(`/v2/match-history?lang=${lang}&limit=${limit}`),
  insights: (lang: MatchLanguage = 'en') =>
    api<MatchInsightsResponse>(`/v2/match-insights?period=week&lang=${lang}`),
  agentChat: (
    message: string,
    history: { role: string; content: string }[] = [],
  ): Promise<AgentChatResponse> =>
    api<AgentChatResponse>('/v2/agent/chat', 'POST', {message, history}),
};

export interface AgentChatResponse {
  reply: string;
  partner_prompt: string;
  prompt_updated?: boolean;
  people?: PersonaMatch[];
  display_name: string;
}

// Fallback dictionary for legacy raw keys only
export const attributeLabels: Record<string, string> = {
  display_name: 'Display name', age: 'Age', gender: 'Gender', country: 'Country',
  education: 'Education', occupation: 'Occupation', mbti: 'MBTI',
  pet_affinity: 'Pets', smoking: 'Smoking', drinking: 'Drinking',
  relationship_goal: 'Relationship goal', hobby: 'Interests',
  hobbies: 'Interests', values: 'Values', personality: 'Personality',
};

export const attributeLabel = (key: string) => attributeLabels[key] || key.replace(/_/g, ' ');
export const errorText = (error: unknown) => error instanceof Error ? error.message : 'Something went wrong. Please try again.';
export const isMissingPersona = (error: unknown) => /not found|404|persona.*not|complete.*persona|no.*persona|tell us about|yourself first/i.test(errorText(error));
export const percentage = (value: number) => Number.isFinite(value) ? `${Math.round(Math.max(0, Math.min(100, value)))}%` : '—';

export interface DimensionMeta {
  label: string;
  icon: string;
  order: number;
}

export const DIMENSION_METADATA: Record<string, DimensionMeta> = {
  identity: {label: 'Identity & background', icon: '👤', order: 1},
  demographics: {label: 'Identity & background', icon: '👤', order: 1},
  basic: {label: 'Basic details', icon: '👤', order: 1},
  education: {label: 'Education', icon: '🎓', order: 2},
  career: {label: 'Work & career', icon: '💼', order: 3},
  occupation: {label: 'Work & career', icon: '💼', order: 3},
  work: {label: 'Work & career', icon: '💼', order: 3},
  lifestyle: {label: 'Lifestyle & activities', icon: '🌿', order: 4},
  habit: {label: 'Habits & daily life', icon: '☕', order: 5},
  habits: {label: 'Habits & daily life', icon: '☕', order: 5},
  pet: {label: 'Pets', icon: '🐾', order: 6},
  pets: {label: 'Pets', icon: '🐾', order: 6},
  cultural_taste: {label: 'Taste & interests', icon: '🎨', order: 7},
  taste: {label: 'Taste & interests', icon: '🎨', order: 7},
  values: {label: 'Values & priorities', icon: '🧭', order: 8},
  worldview: {label: 'Values & priorities', icon: '🧭', order: 8},
  personality: {label: 'Personality & character', icon: '✨', order: 9},
  psychometrics: {label: 'Personality & character', icon: '✨', order: 9},
  relationship: {label: 'Relationship goals', icon: '🤍', order: 10},
  dating_intent: {label: 'Relationship goals', icon: '🤍', order: 10},
};

export function getDimensionMeta(dimension: string): DimensionMeta {
  const norm = (dimension || '').toLowerCase().trim();
  if (DIMENSION_METADATA[norm]) return DIMENSION_METADATA[norm];
  const formatted = norm ? norm.charAt(0).toUpperCase() + norm.slice(1).replace(/_/g, ' ') : 'Other';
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
  const list: DiscoveredAttribute[] = [...(selfProfile.discovered_attributes || [])];
  if (Array.isArray(selfProfile.traits)) {
    for (const t of selfProfile.traits) {
      if (list.some(item => item.value.toLowerCase() === t.value.toLowerCase()
        && inferDimensionFromAttribute(item.label) === inferDimensionFromAttribute(t.attribute))) continue;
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
  const flatFields: (keyof Omit<SelfProfile, 'discovered_attributes' | 'traits'>)[] = [
    'education', 'occupation', 'mbti', 'gender', 'country', 'age', 'display_name'
  ];
  for (const field of flatFields) {
    const val = selfProfile[field];
    if (val !== undefined && val !== null && String(val).trim() !== '') {
      const lbl = attributeLabel(field);
      if (!list.some(item => item.label === lbl || item.dimension === field || item.label.toLowerCase() === String(field).toLowerCase())) {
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
  const list: DiscoveredAttribute[] = [...(prefs.discovered_attributes || [])];
  for (const c of prefs.criteria || []) {
    const value=c.value + (c.min != null || c.max != null ? ` (${c.min ?? '…'}–${c.max ?? '…'})` : '');
    if (list.some(item => item.value.toLowerCase()===value.toLowerCase()
      && inferDimensionFromAttribute(item.label)===inferDimensionFromAttribute(c.attribute))) continue;
    list.push({dimension:inferDimensionFromAttribute(c.attribute),label:attributeLabel(c.attribute),value,
      evidence:c.evidence || '',confidence:1,
      filter_type:c.kind==='hard'?'dealbreaker':'soft_preference'});
  }
  return list;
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
        label: 'Hard requirement · Dealbreaker',
        shortLabel: 'Hard requirement',
        bgColor: '#FEF2F2',
        borderColor: '#FECACA',
        textColor: '#991B1B',
      };
    case 'dealmaker':
      return {
        label: 'Important · Dealmaker',
        shortLabel: 'Strong preference',
        bgColor: '#F0FDF4',
        borderColor: '#BBF7D0',
        textColor: '#15803D',
      };
    case 'soft_preference':
      return {
        label: 'Preference · Soft',
        shortLabel: 'Preference',
        bgColor: '#FAF6EC',
        borderColor: '#E6DEC8',
        textColor: '#9A7B3E',
      };
    case 'flexible':
    default:
      return {
        label: 'Flexible',
        shortLabel: 'Flexible',
        bgColor: '#F4F1EA',
        borderColor: '#E6E2DA',
        textColor: '#52525B',
      };
  }
}
