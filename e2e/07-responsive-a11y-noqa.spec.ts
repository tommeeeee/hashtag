import { test, expect, Page } from '@playwright/test';

const VIEWPORTS = [
  { name: 'Mobile (390x844)', width: 390, height: 844 },
  { name: 'Tablet (768x1024)', width: 768, height: 1024 },
  { name: 'Desktop (1280x800)', width: 1280, height: 800 },
] as const;

function randomPhone(): string {
  // Valid 11-digit E.164 phone number (+1 + 10 digits)
  const suffix = Math.floor(2000000000 + Math.random() * 7999999999);
  return `+1${suffix}`;
}

async function assertZeroHorizontalOverflow(page: Page, contextLabel: string) {
  const metrics = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
    bodyScrollWidth: document.body ? document.body.scrollWidth : 0,
  }));

  expect(
    metrics.scrollWidth,
    `Expected zero horizontal overflow on ${contextLabel} (scrollWidth=${metrics.scrollWidth}, innerWidth=${metrics.innerWidth})`
  ).toBeLessThanOrEqual(metrics.innerWidth);
}

async function loginAndOnboardUser(page: Page, displayName: string) {
  const phone = randomPhone();
  await page.goto('/');

  await expect(page.getByText('Sign in with Phone')).toBeVisible();
  const phoneInput = page.getByTestId('phone-input');
  await expect(phoneInput).toBeVisible();
  await phoneInput.fill(phone);

  const requestOtpBtn = page.getByTestId('request-otp');
  await expect(requestOtpBtn).toBeEnabled();
  await requestOtpBtn.click();

  await expect(page.getByText('Enter verification code')).toBeVisible();
  const otpInput = page.getByTestId('otp-input');
  await expect(otpInput).toBeVisible();

  // In demo mode, OTP is auto-filled from demo_code; ensure 6 digits are present
  const currentOtp = await otpInput.inputValue();
  if (!currentOtp || currentOtp.trim().length !== 6) {
    const demoText = await page.getByText(/Demo Code:\s*\d{6}/).textContent();
    const code = demoText?.match(/(\d{6})/)?.[1] || '123456';
    await otpInput.fill(code);
  }

  const verifyOtpBtn = page.getByTestId('verify-otp');
  await expect(verifyOtpBtn).toBeEnabled();
  await verifyOtpBtn.click();

  // New user lands on Profile screen
  await expect(page.getByText('Start with who you are.')).toBeVisible();

  await page.getByTestId('profile-display_name').fill(displayName);
  await page.getByTestId('profile-country').fill('Thailand');
  await page.getByTestId('profile-birth_date').fill('1995-06-15');
  await page.getByTestId('profile-gender').fill('Non-binary');
  await page.getByTestId('profile-status').fill('Independent');
  await page.getByTestId('profile-education').fill('M.Sc. Human-Computer Interaction');
  await page.getByTestId('profile-occupation').fill('Accessibility Architect');
  await page.getByTestId('profile-hobbies').fill('Hiking, Coffee, Design Systems');
  await page.getByTestId('profile-preferences').fill('Looking for thoughtful conversations and mutual respect.');

  const saveProfileBtn = page.getByTestId('save-profile');
  await expect(saveProfileBtn).toBeEnabled();
  await saveProfileBtn.click();

  // Saving profile navigates to Discover screen
  await expect(page.getByText('Start with what matters.')).toBeVisible();
  return phone;
}

