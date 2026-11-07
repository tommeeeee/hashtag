import { test, expect } from '@playwright/test';

function generateUniquePhone(): string {
  const digits = Math.floor(2000000000 + Math.random() * 7999999999);
  return `+1${digits}`;
}

test.describe('01 - Phone OTP Authentication & Session Lifecycle', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await page.evaluate(() => {
      window.localStorage.clear();
    });
    await page.reload();
  });

  test('Test 1: Phone Input Validation & OTP Step Transition', async ({ page }) => {
    // Verify welcome / sign-in header & initial state
    await expect(page.getByText('PRIVATE ACCESS')).toBeVisible();
    await expect(page.getByText('Sign in with Phone')).toBeVisible();
    await expect(page.getByText('18+ Verified')).toBeVisible();

    const phoneInput = page.getByTestId('phone-input');
    const requestOtpBtn = page.getByTestId('request-otp');

    // Verify Request OTP button is disabled when phone input is empty
    await expect(phoneInput).toHaveValue('');
    await expect(requestOtpBtn).toBeDisabled();

    // Enter an invalid short phone number and click Request OTP
    await phoneInput.fill('123');
    await expect(requestOtpBtn).toBeEnabled();
    await requestOtpBtn.click();

    // Verify alert shows validation error message
    const alert = page.getByRole('alert');
    await expect(alert).toBeVisible();
    await expect(alert).toContainText('Valid international phone number required');

    // Enter a valid unique E.164 phone number and request OTP
    const validPhone = generateUniquePhone();
    await phoneInput.fill(validPhone);
    await requestOtpBtn.click();

    // Verify transition to VERIFICATION step
    await expect(page.getByText('VERIFICATION')).toBeVisible();
    await expect(page.getByText('Enter verification code')).toBeVisible();
    await expect(page.getByText(`Enter the 6-digit OTP sent to ${validPhone}.`)).toBeVisible();
    await expect(page.getByTestId('otp-input')).toBeVisible();
    await expect(page.getByText(/Demo Code: \d{6}/)).toBeVisible();
    await expect(page.getByText(/Resend code in \d+s/)).toBeVisible();
  });

  test('Test 2: Change Phone Number & Invalid OTP Handling', async ({ page }) => {
    const firstPhone = generateUniquePhone();
    const phoneInput = page.getByTestId('phone-input');
    const requestOtpBtn = page.getByTestId('request-otp');

    await phoneInput.fill(firstPhone);
    await requestOtpBtn.click();

    await expect(page.getByText('Enter verification code')).toBeVisible();

    // Click Change phone number -> verify it returns to PRIVATE ACCESS and clears OTP/error state
    const changePhoneBtn = page.getByTestId('change-phone');
    await expect(changePhoneBtn).toBeVisible();
    await changePhoneBtn.click();

    await expect(page.getByText('PRIVATE ACCESS')).toBeVisible();
    await expect(page.getByText('Sign in with Phone')).toBeVisible();
    await expect(page.getByRole('alert')).toHaveCount(0);

    // Request OTP with a new unique phone number
    const secondPhone = generateUniquePhone();
    await phoneInput.fill(secondPhone);
    await requestOtpBtn.click();

    await expect(page.getByText('Enter verification code')).toBeVisible();
    const demoChip = page.getByText(/Demo Code: \d{6}/);
    await expect(demoChip).toBeVisible();
    const demoText = (await demoChip.textContent()) || '';
    const match = demoText.match(/Demo Code: (\d{6})/);
    const actualCode = match ? match[1] : '';

    // Enter a wrong 6-digit code
    const wrongCode = actualCode === '000000' ? '999999' : '000000';
    const otpInput = page.getByTestId('otp-input');
    await otpInput.fill(wrongCode);

    const verifyOtpBtn = page.getByTestId('verify-otp');
    await expect(verifyOtpBtn).toBeEnabled();
    await verifyOtpBtn.click();

    // Verify alert displays invalid OTP error
    const alert = page.getByRole('alert');
    await expect(alert).toBeVisible();
    await expect(alert).toContainText('OTP is incorrect');
  });

  test('Test 3: Successful OTP Login, Session Persistence Across Page Reload & Logout', async ({ page }) => {
    const validPhone = generateUniquePhone();
    await page.getByTestId('phone-input').fill(validPhone);
    await page.getByTestId('request-otp').click();

    await expect(page.getByText('Enter verification code')).toBeVisible();
    const demoChip = page.getByText(/Demo Code: \d{6}/);
    await expect(demoChip).toBeVisible();
    const demoText = (await demoChip.textContent()) || '';
    const match = demoText.match(/Demo Code: (\d{6})/);
    expect(match).not.toBeNull();
    const demoCode = match![1];

    const otpInput = page.getByTestId('otp-input');
    await otpInput.fill(demoCode);
    await page.getByTestId('verify-otp').click();

    // Verify the user is logged in
    const logoutBtn = page.getByTestId('tab-logout');
    await expect(logoutBtn).toBeVisible();
    await expect(page.getByTestId('tab-discover')).toBeVisible();
    await expect(page.getByTestId('tab-connections')).toBeVisible();
    await expect(page.getByTestId('tab-profile')).toBeVisible();

    const tokenBeforeReload = await page.evaluate(() => window.localStorage.getItem('hastag_token'));
    expect(tokenBeforeReload).toBeTruthy();

    const userBeforeReload = await page.evaluate(() => window.localStorage.getItem('hastag_user'));
    expect(userBeforeReload).toBeTruthy();

    // Reload the page and verify session is automatically restored from localStorage
    await page.reload();
    await expect(page.getByTestId('tab-logout')).toBeVisible();
    await expect(page.getByText('Sign in with Phone')).toHaveCount(0);

    const tokenAfterReload = await page.evaluate(() => window.localStorage.getItem('hastag_token'));
    expect(tokenAfterReload).toBe(tokenBeforeReload);

    // Click Log out and verify session is cleared and Sign in with Phone card is visible again
    await page.getByTestId('tab-logout').click();
    await expect(page.getByText('PRIVATE ACCESS')).toBeVisible();
    await expect(page.getByText('Sign in with Phone')).toBeVisible();
    await expect(page.getByTestId('tab-logout')).toHaveCount(0);

    const tokenAfterLogout = await page.evaluate(() => window.localStorage.getItem('hastag_token'));
    expect(tokenAfterLogout).toBeNull();

    const userAfterLogout = await page.evaluate(() => window.localStorage.getItem('hastag_user'));
    expect(userAfterLogout).toBeNull();
  });
});
