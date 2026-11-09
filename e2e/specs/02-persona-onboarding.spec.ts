import { test, expect } from '@playwright/test';
import { PersonaProfilePage } from '../pages/PersonaProfilePage';
import { PersonaDiscoverPage } from '../pages/PersonaDiscoverPage';
import {
  assertZeroHorizontalOverflow,
  checkedJson,
  uiLoginToPersonaEditor,
} from '../fixtures/test-helpers';

test.describe('02 - Persona Story Onboarding (Prompt 1) & Discovered Node Review', () => {
  test('Test 1: Requires 18+ consent and fits mobile viewport without overflow', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await uiLoginToPersonaEditor(page);

    const profilePage = new PersonaProfilePage(page);

    // Ensure no legacy fixed demographic inputs exist
    await expect(page.getByLabel('Birth date', { exact: true })).toHaveCount(0);
    await expect(page.getByLabel('Education', { exact: true })).toHaveCount(0);

    await profilePage.selfPromptInput.fill(
      'My name is Mali, age 28, female, living in Thailand. I enjoy cats, coffee, and reading books.'
    );
    await profilePage.analyzeWithAiButton.click();

    await expect(profilePage.errorAlert).toBeVisible();
    await expect(profilePage.errorAlert).toContainText('18');
    await assertZeroHorizontalOverflow(page, 'Persona Onboarding @ 390x844');
  });

  test('Test 2: Extracts dynamic identity nodes from free-form story and confirms into Discover', async ({
    page,
  }) => {
    await uiLoginToPersonaEditor(page);
    const profilePage = new PersonaProfilePage(page);
    const discoverPage = new PersonaDiscoverPage(page);

    await profilePage.selfPromptInput.fill(
      'My name is Mali, age 28, female, living in Thailand. I studied at Chulalongkorn University, work as a designer, and enjoy cats, coffee, hiking, and reading. MBTI INFP.'
    );
    await profilePage.adultConsentCheckbox.click();

    const extractionResponse = page.waitForResponse(
      (res) => res.url().endsWith('/v2/persona/extract') && res.request().method() === 'POST'
    );
    await profilePage.analyzeWithAiButton.click();
    const extracted = await checkedJson(await extractionResponse);

    expect(extracted.persona.self_profile.gender).toBe('female');
    expect(extracted.persona.self_profile.mbti).toBe('INFP');
    expect(extracted.persona.self_profile.discovered_attributes.length).toBeGreaterThan(0);

    // Review extracted nodes and tabs
    await expect(profilePage.selfIdentityTab).toBeVisible();
    await expect(profilePage.partnerPreferenceTab).toBeVisible();
    await expect(page.getByText('What we found about you', { exact: true })).toBeVisible();

    await profilePage.partnerPreferenceTab.click();
    await expect(page.getByText('Your ideal person', { exact: true })).toBeVisible();

    await profilePage.selfIdentityTab.click();
    await expect(profilePage.confirmAndFindMatchesButton).toBeVisible();

    const confirmResponse = page.waitForResponse(
      (res) => res.url().endsWith('/v2/persona/confirm') && res.request().method() === 'POST'
    );
    await profilePage.confirmAndFindMatchesButton.click();
    await checkedJson(await confirmResponse);

    await discoverPage.expectLoaded();
  });
});
