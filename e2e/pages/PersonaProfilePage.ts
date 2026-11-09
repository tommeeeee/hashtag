import { expect, Locator, Page } from '@playwright/test';

export class PersonaProfilePage {
  readonly page: Page;

  // Profile Photos component
  readonly profilePhotosContainer: Locator;

  // Story Editing mode locators (Prompt 1)
  readonly selfPromptInput: Locator;
  readonly adultConsentCheckbox: Locator;
  readonly analyzeWithAiButton: Locator;
  readonly cancelEditButton: Locator;
  readonly errorAlert: Locator;

  // Review / Saved Persona mode locators
  readonly selfIdentityTab: Locator;
  readonly partnerPreferenceTab: Locator;
  readonly editSelfStoryButton: Locator;
  readonly editPartnerPreferencesButton: Locator;
  readonly confirmAndFindMatchesButton: Locator;

  constructor(page: Page) {
    this.page = page;

    this.profilePhotosContainer = page.getByTestId('profile-photos');

    this.selfPromptInput = page.getByLabel('About you', { exact: true });
    this.adultConsentCheckbox = page.getByRole('checkbox', { name: 'I am 18 or older', exact: true });
    this.analyzeWithAiButton = page.getByRole('button', { name: 'Analyze with AI', exact: true });
    this.cancelEditButton = page.getByRole('button', { name: 'Cancel edit', exact: true });
    this.errorAlert = page.getByRole('alert');

    this.selfIdentityTab = page.getByRole('button', { name: 'Self identity nodes', exact: true });
    this.partnerPreferenceTab = page.getByRole('button', { name: 'Partner preference nodes', exact: true });
    this.editSelfStoryButton = page.getByRole('button', { name: 'Edit self story', exact: true });
    this.editPartnerPreferencesButton = page.getByRole('button', { name: 'Edit partner preferences', exact: true });
    this.confirmAndFindMatchesButton = page.getByRole('button', { name: 'Confirm and find matches', exact: true });
  }

  async expectEditorVisible(): Promise<void> {
    await expect(this.selfPromptInput).toBeVisible();
  }

  async extractAndConfirmStory(selfStory: string): Promise<void> {
    await this.expectEditorVisible();
    await this.selfPromptInput.fill(selfStory);
    const isChecked = await this.adultConsentCheckbox.getAttribute('aria-checked');
    if (isChecked !== 'true') {
      await this.adultConsentCheckbox.click();
    }
    const extractResponse = this.page.waitForResponse(
      (res) => res.url().endsWith('/v2/persona/extract') && res.request().method() === 'POST'
    );
    await this.analyzeWithAiButton.click();
    const extracted = await extractResponse;
    expect(extracted.ok()).toBeTruthy();

    await expect(this.confirmAndFindMatchesButton).toBeVisible();
    const confirmResponse = this.page.waitForResponse(
      (res) => res.url().endsWith('/v2/persona/confirm') && res.request().method() === 'POST'
    );
    await this.confirmAndFindMatchesButton.click();
    const confirmed = await confirmResponse;
    expect(confirmed.ok()).toBeTruthy();
  }
}
