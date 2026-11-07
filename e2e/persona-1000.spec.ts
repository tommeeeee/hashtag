import {test, expect, Page} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';

/**
 * Runs against an already seeded environment (PostgreSQL + DEMO_MODE=true).
 * Start the API and Expo web app, run `npm run seed:personas`, then:
 *   PERSONA_1000=1 npm run test:e2e:personas
 */
const manifestPath = resolve(process.cwd(), 'fixtures/personas-1000.json');
const suffix = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
const phone = () => `+6694${String(Date.now() % 10_000_000).padStart(7, '0')}`;
const interests = ['coffee', 'cats', 'hiking', 'reading', 'cooking', 'running'];

type ManifestUser = {
  user_id: string;
  display_name: string;
  expected: {
    gender: string;
    age: number;
    country: string;
    smoker: boolean;
    partner_gender: string;
    partner_min_age: number;
    partner_max_age: number;
    partner_country: string;
  };
};

function loadManifest(): {users: ManifestUser[]} | null {
  try {
    return JSON.parse(readFileSync(manifestPath, 'utf8'));
  } catch {
    return null;
  }
}

const manifest = loadManifest();
test.skip(!process.env.PERSONA_1000 || !manifest || (manifest.users?.length || 0) < 1000,
  'Set PERSONA_1000=1 and seed at least 1000 personas first');

async function checked(response: {json: () => Promise<any>; ok: () => boolean}) {
  const body = await response.json();
  expect(response.ok(), JSON.stringify(body)).toBeTruthy();
  return body;
}

async function uiLogin(page: Page, number: string) {
  await page.goto('/');
  await page.getByRole('textbox', {name: 'Phone number', exact: true}).fill(number);
  const challengeResponse = page.waitForResponse(
    (response) => response.url().endsWith('/api/auth/otp/request') && response.request().method() === 'POST'
  );
  await page.getByRole('button', {name: 'Request OTP', exact: true}).click();
  const challenge = await checked(await challengeResponse);
  expect(challenge.demo_code).toMatch(/^\d{6}$/);
  await page.getByLabel('6-digit OTP', {exact: true}).fill(challenge.demo_code);
  await page.getByRole('button', {name: 'Verify OTP', exact: true}).click();
  await expect(page.getByLabel('About you', {exact: true})).toBeVisible();
}

test('a web viewer gets the intended seeded hero after entering partner preferences', async ({page}) => {
  const hero = manifest!.users[0];
  const viewerName = `Viewer${suffix}`;

  await uiLogin(page, phone());
  await page.getByLabel('About you', {exact: true}).fill(
    `My name is ${viewerName}, age 28, female, living in Thailand. ` +
      'I work as designer. I studied at Chulalongkorn University. ' +
      `I enjoy ${interests.slice(0, -1).join(', ')} and ${interests[interests.length - 1]}. ` +
      'I am a non-smoker. MBTI INFP.'
  );
  await page.getByRole('button', {name: 'Continue to ideal person', exact: true}).click();
  await page.getByLabel('Your ideal person', {exact: true}).fill(
    'I would like a partner. The gender must be male. ' +
      'They must be aged 24 to 38. They must live in Thailand. ' +
      `I like ${interests.slice(0, -1).join(', ')} and ${interests[interests.length - 1]}. ` +
      'No smoking.'
  );
  await page.getByRole('checkbox', {name: 'I am 18 or older', exact: true}).click();

  const extractionResponse = page.waitForResponse(
    (response) => response.url().endsWith('/v2/persona/extract') && response.request().method() === 'POST'
  );
  await page.getByRole('button', {name: 'Understand me', exact: true}).click();
  const extracted = await checked(await extractionResponse);
  expect(extracted.persona.self_profile.gender).toBe('female');
  expect(Number(extracted.persona.self_profile.age)).toBe(28);

  const matchingResponse = page.waitForResponse(
    (response) => response.url().endsWith('/v2/matches') && response.request().method() === 'POST'
  );
  await page.getByRole('button', {name: 'Confirm and find matches', exact: true}).click();
  const matches = await checked(await matchingResponse);

  const returned = [...(matches.matches || []), ...(matches.also_like || [])];
  const byId = new Map(manifest!.users.map((user) => [user.user_id, user]));
  expect(returned.length, 'seeded pool returned no matches').toBeGreaterThan(0);
  for (const match of returned) {
    const candidate = byId.get(match.profile.id);
    expect(candidate, `unknown candidate ${match.profile.id}`).toBeTruthy();
    expect(candidate!.expected.gender).toBe('male');
    expect(candidate!.expected.age).toBeGreaterThanOrEqual(24);
    expect(candidate!.expected.age).toBeLessThanOrEqual(38);
    expect(candidate!.expected.country).toBe('Thailand');
    expect(candidate!.expected.smoker).toBe(false);
    expect(candidate!.expected.partner_gender).toBe('female');
    expect(match.match_percent).toBeGreaterThanOrEqual(40);
  }

  const heroMatch = returned.find((match: {profile: {id: string}}) => match.profile.id === hero.user_id);
  expect(heroMatch, `hero ${hero.display_name} missing from web results`).toBeTruthy();
  expect(heroMatch.match_percent).toBeGreaterThanOrEqual(70);
  await expect(page.getByRole('button', {name: `Interested in ${hero.display_name}`, exact: true})).toBeVisible();
  await page.screenshot({path: 'e2e/artifacts/persona-1000-web-matches.png', fullPage: true});
});
