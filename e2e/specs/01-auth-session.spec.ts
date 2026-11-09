import { test, expect } from '@playwright/test';
import { AuthPage } from '../pages/AuthPage';
import { generateUniquePhone } from '../fixtures/test-helpers';

test.describe('01 - Phone OTP Authentication & Session Lifecycle', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await page.evaluate(() => {
      window.localStorage.clear();
    });
    await page.reload();
    await expect(page.getByTestId('intro-screen')).toBeVisible();
    await page.getByTestId('intro-skip').click();
  });

  test('Test 1: Phone Input Validation & OTP Step Transition', async ({ page }) => {
    const authPage = new AuthPage(page);

    await expect(page.getByText('PRIVATE ACCESS')).toBeVisible();
    await expect(page.getByText('Sign in with Phone')).toBeVisible();
    await expect(authPage.badgeAdults18Plus).toBeVisible();

    await expect(authPage.phoneInput).toHaveValue('');
    await expect(authPage.requestOtpButton).toBeDisabled();

    // Invalid short phone number triggers validation error
    await authPage.phoneInput.fill('123');
    await expect(authPage.requestOtpButton).toBeEnabled();
    await authPage.requestOtpButton.click();

    await expect(authPage.errorAlert).toBeVisible();
    await expect(authPage.errorAlert).toContainText('Valid international phone number required');

    // Valid unique E.164 phone number transitions to OTP step
    const validPhone = generateUniquePhone();
    await authPage.phoneInput.fill(validPhone);
    await authPage.requestOtpButton.click();

    await expect(page.getByText('VERIFICATION')).toBeVisible();
    await expect(page.getByText('Enter verification code')).toBeVisible();
    await expect(page.getByText(`Enter the 6-digit OTP sent to ${validPhone}.`)).toBeVisible();
    await expect(authPage.otpInput).toBeVisible();
    await expect(authPage.demoCodeChip).toBeVisible();
    await expect(authPage.resendTimerChip).toBeVisible();
  });

  test('Test 2: Change Phone Number & Invalid OTP Handling', async ({ page }) => {
    const authPage = new AuthPage(page);
    const firstPhone = generateUniquePhone();

    await authPage.requestOtp(firstPhone);
    await expect(page.getByText('Enter verification code')).toBeVisible();

    await authPage.changePhoneNumber();
    await expect(page.getByText('PRIVATE ACCESS')).toBeVisible();
    await expect(authPage.errorAlert).toHaveCount(0);

    const secondPhone = generateUniquePhone();
    await authPage.requestOtp(secondPhone);

    const actualCode = await authPage.extractDemoCode();
    const wrongCode = actualCode === '000000' ? '999999' : '000000';
    await authPage.otpInput.fill(wrongCode);
    await authPage.verifyOtpButton.click();

    await expect(authPage.errorAlert).toBeVisible();
    await expect(authPage.errorAlert).toContainText('OTP is incorrect');
  });

  test('Test 3: Successful OTP Login, 4-Tab Navigation, Session Persistence & Logout', async ({
    page,
  }) => {
    const authPage = new AuthPage(page);
    const phone = generateUniquePhone();

    await authPage.loginWithPhone(phone);

    // Verify all 4 segmented navigation tabs & Profile onboarding editor
    await expect(authPage.discoverTab).toBeVisible();
    await expect(authPage.historyTab).toBeVisible();
    await expect(authPage.connectionsTab).toBeVisible();
    await expect(authPage.profileTab).toBeVisible();
    await expect(page.getByLabel('About you', { exact: true })).toBeVisible();

    // Reload page and verify session persists
    await page.reload();
    await expect(authPage.topLogoutButton).toBeVisible();
    await expect(authPage.discoverTab).toBeVisible();

    // Log out and verify return to Sign-In
    await authPage.logout();
    await expect(page.getByText('Sign in with Phone')).toBeVisible();
  });
});
