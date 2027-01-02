import { Platform } from 'react-native';
import {
  clearStoredAuth,
  getStoredToken,
  getStoredUser,
  setStoredToken,
  setStoredUser,
} from '../platform/storage';

export type Profile = {
  id?: string;
  display_name: string;
  status: string;
  education: string;
  birth_date: string;
  gender: string;
  occupation: string;
  hobbies: string[];
  preferences: string;
  country: string;
  birth_chart?: string;
};

export type GeneratedChartRevision = {
  schema_version: string;
  chart_id: string;
  revision: number;
  system: 'western.natal' | 'bazi.four-pillars' | 'matrix.arcana';
  school: string;
  calculation_version: string;
  source: Record<string, unknown>;
  context: Record<string, unknown>;
  facts: {
    id: string;
    key: string;
    type: 'angle' | 'enum' | 'object' | 'ordered_list' | 'text';
    value: unknown;
    status: ChartFactStatus;
    unit?: string;
    reason?: string;
  }[];
  derived: {
    id: string;
    key: string;
    type: 'angle' | 'enum' | 'object' | 'ordered_list' | 'text';
    value: unknown;
    status: ChartFactStatus;
    inputs: string[];
    rule_id: string;
    reason?: string;
  }[];
  uncertainties: string[];
  review: { status: string; confirmed_revision?: number | null };
  consent: { astrology_consent: boolean; use_for_matching: boolean };
};

export type ChartFactStatus =
  | 'observed'
  | 'computed'
  | 'user_corrected'
  | 'unknown'
  | 'ambiguous'
  | 'conflicting'
  | 'not_applicable';

export type GeneratedCharts = {
  western: GeneratedChartRevision | null;
  bazi: GeneratedChartRevision | null;
  matrix: MatrixArcanaChart | null;
};

export type ArcanaNumber = {
  value: number;
  reduction: {input: number; steps: number[]};
};

export type ArcanaCatalogEntry = {
  number: number;
  name_en: string;
  name_th: string;
  themes: string[];
  supportive_expression: string;
  watch_out: string;
  reflection_question: string;
};

export type MatrixArcanaChart = GeneratedChartRevision & {
  system: 'matrix.arcana';
  calculated_at: string;
  matrix: {
    life_path: ArcanaNumber;
    points: {a: ArcanaNumber; b: ArcanaNumber; c: ArcanaNumber; d: ArcanaNumber; e: ArcanaNumber};
    lines: {
      k1: ArcanaNumber;
      k2: ArcanaNumber;
      k3: ArcanaNumber;
      m1: ArcanaNumber;
      m2: ArcanaNumber;
      l1: ArcanaNumber;
      l2: ArcanaNumber;
    };
    matrix_arcana_present: number[];
    featured_arcana_1_to_10: number[];
  };
  arcana_catalog: ArcanaCatalogEntry[];
  rule_metadata: {
    id: string;
    version: string;
    source_kind: string;
    source_document: string;
    tarot_naming_convention: string;
    external_sources: string[];
  };
};

export async function getGeneratedCharts(): Promise<GeneratedCharts> {
  return api('/v1/profile/charts');
}

export async function generateCharts(): Promise<{
  western: GeneratedChartRevision | null;
  bazi: GeneratedChartRevision | null;
  matrix: MatrixArcanaChart;
}> {
  return api('/v1/profile/charts', 'POST');
}

export async function clearGeneratedCharts(): Promise<void> {
  await api('/v1/profile/charts', 'DELETE');
}

export type MbtiType =
  | 'INTJ' | 'INTP' | 'ENTJ' | 'ENTP'
  | 'INFJ' | 'INFP' | 'ENFJ' | 'ENFP'
  | 'ISTJ' | 'ISFJ' | 'ESTJ' | 'ESFJ'
  | 'ISTP' | 'ISFP' | 'ESTP' | 'ESFP';

export const MBTI_TYPES: MbtiType[] = [
  'INTJ', 'INTP', 'ENTJ', 'ENTP',
  'INFJ', 'INFP', 'ENFJ', 'ENFP',
  'ISTJ', 'ISFJ', 'ESTJ', 'ESFJ',
  'ISTP', 'ISFP', 'ESTP', 'ESFP',
];

