import { test, expect, Page } from '@playwright/test';

function generateUniquePhone(): string {
  const digits = Math.floor(2000000000 + Math.random() * 7999999999);
  return `+1${digits}`;
}

async function loginAndCompleteProfile(
  page: Page,
  phone: string,
  name: string,
  gender: string,
  cohortTag: string
) {
  await page.goto('/');

  // Step 1: Enter phone number and request OTP
  const phoneInput = page.getByLabel('Phone number', { exact: true });
  await expect(phoneInput).toBeVisible();
  await phoneInput.fill(phone);

  const requestOtpBtn = page.getByRole('button', { name: 'Request OTP', exact: true });
  await expect(requestOtpBtn).toBeEnabled();
  await requestOtpBtn.click();

  // Step 2: Verify OTP
  const otpInput = page.getByLabel('6-digit OTP', { exact: true });
  await expect(otpInput).toBeVisible();

  const demoCodeChip = page.getByText(/Demo Code:\s*(\d{6})/);
  let code = '123456';
  try {
    if (await demoCodeChip.isVisible({ timeout: 2500 })) {
      const text = await demoCodeChip.textContent();
      const match = text?.match(/\d{6}/);
      if (match) code = match[0];
    }
  } catch {
    // Fallback to default test OTP
  }

  await otpInput.fill(code);
  const verifyOtpBtn = page.getByRole('button', { name: 'Verify OTP', exact: true });
  await expect(verifyOtpBtn).toBeEnabled();
  await verifyOtpBtn.click();

  // Step 3: Populate profile form for new user
  const displayNameInput = page.getByLabel('Display name', { exact: true });
  await expect(displayNameInput).toBeVisible({ timeout: 10000 });

  const fields: Record<string, string> = {
    'Display name': name,
    Country: 'Thailand',
    'Birth date': '1995-04-12',
    Gender: gender,
    Status: 'Financially independent',
    Education: 'University',
    Occupation: 'Designer',
    Hobbies: `hiking, coffee, ${cohortTag}`,
    Preferences: 'A thoughtful adult who loves hiking and coffee',
    'Birth chart (optional)': 'Optional private birth chart notes',
  };

  for (const [label, value] of Object.entries(fields)) {
    await page.getByLabel(label, { exact: true }).fill(value);
  }

  const saveBtn = page.getByRole('button', { name: 'Save profile', exact: true });
  await expect(saveBtn).toBeEnabled();
  await saveBtn.click();

  // Confirm navigation to Discover screen
  await expect(page.getByLabel('Matching prompt', { exact: true })).toBeVisible({ timeout: 10000 });
}