test.describe('07 - Responsive Viewports, A11y Roles & No-QA Gatekeeper Contract', () => {
  test('Test 1: Multi-Viewport Responsive Layout Integrity (Mobile 390x844, Tablet 768x1024, Desktop 1280x800)', async ({ page }) => {
    // Part A: Verify zero horizontal overflow on unauthenticated Sign in with Phone screen across all 3 viewports
    await page.goto('/');
    await expect(page.getByText('Sign in with Phone')).toBeVisible();

    for (const vp of VIEWPORTS) {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      await expect(page.getByText('Sign in with Phone')).toBeVisible();
      await expect(page.getByTestId('phone-input')).toBeVisible();
      await assertZeroHorizontalOverflow(page, `Unauthenticated Sign-In @ ${vp.name}`);
    }

    // Part B: Log in and onboard user, then verify zero horizontal overflow across all 3 authenticated tabs on all 3 viewports
    await page.setViewportSize({ width: 390, height: 844 });
    await loginAndOnboardUser(page, 'Aria Responsive');

    const tabs = [
      {
        tabTestId: 'tab-discover',
        tabName: 'Discover',
        heading: 'Start with what matters.',
      },
      {
        tabTestId: 'tab-connections',
        tabName: 'Connections',
        heading: 'A connection starts with two yeses.',
      },
      {
        tabTestId: 'tab-profile',
        tabName: 'Profile',
        heading: 'Start with who you are.',
      },
    ] as const;

    for (const vp of VIEWPORTS) {
      await page.setViewportSize({ width: vp.width, height: vp.height });

      for (const t of tabs) {
        const tabBtn = page.getByTestId(t.tabTestId);
        await expect(tabBtn).toBeVisible();
        await tabBtn.click();

        await expect(page.getByText(t.heading)).toBeVisible();
        await assertZeroHorizontalOverflow(page, `Authenticated ${t.tabName} Tab @ ${vp.name}`);
      }
    }
  });

  test('Test 2: Accessibility (A11y) Roles, Labels, Header Branding & Navigation Contract', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/');

    // 1. Verify Header Branding & Adult Verification Badge on unauthenticated welcome view
    await expect(page.getByText('hastag#').first()).toBeVisible();
    await expect(page.getByText(/18\+\s*Verified/i)).toBeVisible();
    await expect(page.getByText(/PRIVATE ACCESS|PRIVATE INTRODUCTIONS/i)).toBeVisible();

    // 2. Verify Editorial Hero copy
    await expect(page.getByText('A LITTLE INTENTION GOES A LONG WAY')).toBeVisible();
    await expect(page.getByText(/Your kind of person\./)).toBeVisible();
    await expect(page.getByText(/In your own words\./)).toBeVisible();

    // 3. Verify Unauthenticated A11y Roles & Labels
    const phoneInput = page.getByLabel('Phone number');
    await expect(phoneInput).toBeVisible();
    const requestOtpBtn = page.getByRole('button', { name: 'Request OTP' });
    await expect(requestOtpBtn).toBeVisible();
    await expect(requestOtpBtn).toBeDisabled();

    // 4. Verify Footer contract on Unauthenticated screen
    const footerText = 'hastag# · Made for mutual interest. Share only what feels right.';
    await expect(page.getByText(footerText)).toBeVisible();

    // 5. Log in & onboard user to verify authenticated navigation contract & A11y roles
    const phone = await loginAndOnboardUser(page, 'Liam A11y');

    // Top bar branding & logout button role
    await expect(page.getByText('hastag#').first()).toBeVisible();
    const topLogoutBtn = page.getByTestId('tab-logout');
    await expect(topLogoutBtn).toBeVisible();
    await expect(topLogoutBtn).toHaveAttribute('role', 'button');

    // Navigation buttons have accessible button roles and labels
    const discoverTab = page.getByRole('button', { name: 'Discover', exact: true });
    const connectionsTab = page.getByRole('button', { name: 'Connections', exact: true });
    const profileTab = page.getByRole('button', { name: 'Profile', exact: true });

    await expect(discoverTab).toBeVisible();
    await expect(connectionsTab).toBeVisible();
    await expect(profileTab).toBeVisible();

    // Verify Discover screen A11y labels & footer
    await discoverTab.click();
    await expect(page.getByText('Start with what matters.')).toBeVisible();
    await expect(page.getByLabel('Matching prompt')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Find matches' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Toggle prompt criteria controls' })).toBeVisible();
    await expect(page.getByText(footerText)).toBeVisible();

    // Switch to Connections screen and verify A11y roles, labels & footer
    await connectionsTab.click();
    await expect(page.getByText('A connection starts with two yeses.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Refresh' })).toBeVisible();
    await expect(page.getByRole('button', { name: /Notifications drawer/i })).toBeVisible();
    await expect(page.getByText('Interested in you')).toBeVisible();
    await expect(page.getByText('Your conversations')).toBeVisible();
    await expect(page.getByText(footerText)).toBeVisible();

    // Switch to Profile screen and verify A11y roles, labels & footer
    await profileTab.click();
    await expect(page.getByText('Start with who you are.')).toBeVisible();
    await expect(page.getByTestId('profile-phone')).toHaveText(phone);
    await expect(page.getByLabel('Display name')).toHaveValue('Liam A11y');
    await expect(page.getByRole('button', { name: 'Save profile' })).toBeVisible();
    await expect(page.getByText(footerText)).toBeVisible();
  });
});
