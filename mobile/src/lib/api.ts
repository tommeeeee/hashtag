import { Platform } from 'react-native';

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

export type Candidate = Pick<
  Profile,
  'display_name' | 'education' | 'gender' | 'occupation' | 'hobbies' | 'country'
> & { id: string };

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
  conversation_id: string;
  sender_id: string;
  body: string;
  created_at: string;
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

const BASE =
  (typeof process !== 'undefined' && process.env.EXPO_PUBLIC_API_URL) ||
  (Platform.OS === 'android' ? 'http://10.0.2.2:8080' : 'http://localhost:8080');

let authToken = '';
let currentUserSession: any = null;

export function getToken(): string {
  if (!authToken && typeof window !== 'undefined' && window.localStorage) {
    try {
      authToken = window.localStorage.getItem('hastag_token') || '';
    } catch {
      // Ignore storage access errors in restricted environments
    }
  }
  return authToken;
}

export function setToken(value: string) {
  authToken = value;
  if (typeof window !== 'undefined' && window.localStorage) {
    try {
      if (value) {
        window.localStorage.setItem('hastag_token', value);
      } else {
        window.localStorage.removeItem('hastag_token');
      }
    } catch {
      // Ignore storage access errors
    }
  }
}

export function getCurrentUser(): any {
  if (!currentUserSession && typeof window !== 'undefined' && window.localStorage) {
    try {
      const stored = window.localStorage.getItem('hastag_user');
      if (stored) {
        currentUserSession = JSON.parse(stored);
      }
    } catch {
      // Ignore storage access errors
    }
  }
  return currentUserSession;
}

export function setCurrentUser(user: any) {
  currentUserSession = user;
  if (typeof window !== 'undefined' && window.localStorage) {
    try {
      if (user) {
        window.localStorage.setItem('hastag_user', JSON.stringify(user));
      } else {
        window.localStorage.removeItem('hastag_user');
      }
    } catch {
      // Ignore storage access errors
    }
  }
}

export function clearAuth() {
  setToken('');
  setCurrentUser(null);
}

export async function api<T>(path: string, method = 'GET', body?: unknown): Promise<T> {
  const token = authToken || getToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...(token ? { Authorization: `Bearer ${token}` } : {}),
  };

  const response = await fetch(`${BASE}${path}`, {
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
  }>('/api/auth/otp/request', 'POST', { phone });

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
  }>('/api/auth/otp/verify', 'POST', { phone, code });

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
  await api<{ status?: string }>('/api/notifications/read', 'POST', { ids });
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

export const getApiBaseUrl = () => BASE;
export const getWsUrl = (token?: string, since?: string) => {
  const wsBase = BASE.replace(/^http/, 'ws');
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
  return offset >= 0 ? `${BASE}${url.slice(offset)}` : url;
}