test.describe('05 - Social Interest, Decline, Mutual Accept, Chat & Block Flows', () => {
  test('Test 1: Express Interest & Recipient Decline Flow (No Chat Unlocked)', async ({ browser }) => {
    const cohortTag = 'kayak' + Math.floor(100000 + Math.random() * 899999);
    const suffix = `${Date.now().toString().slice(-5)}-${Math.floor(100 + Math.random() * 899)}`;
    const userAPhone = generateUniquePhone();
    const userBPhone = generateUniquePhone();
    const userAName = `Niran ${suffix}`;
    const userBName = `Kanda ${suffix}`;

    const userAContext = await browser.newContext();
    const userBContext = await browser.newContext();
    const userA = await userAContext.newPage();
    const userB = await userBContext.newPage();

    try {
      await loginAndCompleteProfile(userA, userAPhone, userAName, 'female', cohortTag);
      await loginAndCompleteProfile(userB, userBPhone, userBName, 'male', cohortTag);

      // userA searches in Discover with prompt containing shared cohortTag
      const promptInput = userA.getByLabel('Matching prompt', { exact: true });
      await promptInput.fill(`Someone in Thailand who loves hiking #${cohortTag}`);

      const findMatchesBtn = userA.getByRole('button', { name: 'Find matches', exact: true });
      await expect(findMatchesBtn).toBeEnabled();
      await findMatchesBtn.click();

      // userA sees userB and clicks Interested in userBName
      const interestBtn = userA.getByRole('button', { name: `Interested in ${userBName}`, exact: true });
      await expect(interestBtn).toBeVisible({ timeout: 15000 });
      await interestBtn.click();

      // Verify userA sees "Interest sent ✓" and notification confirmation text
      await expect(userA.getByText('Interest sent ✓', { exact: true })).toBeVisible();
      await expect(
        userA.getByText('They have been notified. You can chat after they accept.', { exact: true })
      ).toBeVisible();

      // userB opens Connections tab
      await userB.getByRole('button', { name: 'Connections', exact: true }).click();
      await expect(userB.getByText('Interested in you', { exact: true })).toBeVisible();

      // Verify Interested in you shows "${userAName} would like to connect." and Accept / Decline buttons
      await expect(
        userB.getByText(`${userAName} would like to connect.`, { exact: true })
      ).toBeVisible({ timeout: 10000 });

      const acceptBtn = userB.getByRole('button', { name: /^Accept interest/ }).first();
      const declineBtn = userB.getByRole('button', { name: /^Decline interest/ }).first();
      await expect(acceptBtn).toBeVisible();
      await expect(declineBtn).toBeVisible();

      // userB clicks Decline
      await declineBtn.click();

      // Verify the pending interest is removed from Interested in you and NO conversation is created
      await expect(
        userB.getByText(`${userAName} would like to connect.`, { exact: true })
      ).toHaveCount(0);
      await expect(userB.getByText('No pending interest yet.', { exact: true })).toBeVisible();
      await expect(
        userB.getByText('When interest is mutual, your chat appears here.', { exact: true })
      ).toBeVisible();
      await expect(
        userB.getByRole('button', { name: `Chat with ${userAName}`, exact: true })
      ).toHaveCount(0);
    } finally {
      await userAContext.close();
      await userBContext.close();
    }
  });

  test('Test 2: Express Interest, Mutual Accept, Two-Way Private Messaging & Block User', async ({
    browser,
  }) => {
    const cohortTag = 'glacier' + Math.floor(100000 + Math.random() * 899999);
    const suffix = `${Date.now().toString().slice(-5)}-${Math.floor(100 + Math.random() * 899)}`;
    const alicePhone = generateUniquePhone();
    const bobPhone = generateUniquePhone();
    const aliceName = `Alice ${suffix}`;
    const bobName = `Bob ${suffix}`;

    const aliceContext = await browser.newContext();
    const bobContext = await browser.newContext();
    const alice = await aliceContext.newPage();
    const bob = await bobContext.newPage();

    try {
      await loginAndCompleteProfile(alice, alicePhone, aliceName, 'female', cohortTag);
      await loginAndCompleteProfile(bob, bobPhone, bobName, 'male', cohortTag);

      // alice searches for bob using shared cohortTag
      await alice
        .getByLabel('Matching prompt', { exact: true })
        .fill(`A man in Thailand who loves hiking #${cohortTag}`);
      await alice.getByRole('button', { name: 'Find matches', exact: true }).click();

      const interestBtn = alice.getByRole('button', { name: `Interested in ${bobName}`, exact: true });
      await expect(interestBtn).toBeVisible({ timeout: 15000 });
      await interestBtn.click();

      await expect(alice.getByText('Interest sent ✓', { exact: true })).toBeVisible();
      await expect(
        alice.getByText('They have been notified. You can chat after they accept.', { exact: true })
      ).toBeVisible();

      // bob goes to Connections, sees alice in Interested in you, and clicks Accept
      await bob.getByRole('button', { name: 'Connections', exact: true }).click();
      await expect(
        bob.getByText(`${aliceName} would like to connect.`, { exact: true })
      ).toBeVisible({ timeout: 10000 });

      const acceptBtn = bob.getByRole('button', { name: /^Accept interest/ }).first();
      await expect(acceptBtn).toBeVisible();
      await acceptBtn.click();

      // Verify Chat with ${aliceName} appears in Your conversations for bob
      const bobChatBtn = bob.getByRole('button', { name: `Chat with ${aliceName}`, exact: true });
      await expect(bobChatBtn).toBeVisible({ timeout: 10000 });

      // bob opens Chat with ${aliceName}, sees empty state, types a message, and clicks Send message
      await bobChatBtn.click();
      await expect(
        bob.getByText('Say hello. A thoughtful first message can go a long way.', { exact: true })
      ).toBeVisible();

      const bobFirstMessage = `Hi ${aliceName}, excited to connect over #${cohortTag}!`;
      await bob.getByLabel('Message', { exact: true }).fill(bobFirstMessage);
      await bob.getByRole('button', { name: 'Send message', exact: true }).click();
      await expect(bob.getByText(bobFirstMessage, { exact: true })).toBeVisible();

      // alice goes to Connections, opens Chat with ${bobName}, verifies bob's message is visible, and replies
      await alice.getByRole('button', { name: 'Connections', exact: true }).click();
      const aliceChatBtn = alice.getByRole('button', { name: `Chat with ${bobName}`, exact: true });
      await expect(aliceChatBtn).toBeVisible({ timeout: 10000 });
      await aliceChatBtn.click();

      await expect(alice.getByText(bobFirstMessage, { exact: true })).toBeVisible({ timeout: 10000 });

      const aliceReplyMessage = `Hello ${bobName}! Would love to grab coffee after a hike.`;
      await alice.getByLabel('Message', { exact: true }).fill(aliceReplyMessage);
      await alice.getByRole('button', { name: 'Send message', exact: true }).click();
      await expect(alice.getByText(aliceReplyMessage, { exact: true })).toBeVisible();

      // bob clicks Refresh, verifies both messages appear in the conversation thread
      await bob.getByRole('button', { name: 'Refresh', exact: true }).click();
      await expect(bob.getByText(bobFirstMessage, { exact: true })).toBeVisible();
      await expect(bob.getByText(aliceReplyMessage, { exact: true })).toBeVisible();

      // bob clicks Block ${aliceName} (Block user)
      const blockBtn = bob.getByRole('button', { name: `Block ${aliceName}`, exact: true });
      await expect(blockBtn).toBeVisible();
      await expect(blockBtn).toContainText('Block user');
      await blockBtn.click();

      // Verify Chat with ${aliceName} disappears for bob
      await expect(bob.getByRole('button', { name: `Chat with ${aliceName}`, exact: true })).toHaveCount(0);
      await expect(
        bob.getByText('When interest is mutual, your chat appears here.', { exact: true })
      ).toBeVisible();

      // After alice clicks Refresh, Chat with ${bobName} disappears for alice as well
      await alice.getByRole('button', { name: 'Refresh', exact: true }).click();
      await expect(alice.getByRole('button', { name: `Chat with ${bobName}`, exact: true })).toHaveCount(0);
      await expect(
        alice.getByText('When interest is mutual, your chat appears here.', { exact: true })
      ).toBeVisible();
    } finally {
      await aliceContext.close();
      await bobContext.close();
    }
  });
});
