import { test, expect } from '@playwright/test';
import { PersonaDiscoverPage } from '../pages/PersonaDiscoverPage';
import {
  API_URL,
  checkedJson,
  injectSessionAndGoto,
  seedPersonaViaApi,
} from '../fixtures/test-helpers';

test.describe('04 - Conversational Partner Search (Prompt 2), 5-Card Deck & Reciprocal Fit', () => {
  test('Refines partner criteria conversationally without overwriting self identity, filters incompatible candidates, and supports card inspection & swap', async ({
    page,
    request,
  }) => {
    const suffix = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
    const primaryName = `Arun${suffix}`;
    const alsoName = `Niran${suffix}`;
    const excludedName = `Pim${suffix}`;
    const viewerName = `Mali${suffix}`;

    await seedPersonaViaApi(
      request,
      `My name is ${primaryName}. age 29 male Thailand. I enjoy cats, coffee, hiking, reading, cooking.`,
      'I would like someone who enjoys cats.'
    );
    await seedPersonaViaApi(
      request,
      `My name is ${alsoName}. age 30 male Thailand. I care about cats.`,
      'I would like someone who enjoys cats.'
    );
    await seedPersonaViaApi(
      request,
      `My name is ${excludedName}. age 29 female Thailand. I enjoy cats, coffee, hiking, reading, cooking.`,
      'I would like someone who enjoys cats.'
    );

    const viewer = await seedPersonaViaApi(
      request,
      `My name is ${viewerName}. age 28 female Thailand. I enjoy cats, coffee, hiking, reading, cooking. MBTI INFP.`,
      ''
    );

    const beforePersona = await checkedJson(
      await request.get(`${API_URL}/v2/persona`, {
        headers: { Authorization: `Bearer ${viewer.token}` },
      })
    );

    await injectSessionAndGoto(page, viewer);
    const discoverPage = new PersonaDiscoverPage(page);
    await discoverPage.expectLoaded();

    // Click a probing chip to populate conversational input, then refine with full search prompt
    const catChip = discoverPage.probingChip('🐾 Someone who loves cats');
    await expect(catChip).toBeVisible();
    await catChip.click();
    await expect(discoverPage.conversationalInput).toHaveValue('🐾 Someone who loves cats');

    const matches = await discoverPage.refineSearch(
      'I like cats, coffee, hiking, reading, cooking. Prefer Thailand. The gender requirement must be male.'
    );

    expect(matches.search_persisted).toBe(false);

    const top = matches.matches.find(
      (m: { profile: { display_name: string } }) => m.profile.display_name === primaryName
    );
    expect(top).toBeTruthy();
    expect(top.match_percent).toBeGreaterThanOrEqual(matches.thresholds.primary);

    const related = matches.also_like.find(
      (m: { profile: { display_name: string } }) => m.profile.display_name === alsoName
    );
    expect(related).toBeTruthy();

    const leaked = [...matches.matches, ...matches.also_like].some(
      (m: { profile: { display_name: string } }) => m.profile.display_name === excludedName
    );
    expect(leaked).toBeFalsy();

    // Verify self identity record was not overwritten by conversational search
    const afterPersona = await checkedJson(
      await request.get(`${API_URL}/v2/persona`, {
        headers: { Authorization: `Bearer ${viewer.token}` },
      })
    );
    expect(afterPersona).toEqual(beforePersona);

    // Verify UI elements on Discover screen
    await expect(discoverPage.noticeButtonFor(primaryName)).toBeVisible();
    await expect(discoverPage.noticeButtonFor(alsoName)).toBeVisible();
    await expect(discoverPage.noticeButtonFor(excludedName)).toHaveCount(0);

    await discoverPage.howScoresWorkButton.click();
    await expect(
      page.getByText(`• Strong alignment: from ${matches.thresholds.primary}%`, { exact: true })
    ).toBeVisible();

    await discoverPage.whyYouRelateButtonFor(primaryName).click();
    await expect(page.getByText('CRITERIA & EVIDENCE BREAKDOWN', { exact: true })).toBeVisible();

    // Test Swap & Undo Swap on the primary card
    await discoverPage.swapButtonFor(primaryName).click();
    await expect(discoverPage.undoSwapButton).toBeVisible();
    await discoverPage.undoSwapButton.click();
    await expect(discoverPage.noticeButtonFor(primaryName)).toBeVisible();
  });
});
