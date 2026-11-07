import {test, expect, APIRequestContext, Page} from '@playwright/test';
const API = 'http://127.0.0.1:8098';
const suffix = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
const phone = () => `+668${Math.floor(10000000 + Math.random() * 89999999)}`;
type Session = {token: string; user: {id: string; phone: string}};
async function checked(response: {json: () => Promise<any>; ok: () => boolean}) {
  const body = await response.json();
  expect(response.ok(), JSON.stringify(body)).toBeTruthy(); return body;
}
async function otpLogin(request: APIRequestContext, number: string): Promise<Session> {
  const challenge = await checked(await request.post(`${API}/api/auth/otp/request`, {data: {phone: number}}));
  expect(challenge.demo_code).toMatch(/^\d{6}$/);
  const result = await checked(await request.post(`${API}/api/auth/otp/verify`, {data: {phone: number, code: challenge.demo_code}}));
  return {token: result.token, user: result.user || {id: result.user_id, phone: number}};
}
async function seedPersona(request: APIRequestContext, self: string, ideal: string) {
  const session = await otpLogin(request, phone());
  const headers = {Authorization: `Bearer ${session.token}`};
  const draft = await checked(await request.post(`${API}/v2/persona/extract`, {headers, data: {self_prompt: self, partner_prompt: ideal, adult_confirmed: true}}));
  await checked(await request.post(`${API}/v2/persona/confirm`, {headers, data: {draft_id: draft.draft_id}}));
  return session;
}
async function uiLogin(page: Page, number: string) {
  await page.goto('/');
  await page.getByRole('textbox', {name: 'Phone number', exact: true}).fill(number);
  const challengeResponse = page.waitForResponse(response => response.url().endsWith('/api/auth/otp/request') && response.request().method() === 'POST');
  await page.getByRole('button', {name: 'Request OTP', exact: true}).click();
  const challenge = await checked(await challengeResponse);
  expect(challenge.demo_code).toMatch(/^\d{6}$/);
  await page.getByLabel('6-digit OTP', {exact: true}).fill(challenge.demo_code);
  await page.getByRole('button', {name: 'Verify OTP', exact: true}).click();
  await expect(page.getByLabel('About you', {exact: true})).toBeVisible();
}