export type DatePrecision = 'exact' | 'approximate' | 'unknown';
export type BirthCalendar = 'gregorian' | 'thai_buddhist';
export type DstOccurrence = 'earlier' | 'later';

export type BirthPlace = {
  id: string;
  city: string;
  country: string;
  latitude: number;
  longitude: number;
  time_zone: string;
  aliases: string[];
};

export type ProfileDetails = {
  mbti_type: MbtiType | null;
  mbti_display_consent: boolean;
  mbti_matching_consent: boolean;
  birth_date: string | null;
  birth_date_entered: string | null;
  birth_date_precision: DatePrecision;
  birth_calendar: BirthCalendar;
  birth_time_local: string | null;
  birth_time_precision: DatePrecision;
  birth_place: BirthPlace | null;
  dst_occurrence: DstOccurrence | null;
  birth_utc_offset_seconds: number | null;
  birth_instant_utc: string | null;
  astrology_consent: boolean;
  birth_chart_matching_consent: boolean;
};

export type ProfileDetailsResponse = {
  details: ProfileDetails;
  age_eligible: boolean;
  astrology_data_cleared?: boolean;
  charts_invalidated?: boolean;
  search_results_invalidated?: boolean;
};

export type Candidate = Pick<
  Profile,
  'display_name' | 'education' | 'gender' | 'occupation' | 'hobbies' | 'country'
> & { id: string; mbti_type?: MbtiType };

export type Match = {
  profile: Candidate;
  score: number;
  reason: string;
};

export type Interest = {
  id: string;
  sender_id: string;
  recipient_id: string;
  status: string;
  sender_profile?: Candidate;
  recipient_profile?: Candidate;
  created_at?: string;
  responded_at?: string;
};

export type Conversation = {
  id: string;
  other_user_id: string;
  other_name: string;
  last_message?: string | null;
  last_message_at?: string | null;
  last_sender_id?: string | null;
  unread_count?: number;
  other_last_read_at?: string | null;
};

export type Message = {
  id: string;
  client_message_id?: string | null;
  delivery?: 'sending' | 'sent' | 'failed';
  conversation_id: string;
  sender_id: string;
  body: string;
  created_at: string;
};

export type MessagesPage = {
  messages: Message[];
  next_before?: string | null;
  next_after?: string | null;
  has_more?: boolean;
};

export type NotificationItem = {
  id: string;
  user_id: string;
  title: string;
  body: string;
  read_at?: string | null;
  created_at: string;
  kind?: string;
  actor_id?: string;
  interest_id?: string;
  data?: Record<string, unknown>;
};

export type UserSession = {
  id: string;
  phone: string;
  [key: string]: unknown;
};

export const DEFAULT_API_URL = 'https://hastag-api-production.up.railway.app';
export const DEFAULT_WS_URL = 'wss://hastag-chat-production.up.railway.app/ws';

export function resolveApiBase(): string {
  if (typeof window !== 'undefined') {
    try {
      const local =
        window.localStorage.getItem('API_URL') ||
        window.localStorage.getItem('EXPO_PUBLIC_API_URL');
      if (local) return local.replace(/\/$/, '');
    } catch {}
  }
  const env =
    typeof process !== 'undefined' ? process.env.EXPO_PUBLIC_API_URL : undefined;
  if (env && env !== 'http://localhost:8080' && env !== 'http://127.0.0.1:8080') {
    return env.replace(/\/$/, '');
  }
  if (Platform.OS === 'android') {
    return 'http://10.0.2.2:8080';
  }
  return env || DEFAULT_API_URL;
}

const BASE = resolveApiBase();

export function getToken(): string {
  return getStoredToken();
}

export function setToken(value: string): void {
  setStoredToken(value);
}

export function getCurrentUser(): any {
  return getStoredUser();
}

export function setCurrentUser(user: any): void {
  setStoredUser(user);
}

export function clearAuth(): void {
  clearStoredAuth();
}

export async function api<T>(path: string, method = 'GET', body?: unknown): Promise<T> {
  const token = getToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...(token ? { Authorization: `Bearer ${token}` } : {}),
  };

  const base = resolveApiBase();
  const response = await fetch(`${base}${path}`, {
    method,
    headers,
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });

  const data = await response.json().catch(() => ({}));
  if (!response.ok) {
    throw new Error(data.error || `Request failed (${response.status})`);
  }
  return data as T;
}

