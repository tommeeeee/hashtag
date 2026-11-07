import {test, expect, APIRequestContext, Page} from '@playwright/test';

const API = 'http://127.0.0.1:8198';
const suffix = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
const phone = () => `+668${Math.floor(10000000 + Math.random() * 89999999)}`;

type Session = {token: string; user: {id: string; phone: string}};

async function checked(response: {json: () => Promise<any>; ok: () => boolean}) {
  const body = await response.json();
  expect(response.ok(), JSON.stringify(body)).toBeTruthy();
  return body;
}

async function otpLogin(request: APIRequestContext, number: string): Promise<Session> {
  const challenge = await checked(await request.post(`${API}/api/auth/otp/request`, {data: {phone: number}}));
  expect(challenge.demo_code).toMatch(/^\d{6}$/);
  const result = await checked(await request.post(`${API}/api/auth/otp/verify`, {data: {phone: number, code: challenge.demo_code}}));
  return {token: result.token, user: result.user || {id: result.user_id, phone: number}};
}

async function seedPersona(request: APIRequestContext, name: string) {
  const session = await otpLogin(request, phone());
  const headers = {Authorization: `Bearer ${session.token}`};
  const story = `My name is ${name}. age 29 female Thailand. I enjoy cats, coffee and reading.`;
  const ideal = 'I enjoy cats, coffee and reading.';
  const draft = await checked(await request.post(`${API}/v2/persona/extract`, {
    headers,
    data: {self_prompt: story, partner_prompt: ideal, adult_confirmed: true},
  }));
  await checked(await request.post(`${API}/v2/persona/confirm`, {headers, data: {draft_id: draft.draft_id}}));
  return session;
}

async function uiLogin(page: Page, number: string) {
  await page.goto('/');
  await page.getByRole('textbox', {name: 'Phone number', exact: true}).fill(number);
  const challengeResponse = page.waitForResponse(response =>
    response.url().endsWith('/api/auth/otp/request') && response.request().method() === 'POST'
  );
  await page.getByRole('button', {name: 'Request OTP', exact: true}).click();
  const challenge = await checked(await challengeResponse);
  expect(challenge.demo_code).toMatch(/^\d{6}$/);
  await page.getByLabel('6-digit OTP', {exact: true}).fill(challenge.demo_code);
  await page.getByRole('button', {name: 'Verify OTP', exact: true}).click();
  await expect(page.getByLabel('About you', {exact: true})).toBeVisible();
}

test('saved match history gives weekly Thai and English insights without sending interest', async ({browser, request}) => {
  const candidateNames = [1, 2, 3].map(index => `Kanda${suffix}${index}`);
  await Promise.all(candidateNames.map(name => seedPersona(request, name)));

  const context = await browser.newContext({viewport: {width: 1100, height: 1200}});
  const page = await context.newPage();
  try {
    await uiLogin(page, phone());
    await page.getByLabel('About you', {exact: true}).fill(
      `My name is Mali${suffix}. age 28 female Thailand. I enjoy cats, coffee and reading.`
    );
    await page.getByRole('button', {name: 'Continue to ideal person', exact: true}).click();
    await page.getByLabel('Your ideal person', {exact: true}).fill(
      'I enjoy cats, coffee and reading.'
    );
    await page.getByRole('checkbox', {name: 'I am 18 or older', exact: true}).click();

    const extractionResponse = page.waitForResponse(response =>
      response.url().endsWith('/v2/persona/extract') && response.request().method() === 'POST'
    );
    await page.getByRole('button', {name: 'Understand me', exact: true}).click();
    await checked(await extractionResponse);
    const matchesResponse = page.waitForResponse(response =>
      response.url().endsWith('/v2/matches') && response.request().method() === 'POST'
    );
    await page.getByRole('button', {name: 'Confirm and find matches', exact: true}).click();
    const matches = await checked(await matchesResponse);

    expect(matches.match_history_saved).toBe(true);
    expect(matches.search_id).toMatch(/^[0-9a-f-]{36}$/);
    const returned = [...matches.matches, ...matches.also_like];
    expect(returned.length).toBeGreaterThanOrEqual(2);

    const visibleNames = candidateNames.filter(name =>
      returned.some(match => match.profile.display_name === name)
    );
    expect(visibleNames.length).toBeGreaterThanOrEqual(2);
    const impressions = returned.filter(match => visibleNames.includes(match.profile.display_name));
    const uniquePeople = new Set(impressions.map(match => match.profile.id)).size;

    await page.getByRole('button', {name: 'History', exact: true}).click();
    await expect(page.getByText(`You matched with ${uniquePeople} people this week!`, {exact: true})).toBeVisible();
    await expect(page.getByText(/also share coffee/i)).toBeVisible();
    for (const name of visibleNames) {
      await expect(page.getByText(name, {exact: true}).first()).toBeVisible();
    }

    await page.getByRole('button', {name: 'ไทย', exact: true}).click();
    await expect(page.getByText(`สัปดาห์นี้คุณ match ไปแล้ว ${uniquePeople} คน!`, {exact: true})).toBeVisible();

    const outsider = await otpLogin(request, phone());
    const outsiderHistory = await checked(await request.get(`${API}/v2/match-history?lang=en`, {
      headers: {Authorization: `Bearer ${outsider.token}`},
    }));
    expect(outsiderHistory.items).toEqual([]);

    const invalidLanguage = await request.get(`${API}/v2/match-history?lang=ja`, {
      headers: {Authorization: `Bearer ${outsider.token}`},
    });
    expect(invalidLanguage.status()).toBe(400);
    const invalidPeriod = await request.get(`${API}/v2/match-insights?period=day&lang=en`, {
      headers: {Authorization: `Bearer ${outsider.token}`},
    });
    expect(invalidPeriod.status()).toBe(400);

    await page.screenshot({path: 'e2e/artifacts/match-history-insights.png', fullPage: true});
  } finally {
    await context.close();
  }
});