test('two narratives are reviewed separately and drive reciprocal match groups, consent and chat', async ({browser, request}) => {
  const primaryName = `Arun${suffix}`, alsoName = `Niran${suffix}`, excludedName = `Pim${suffix}`, viewerName = `Mali${suffix}`;
  const primary = await seedPersona(request, `My name is ${primaryName}. age 29 male Thailand. I enjoy cats, coffee, hiking, reading, cooking.`, 'I would like someone who enjoys cats.');
  await seedPersona(request, `My name is ${alsoName}. age 30 male Thailand. I care about cats.`, 'I would like someone who enjoys cats.');
  await seedPersona(request, `My name is ${excludedName}. age 29 female Thailand. I enjoy cats, coffee, hiking, reading, cooking.`, 'I would like someone who enjoys cats.');
  const context = await browser.newContext({viewport: {width: 1100, height: 1000}});
  const page = await context.newPage();
  try {
    await uiLogin(page, phone());
    await expect(page.getByLabel('Birth date', {exact: true})).toHaveCount(0);
    await expect(page.getByLabel('Education', {exact: true})).toHaveCount(0);
    await page.getByLabel('About you', {exact: true}).fill(`My name is ${viewerName}. age 28 female Thailand. I enjoy cats, coffee, hiking, reading, cooking. MBTI INFP.`);
    await page.getByRole('button', {name: 'Continue to ideal person', exact: true}).click();
    await page.getByLabel('Your ideal person', {exact: true}).fill('I like cats, coffee, hiking, reading, cooking. Prefer Thailand. The gender requirement must be male.');
    await page.getByRole('checkbox', {name: 'I am 18 or older', exact: true}).click();
    const extractionResponse = page.waitForResponse(response => response.url().endsWith('/v2/persona/extract') && response.request().method() === 'POST');
    await page.getByRole('button', {name: 'Understand me', exact: true}).click();
    const extracted = await checked(await extractionResponse);
    expect(extracted.persona.self_profile.gender).toBe('female');
    expect(extracted.persona.self_profile.mbti).toBe('INFP');
    expect(extracted.persona.partner_preferences.criteria.some((criterion: {attribute: string; value: string}) => criterion.attribute === 'gender' && criterion.value === 'male')).toBeTruthy();
    await expect(page.getByText('This is what we understood', {exact: true})).toBeVisible();
    await expect(page.getByRole('button', {name: 'Confirm and find matches', exact: true})).toBeVisible();
    const matchingResponse = page.waitForResponse(response => response.url().endsWith('/v2/matches') && response.request().method() === 'POST');
    await page.getByRole('button', {name: 'Confirm and find matches', exact: true}).click();
    const matches = await checked(await matchingResponse);
    const top = matches.matches.find((match: {profile: {display_name: string}}) => match.profile.display_name === primaryName);
    expect(top).toBeTruthy(); expect(top.match_percent).toBeGreaterThanOrEqual(matches.thresholds.primary);
    const related = matches.also_like.find((match: {profile: {display_name: string}}) => match.profile.display_name === alsoName);
    expect(related).toBeTruthy(); expect(related.match_percent).toBeGreaterThanOrEqual(matches.thresholds.also_like); expect(related.match_percent).toBeLessThan(matches.thresholds.primary);
    expect([...matches.matches, ...matches.also_like].some((match: {profile: {display_name: string}}) => match.profile.display_name === excludedName)).toBeFalsy();
    await expect(page.getByRole('button', {name: `Interested in ${primaryName}`, exact: true})).toBeVisible();
    await expect(page.getByRole('button', {name: `Interested in ${alsoName}`, exact: true})).toBeVisible();
    await expect(page.getByRole('button', {name: `Interested in ${excludedName}`, exact: true})).toHaveCount(0);
    await page.getByRole('button', {name: 'How matching scores work', exact: true}).click();
    await expect(page.getByText(`• Strong alignment: from ${matches.thresholds.primary}%`, {exact: true})).toBeVisible();
    await page.getByRole('button', {name: `Why you relate to ${primaryName}`, exact: true}).click();
    await page.screenshot({path: 'e2e/artifacts/two-prompt-matches.png', fullPage: true});
    const interestResponse = page.waitForResponse(response => response.url().endsWith('/v1/interests') && response.request().method() === 'POST');
    await page.getByRole('button', {name: `Interested in ${primaryName}`, exact: true}).click();
    const interest = await checked(await interestResponse);
    const headers = {Authorization: `Bearer ${primary.token}`};
    await checked(await request.post(`${API}/v1/interests/${encodeURIComponent(interest.id)}/respond`, {headers, data: {accept: true}}));
    await page.getByRole('button', {name: 'Connections', exact: true}).click();
    await page.getByRole('button', {name: `Chat with ${primaryName}`, exact: true}).click();
    await page.getByLabel('Message', {exact: true}).fill('I would love to hear about your cats.');
    const sentResponse = page.waitForResponse(response => response.url().includes('/messages') && response.request().method() === 'POST');
    await page.getByRole('button', {name: 'Send message', exact: true}).click();
    await checked(await sentResponse);
    const received = await request.get(`${API}/v1/conversations/${encodeURIComponent(interest.id)}/messages`, {headers});
    expect((await received.json()).messages.some((message: {body: string}) => message.body === 'I would love to hear about your cats.')).toBeTruthy();
    await page.screenshot({path: 'e2e/artifacts/two-prompt-chat.png', fullPage: true});
  } finally {await context.close();}
});

test('two-prompt editor fits a narrow viewport and requires adult confirmation', async ({page}) => {
  await page.setViewportSize({width: 390, height: 844}); await uiLogin(page, phone());
  await page.getByLabel('About you', {exact: true}).fill('I enjoy cats, coffee and reading books.');
  await page.getByRole('button', {name: 'Continue to ideal person', exact: true}).click();
  await page.getByLabel('Your ideal person', {exact: true}).fill('I would like to meet someone who likes cats.');
  await page.getByRole('button', {name: 'Understand me', exact: true}).click();
  await expect(page.getByRole('alert')).toContainText('18');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBeTruthy();
  await page.screenshot({path: 'e2e/artifacts/two-prompt-mobile.png', fullPage: true});
});