export async function requestPhoneOtp(
  phone: string
): Promise<{ status: string; cooldown_sec: number; demo_code?: string }> {
  const result = await api<{
    status?: string;
    cooldown_sec?: number;
    retry_after?: number;
    demo_code?: string;
  }>('/v1/auth/otp/request', 'POST', { phone });

  return {
    status: result.status || 'sent',
    cooldown_sec: result.cooldown_sec ?? result.retry_after ?? 60,
    demo_code: result.demo_code,
  };
}

export async function verifyPhoneOtp(
  phone: string,
  code: string
): Promise<{ token: string; user: any }> {
  const result = await api<{
    token: string;
    user?: any;
    user_id?: string;
  }>('/v1/auth/otp/verify', 'POST', { phone, code });

  const token = result.token;
  const user = result.user || { id: result.user_id, phone };
  setToken(token);
  setCurrentUser(user);
  return { token, user };
}

export async function getNotifications(
  since?: string,
  limit?: number
): Promise<NotificationItem[]> {
  const params = new URLSearchParams();
  if (since) params.append('since', since);
  if (limit !== undefined) params.append('limit', String(limit));
  const query = params.toString();
  const path = `/api/notifications${query ? `?${query}` : ''}`;

  const result = await api<NotificationItem[] | { notifications: NotificationItem[] }>(
    path,
    'GET'
  );

  if (Array.isArray(result)) {
    return result;
  }
  if (result && Array.isArray((result as any).notifications)) {
    return (result as any).notifications;
  }
  return [];
}

export async function markNotificationsRead(ids: string[]): Promise<void> {
  await api<{ status?: string }>('/v1/notifications/read', 'POST', { ids });
}

export type NatalChartInterpretation = {
  sun_sign: string;
  moon_sign: string;
  rising_sign: string;
  venus_sign: string;
  mars_sign: string;
  dominant_element: string;
  compatible_signs: string[];
  compatible_elements: string[];
  summary_text: string;
};

export async function interpretNatalChartImage(
  imageBase64: string,
  birthDate?: string,
  fileName?: string
): Promise<{
  status: string;
  interpretation: NatalChartInterpretation;
  birth_chart: string;
}> {
  return api('/v1/profile/birth-chart/interpret', 'POST', {
    image_base64: imageBase64,
    birth_date: birthDate,
    file_name: fileName,
  });
}

export async function markConversationRead(
  conversationId: string
): Promise<{ conversation_id: string; read_at: string }> {
  return api(
    `/v1/conversations/${encodeURIComponent(conversationId)}/read`,
    'POST',
    {}
  );
}

export const getApiBaseUrl = () => resolveApiBase();
export const getWsUrl = (token?: string, since?: string) => {
  let wsBase = DEFAULT_WS_URL;
  if (typeof window !== 'undefined') {
    try {
      const local =
        window.localStorage.getItem('WS_URL') ||
        window.localStorage.getItem('EXPO_PUBLIC_WS_URL');
      if (local) wsBase = local;
    } catch {}
  }
  const envWs = typeof process !== 'undefined' && process.env.EXPO_PUBLIC_WS_URL;
  if (envWs && envWs !== 'ws://localhost:8080/ws' && envWs !== 'ws://127.0.0.1:8080/ws') {
    wsBase = envWs;
  } else {
    const base = resolveApiBase();
    if (base.startsWith('https://')) {
      wsBase = base.replace(/^https:/, 'wss:');
      if (wsBase.includes('hastag-api-production')) {
        wsBase = wsBase.replace('hastag-api-production', 'hastag-chat-production');
      }
    } else if (base.startsWith('http://')) {
      wsBase = base.replace(/^http:/, 'ws:');
    }
  }
  wsBase = wsBase.replace(/\/ws\/?$/, '');
  const params = new URLSearchParams();
  if (token) params.append('token', token);
  if (since) params.append('since', since);
  const qs = params.toString();
  return `${wsBase}/ws${qs ? `?${qs}` : ''}`;
};

// Local sandbox URLs must use the API origin reachable by this device (LAN/emulator).
export function mediaUrl(url: string): string {
  const marker = '/v1/media-sandbox/';
  const offset = url.indexOf(marker);
  const base = resolveApiBase();
  return offset >= 0 ? `${base}${url.slice(offset)}` : url;
}
