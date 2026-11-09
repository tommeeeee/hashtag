import { expect, Locator, Page } from '@playwright/test';

export type AppTab = 'Discover' | 'History' | 'Connections' | 'Profile';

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
  readonly badgeAdults18Plus: Locator;
  readonly topLogoutButton: Locator;
  readonly discoverTab: Locator;
  readonly historyTab: Locator;
  readonly connectionsTab: Locator;
  readonly profileTab: Locator;

  constructor(page: Page) {
    this.page = page;

    // Phone step
    this.phoneInput = page.getByTestId('phone-input');
    this.requestOtpButton = page.getByTestId('request-otp');

    // OTP step
    this.otpInput = page.getByTestId('otp-input');
    this.demoCodeChip = page.getByText(/Demo Code:\s*(\d{6})/);
    this.verifyOtpButton = page.getByTestId('verify-otp');
    this.resendTimerChip = page.getByText(/Resend code in \d+s/);
    this.resendOtpButton = page.getByTestId('resend-otp');
    this.changePhoneButton = page.getByTestId('change-phone');

    // Error alert
    this.errorAlert = page.getByRole('alert');

    // Header & 4-Tab Segmented Navigation
    this.badgeAdults18Plus = page.getByText('Adults 18+', { exact: true });
    this.topLogoutButton = page.getByTestId('tab-logout');
    this.discoverTab = page.getByTestId('tab-discover');
    this.historyTab = page.getByTestId('tab-history');
    this.connectionsTab = page.getByTestId('tab-connections');
    this.profileTab = page.getByTestId('tab-profile');
  }

  async goto(): Promise<void> {
    await this.page.goto('/');
    const skipIntro = this.page.getByTestId('intro-skip');
    if (await skipIntro.isVisible().catch(() => false)) await skipIntro.click();
  }

  async requestOtp(phone: string): Promise<void> {
    await this.phoneInput.fill(phone);
    await this.requestOtpButton.click();
    await expect(this.otpInput).toBeVisible();
  }

  async extractDemoCode(fallback = '123456'): Promise<string> {
    const existing = await this.otpInput.inputValue();
    if (existing && /^\d{6}$/.test(existing.trim())) {
      return existing.trim();
    }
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

  async navigateToTab(tab: AppTab): Promise<void> {
    if (tab === 'Discover') {
      await this.discoverTab.click();
    } else if (tab === 'History') {
      await this.historyTab.click();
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
