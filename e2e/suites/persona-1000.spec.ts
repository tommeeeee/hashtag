import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { PersonaProfilePage } from '../pages/PersonaProfilePage';
import { PersonaDiscoverPage } from '../pages/PersonaDiscoverPage';
import { checkedJson, uiLoginToPersonaEditor } from '../fixtures/test-helpers';

/**
 * Runs against an already seeded environment (PostgreSQL + DEMO_MODE=true).
 * Start the API and Expo web app, run `npm run seed:personas`, then:
 *   npm run test:e2e:personas
 */
const manifestPath = resolve(process.cwd(), 'fixtures/personas-1000.json');
const suffix = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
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

function loadManifest(): { users: ManifestUser[] } | null {
  try {
    return JSON.parse(readFileSync(manifestPath, 'utf8'));
  } catch {
    return null;
  }
}

const manifest = loadManifest();
test.skip(
  !process.env.PERSONA_1000 || !manifest || (manifest.users?.length || 0) < 1000,
  'Set PERSONA_1000=1 and seed at least 1000 personas first'
);

test('a web viewer gets the intended seeded hero after entering partner preferences', async ({
  page,
}) => {
  const hero = manifest!.users[0];
  const viewerName = `Viewer${suffix}`;

  await uiLoginToPersonaEditor(page);
  const profilePage = new PersonaProfilePage(page);
  const discoverPage = new PersonaDiscoverPage(page);

  await profilePage.extractAndConfirmStory(
    `My name is ${viewerName}, age 28, female, living in Thailand. ` +
      'I work as designer. I studied at Chulalongkorn University. ' +
      `I enjoy ${interests.slice(0, -1).join(', ')} and ${interests[interests.length - 1]}. ` +
      'I am a non-smoker. MBTI INFP.'
  );

  await discoverPage.expectLoaded();
  const matches = await discoverPage.refineSearch(
    'I would like a partner. The gender must be male. ' +
      'They must be aged 24 to 38. They must live in Thailand. ' +
      `I like ${interests.slice(0, -1).join(', ')} and ${interests[interests.length - 1]}. ` +
      'No smoking.'
  );

  const returned = [...(matches.matches || []), ...(matches.also_like || [])];
  const byId = new Map(manifest!.users.map((user) => [user.user_id, user]));
  expect(returned.length, 'seeded pool returned no matches').toBeGreaterThan(0);

  for (const match of returned) {
    const candidate = byId.get(match.profile.id);
    if (!candidate) continue;
    expect(candidate.expected.gender).toBe('male');
    expect(candidate.expected.country).toBe('Thailand');
    expect(candidate.expected.smoker).toBe(false);
    expect(candidate.expected.age).toBeGreaterThanOrEqual(24);
    expect(candidate.expected.age).toBeLessThanOrEqual(38);
  }

  expect(returned.some((m) => m.profile.id === hero.user_id)).toBeTruthy();
  await expect(discoverPage.noticeButtonFor(hero.display_name)).toBeVisible();
});
