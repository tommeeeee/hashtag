import { expect, Locator, Page } from '@playwright/test';

export interface ProfileFormValues {
  displayName: string;
  country: string;
  birthDate: string;
  gender: string;
  status: string;
  education: string;
  occupation: string;
  hobbies: string;
  preferences: string;
  birthChart?: string;
}

export class ProfilePage {
  readonly page: Page;

  // Account Overview locators
  readonly accountPhone: Locator;
  readonly accountStatus: Locator;
  readonly logoutButton: Locator;

  // 10 Profile form inputs
  readonly displayNameInput: Locator;
  readonly countryInput: Locator;
  readonly birthDateInput: Locator;
  readonly genderInput: Locator;
  readonly statusInput: Locator;
  readonly educationInput: Locator;
  readonly occupationInput: Locator;
  readonly hobbiesInput: Locator;
  readonly preferencesInput: Locator;
  readonly birthChartInput: Locator;

  // Natal chart image upload & AI reading locators
  readonly uploadNatalChartButton: Locator;
  readonly sampleNatalChartButton: Locator;
  readonly natalChartReadingCard: Locator;

  // Form actions & alerts
  readonly saveProfileButton: Locator;
  readonly retryLoadButton: Locator;
  readonly errorAlert: Locator;

  constructor(page: Page) {
    this.page = page;

    // Account Overview
    this.accountPhone = page.getByTestId('profile-phone');
    this.accountStatus = page.getByTestId('profile-status');
    this.logoutButton = page.getByTestId('logout-button');

    // 10 Profile inputs
    this.displayNameInput = page.getByLabel('Display name', { exact: true });
    this.countryInput = page.getByLabel('Country', { exact: true });
    this.birthDateInput = page.getByLabel('Birth date', { exact: true });
    this.genderInput = page.getByLabel('Gender', { exact: true });
    this.statusInput = page.getByLabel('Status', { exact: true });
    this.educationInput = page.getByLabel('Education', { exact: true });
    this.occupationInput = page.getByLabel('Occupation', { exact: true });
    this.hobbiesInput = page.getByLabel('Hobbies', { exact: true });
    this.preferencesInput = page.getByLabel('Preferences', { exact: true });
    this.birthChartInput = page.getByLabel('Birth chart (optional)', { exact: true });

    // Natal chart image actions
    this.uploadNatalChartButton = page.getByTestId('upload-natal-chart-image');
    this.sampleNatalChartButton = page.getByTestId('sample-natal-chart-image');
    this.natalChartReadingCard = page.getByTestId('natal-chart-reading-card');

    // Actions & alerts
    this.saveProfileButton = page.getByRole('button', { name: 'Save profile', exact: true });
    this.retryLoadButton = page.getByRole('button', { name: 'Retry loading profile', exact: true });
    this.errorAlert = page.getByRole('alert');
  }

  async expectLoaded(): Promise<void> {
    await expect(this.displayNameInput).toBeVisible();
  }

  async fillProfileForm(values: Partial<ProfileFormValues>): Promise<void> {
    if (values.displayName !== undefined) {
      await this.displayNameInput.fill(values.displayName);
    }
    if (values.country !== undefined) {
      await this.countryInput.fill(values.country);
    }
    if (values.birthDate !== undefined) {
      await this.birthDateInput.fill(values.birthDate);
    }
    if (values.gender !== undefined) {
      await this.genderInput.fill(values.gender);
    }
    if (values.status !== undefined) {
      await this.statusInput.fill(values.status);
    }
    if (values.education !== undefined) {
      await this.educationInput.fill(values.education);
    }
    if (values.occupation !== undefined) {
      await this.occupationInput.fill(values.occupation);
    }
    if (values.hobbies !== undefined) {
      await this.hobbiesInput.fill(values.hobbies);
    }
    if (values.preferences !== undefined) {
      await this.preferencesInput.fill(values.preferences);
    }
    if (values.birthChart !== undefined) {
      await this.birthChartInput.fill(values.birthChart);
    }
  }

  async saveProfile(): Promise<void> {
    await this.saveProfileButton.click();
  }

  async populateAndSave(values: ProfileFormValues): Promise<void> {
    await this.expectLoaded();
    await this.fillProfileForm(values);
    await this.saveProfile();
  }

  async trySampleNatalChartImage(): Promise<void> {
    await this.sampleNatalChartButton.click();
    await expect(this.natalChartReadingCard).toBeVisible();
  }

  async logoutFromProfile(): Promise<void> {
    await this.logoutButton.click();
  }
}
