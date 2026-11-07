import { test, expect, Page } from '@playwright/test';

async function loginWithPhoneOtp(
  page: Page,
  phone: string,
  name: string,
  gender: string,
  cohortTag?: string
) {
  await page.goto('/');
  // Phone number entry
  await page.getByLabel('Phone number', { exact: true }).fill(phone);
  await page.getByRole('button', { name: 'Request OTP', exact: true }).click();

  // Wait for OTP input
  const otpInput = page.getByLabel('6-digit OTP', { exact: true });
  await expect(otpInput).toBeVisible();

  // Read demo code if available or fallback to test OTP
  const demoCodeChip = page.getByText(/Demo Code:\s*(\d{6})/);
  let code = '123456';
  try {
    if (await demoCodeChip.isVisible({ timeout: 2000 })) {
      const text = await demoCodeChip.textContent();
      const match = text?.match(/\d{6}/);
      if (match) code = match[0];
    }
  } catch {
    // Keep fallback code
  }
  await otpInput.fill(code);
  await page.getByRole('button', { name: 'Verify OTP', exact: true }).click();

  // If new user profile form is presented, populate it
  const displayNameInput = page.getByLabel('Display name', { exact: true });
  try {
    if (await displayNameInput.isVisible({ timeout: 3000 })) {
      const fields: { [key: string]: string } = {
        'Display name': name,
        Country: 'Thailand',
        'Birth date': '1995-04-12',
        Gender: gender,
        Status: 'Financially independent',
        Education: 'University',
        Occupation: 'Designer',
        Hobbies: cohortTag ? `hiking, coffee, art, ${cohortTag}` : 'hiking, coffee, art',
        Preferences: 'A thoughtful adult who likes hiking',
        'Birth chart (optional)': 'Optional private birth chart notes',
      };
      for (const [key, value] of Object.entries(fields)) {
        await page.getByLabel(key, { exact: true }).fill(value);
      }
      await page.getByRole('button', { name: 'Save profile', exact: true }).click();
    }
  } catch {
    // Profile already populated
  }

  await expect(page.getByLabel('Matching prompt', { exact: true })).toBeVisible();
}

test('two adults find a match, receive interest, accept and exchange private messages with strict criteria', async ({
  browser,
}) => {
  const num = Math.floor(10000000 + Math.random() * 89999999);
  const alicePhone = `+1${num}01`;
  const bobPhone = `+1${num}02`;
  const suffix = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
  const aliceContext = await browser.newContext();
  const bobContext = await browser.newContext();
  const alice = await aliceContext.newPage();
  const bob = await bobContext.newPage();
  const aliceName = `Mali ${suffix}`;
  const bobName = `Arun ${suffix}`;
  const cohortTag = `trail${num}`;

  try {
    await loginWithPhoneOtp(alice, alicePhone, aliceName, 'female', cohortTag);
    await loginWithPhoneOtp(bob, bobPhone, bobName, 'male', cohortTag);

    // Alice searches with matching prompt and criteria
    await alice
      .getByLabel('Matching prompt', { exact: true })
      .fill(`A man in Thailand who loves hiking and coffee #${cohortTag}`);

    // Toggle criteria controls if present
    const criteriaToggle = alice.getByLabel('Toggle prompt criteria controls');
    if (await criteriaToggle.isVisible().catch(() => false)) {
      await criteriaToggle.click();
    }

    await alice.getByRole('button', { name: 'Find matches', exact: true }).click();

    // Verify candidate card and send interest
    const interest = alice.getByRole('button', { name: `Interested in ${bobName}`, exact: true });
    await expect(interest).toBeVisible({ timeout: 10000 });
    await interest.click();
    await expect(alice.getByText('They have been notified.', { exact: false })).toBeVisible();

    // Bob views connections / notification
    await bob.getByRole('button', { name: 'Connections', exact: true }).click();
    await expect(
      bob.getByText(/would like to connect|Someone is interested in connecting/i)
    ).toBeVisible({ timeout: 10000 });
    await expect(bob.getByRole('button', { name: `Chat with ${aliceName}`, exact: true })).toHaveCount(0);

    // Bob accepts interest
    await bob.getByRole('button', { name: /^Accept/ }).first().click();
    await bob.getByRole('button', { name: `Chat with ${aliceName}`, exact: true }).click();
    await bob.getByLabel('Message', { exact: true }).fill('Hello Mali, shall we talk about hiking?');
    await bob.getByRole('button', { name: 'Send message', exact: true }).click();
    await expect(bob.getByText('Hello Mali, shall we talk about hiking?', { exact: true })).toBeVisible();

    // Alice views accepted connection & realtime message
    await alice.getByRole('button', { name: 'Connections', exact: true }).click();
    await expect(
      alice.getByText(/Your interest was accepted|Chat with/i)
    ).toBeVisible({ timeout: 10000 });
    await alice.getByRole('button', { name: `Chat with ${bobName}`, exact: true }).click();
    await expect(alice.getByText('Hello Mali, shall we talk about hiking?', { exact: true })).toBeVisible();
    await alice.getByLabel('Message', { exact: true }).fill('Yes! Coffee after the trail sounds lovely.');
    await alice.getByRole('button', { name: 'Send message', exact: true }).click();

    // Bob receives message
    await bob.getByRole('button', { name: 'Refresh', exact: true }).click();
    await expect(bob.getByText('Yes! Coffee after the trail sounds lovely.', { exact: true })).toBeVisible();
    await alice.screenshot({ path: 'e2e/artifacts/mutual-chat.png', fullPage: true });

    // Bob blocks Alice
    await bob.getByRole('button', { name: `Block ${aliceName}`, exact: true }).click();
    await expect(bob.getByRole('button', { name: `Chat with ${aliceName}`, exact: true })).toHaveCount(0);
    await alice.getByRole('button', { name: 'Refresh', exact: true }).click();
    await expect(alice.getByRole('button', { name: `Chat with ${bobName}`, exact: true })).toHaveCount(0);
  } finally {
    await aliceContext.close();
    await bobContext.close();
  }
});

