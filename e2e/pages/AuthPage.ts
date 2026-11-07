import { expect, Locator, Page } from '@playwright/test';

export class AuthPage {
  readonly page: Page;

  // Phone step locators
  readonly phoneInput: Locator;
  readonly requestOtpButton: Locator;

  // OTP step locators
  readonly otpInput: Locator;
  readonly demoCodeChip: Locator;
  readonly verifyOtpButton: Locator;
  readonly resendTimerChip: Locator;
  readonly resendOtpButton: Locator;
  readonly changePhoneButton: Locator;

  // Alerts & Header/Navigation locators
  readonly errorAlert: Locator;
  readonly badge18Plus: Locator;
  readonly topLogoutButton: Locator;
  readonly discoverTab: Locator;
  readonly connectionsTab: Locator;
  readonly profileTab: Locator;

  constructor(page: Page) {
    this.page = page;

    // Phone step
    this.phoneInput = page.getByLabel('Phone number', { exact: true });
    this.requestOtpButton = page.getByRole('button', { name: 'Request OTP', exact: true });

    // OTP step
    this.otpInput = page.getByLabel('6-digit OTP', { exact: true });
    this.demoCodeChip = page.getByText(/Demo Code:\s*(\d{6})/);
    this.verifyOtpButton = page.getByRole('button', { name: 'Verify OTP', exact: true });
    this.resendTimerChip = page.getByText(/Resend code in \d+s/);
    this.resendOtpButton = page.getByRole('button', { name: 'Resend OTP', exact: true });
    this.changePhoneButton = page.getByRole('button', { name: 'Change phone number', exact: true });

    // Error alert
    this.errorAlert = page.getByRole('alert');

    // Header & Segmented Navigation
    this.badge18Plus = page.getByText('18+ Verified', { exact: true });
    this.topLogoutButton = page.getByTestId('tab-logout');
    this.discoverTab = page.getByRole('button', { name: 'Discover', exact: true });
    this.connectionsTab = page.getByRole('button', { name: 'Connections', exact: true });
    this.profileTab = page.getByRole('button', { name: 'Profile', exact: true });
  }

  async goto(): Promise<void> {
    await this.page.goto('/');
  }

  async requestOtp(phone: string): Promise<void> {
    await this.phoneInput.fill(phone);
    await this.requestOtpButton.click();
    await expect(this.otpInput).toBeVisible();
  }

  async extractDemoCode(fallback = '123456'): Promise<string> {
    try {
      if (await this.demoCodeChip.isVisible({ timeout: 2500 })) {
        const text = await this.demoCodeChip.textContent();
        const match = text?.match(/Demo Code:\s*(\d{6})/);
        if (match && match[1]) {
          return match[1];
        }
      }
    } catch {
      // Fallback to default test OTP
    }
    return fallback;
  }

  async verifyOtp(code?: string): Promise<void> {
    const resolvedCode = code ?? (await this.extractDemoCode());
    await this.otpInput.fill(resolvedCode);
    await this.verifyOtpButton.click();
  }

  async loginWithPhone(phone: string, explicitCode?: string): Promise<string> {
    await this.requestOtp(phone);
    const code = explicitCode ?? (await this.extractDemoCode());
    await this.verifyOtp(code);
    return code;
  }

  async changePhoneNumber(): Promise<void> {
    await this.changePhoneButton.click();
    await expect(this.phoneInput).toBeVisible();
  }

  async navigateToTab(tab: 'Discover' | 'Connections' | 'Profile'): Promise<void> {
    if (tab === 'Discover') {
      await this.discoverTab.click();
    } else if (tab === 'Connections') {
      await this.connectionsTab.click();
    } else {
      await this.profileTab.click();
    }
  }

  async logout(): Promise<void> {
    await this.topLogoutButton.click();
    await expect(this.phoneInput).toBeVisible();
  }
}
