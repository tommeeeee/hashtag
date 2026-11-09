import { APIRequestContext, expect, Page } from '@playwright/test';
import { AuthPage } from '../pages/AuthPage';
import { PersonaProfilePage } from '../pages/PersonaProfilePage';

export const API_URL = (
  process.env.API_URL ||
  `http://127.0.0.1:${process.env.API_PORT || '8080'}`
).replace(/\/$/, '');

export interface SeededSession {
  token: string;
  user: {
    id: string;
    phone: string;
  };
  persona?: any;
}

/**
 * Generates a unique, valid 11-digit E.164 phone number (`+1` + 10 digits or `+668` + 8 digits)
 * that satisfies backend `validate_and_normalize_phone` and prevents parallel test collisions.
 */
export function generateUniquePhone(prefix = '+668'): string {
  const digits = prefix.replace(/\D/g, '') || '668';
  const remainingLength = Math.max(7, 11 - digits.length);
  const min = Math.pow(10, remainingLength - 1);
  const max = Math.pow(10, remainingLength) - 1;
  const randomPart = Math.floor(min + Math.random() * (max - min));
  return `+${digits}${randomPart}`;
}

export async function checkedJson(response: {
  json: () => Promise<any>;
  ok: () => boolean;
  status?: () => number;
}) {
  const body = await response.json().catch(() => ({}));
  expect(response.ok(), JSON.stringify(body)).toBeTruthy();
  return body;
}

/**
 * Fast API-level Phone OTP login for seeding candidate personas in tests.
 */
export async function apiOtpLogin(
  request: APIRequestContext,
  phone = generateUniquePhone()
): Promise<SeededSession> {
  const challenge = await checkedJson(
    await request.post(`${API_URL}/api/auth/otp/request`, {
      data: { phone },
    })
  );
  expect(challenge.demo_code).toMatch(/^\d{6}$/);

  const result = await checkedJson(
    await request.post(`${API_URL}/api/auth/otp/verify`, {
      data: { phone, code: challenge.demo_code },
    })
  );

  return {
    token: result.token,
    user: {
      id: result.user?.id || result.user_id,
      phone,
    },
  };
}

/**
 * Seeds a complete V2 persona via HTTP API (`/v2/persona/extract` + `/v2/persona/confirm`).
 */
export async function seedPersonaViaApi(
  request: APIRequestContext,
  selfPrompt: string,
  partnerPrompt = '',
  phone = generateUniquePhone()
): Promise<SeededSession> {
  const session = await apiOtpLogin(request, phone);
  const headers = { Authorization: `Bearer ${session.token}` };

  const draft = await checkedJson(
    await request.post(`${API_URL}/v2/persona/extract`, {
      headers,
      data: {
        self_prompt: selfPrompt,
        partner_prompt: partnerPrompt,
        adult_confirmed: true,
      },
    })
  );

  await checkedJson(
    await request.post(`${API_URL}/v2/persona/confirm`, {
      headers,
      data: { draft_id: draft.draft_id },
    })
  );

  return {
    ...session,
    persona: draft.persona,
  };
}

/**
 * Logs in via UI Phone OTP and lands on the Profile (`PersonaScreen`) editor.
 */
export async function uiLoginToPersonaEditor(
  page: Page,
  phone = generateUniquePhone()
): Promise<string> {
  const authPage = new AuthPage(page);
  const personaProfile = new PersonaProfilePage(page);

  await authPage.goto();
  await authPage.loginWithPhone(phone);
  await personaProfile.expectEditorVisible();
  return phone;
}

/**
 * Injects an already-seeded API session into browser `localStorage` and navigates to `/`.
 */
export async function injectSessionAndGoto(
  page: Page,
  session: SeededSession
): Promise<void> {
  await page.addInitScript(
    ({ token, user }) => {
      window.localStorage.setItem('hastag_token', token);
      window.localStorage.setItem('hastag_user', JSON.stringify(user));
    },
    { token: session.token, user: session.user }
  );
  await page.goto('/');
}

/**
 * Verifies zero horizontal scroll overflow on the current viewport.
 */
export async function assertZeroHorizontalOverflow(
  page: Page,
  contextLabel: string
): Promise<void> {
  const metrics = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
  }));

  expect(
    metrics.scrollWidth,
    `Expected zero horizontal overflow on ${contextLabel} (scrollWidth=${metrics.scrollWidth}, innerWidth=${metrics.innerWidth})`
  ).toBeLessThanOrEqual(metrics.innerWidth);
}