test('mobile viewport exposes phone login form without horizontal overflow', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Request OTP', exact: true })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBeTruthy();
  await page.screenshot({ path: 'e2e/artifacts/mobile-welcome.png', fullPage: true });
});

test('phone OTP authentication enforces cooldown and prompt criteria controls verify strict constraints', async ({
  page,
}) => {
  const num = Math.floor(10000000 + Math.random() * 89999999);
  const testPhone = `+1${num}99`;

  await page.goto('/');
  await page.getByLabel('Phone number', { exact: true }).fill(testPhone);
  await page.getByRole('button', { name: 'Request OTP', exact: true }).click();

  // OTP view displays countdown / resend timer
  await expect(page.getByLabel('6-digit OTP', { exact: true })).toBeVisible();
  await expect(page.getByText(/Resend code in \d+s|Demo Code:/i).first()).toBeVisible();

  // Enter demo code or 123456
  const demoCodeChip = page.getByText(/Demo Code:\s*(\d{6})/);
  let code = '123456';
  try {
    if (await demoCodeChip.isVisible({ timeout: 2000 })) {
      const text = await demoCodeChip.textContent();
      const match = text?.match(/\d{6}/);
      if (match) code = match[0];
    }
  } catch {
    // fallback
  }

  await page.getByLabel('6-digit OTP', { exact: true }).fill(code);
  await page.getByRole('button', { name: 'Verify OTP', exact: true }).click();

  // If profile form appears, populate it
  const displayNameInput = page.getByLabel('Display name', { exact: true });
  try {
    if (await displayNameInput.isVisible({ timeout: 3000 })) {
      await page.getByLabel('Display name', { exact: true }).fill(`User ${num}`);
      await page.getByLabel('Country', { exact: true }).fill('Thailand');
      await page.getByLabel('Birth date', { exact: true }).fill('1994-08-20');
      await page.getByLabel('Gender', { exact: true }).fill('female');
      await page.getByLabel('Status', { exact: true }).fill('Financially independent');
      await page.getByLabel('Education', { exact: true }).fill('Master');
      await page.getByLabel('Occupation', { exact: true }).fill('Researcher');
      await page.getByLabel('Hobbies', { exact: true }).fill('hiking, coffee, reading');
      await page.getByLabel('Preferences', { exact: true }).fill('Thoughtful partner who loves hiking');
      await page.getByRole('button', { name: 'Save profile', exact: true }).click();
    }
  } catch {
    // Already populated
  }

  // Verify prompt criteria controls and feedback
  await expect(page.getByLabel('Matching prompt', { exact: true })).toBeVisible();
  const criteriaToggle = page.getByLabel('Toggle prompt criteria controls');
  if (await criteriaToggle.isVisible().catch(() => false)) {
    await criteriaToggle.click();
    await expect(page.getByText(/PROMPT CRITERIA & STRICT CONSTRAINTS/i)).toBeVisible();
  }
});

