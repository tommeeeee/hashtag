import { test, expect, Page } from '@playwright/test';

async function loginAndCompleteProfile(page: Page) {
  const uniquePhone = `+1${Math.floor(2000000000 + Math.random() * 7999999999)}`;

  await page.goto('/');

  const phoneInput = page.getByTestId('phone-input');
  await expect(phoneInput).toBeVisible();
  await phoneInput.fill(uniquePhone);

  const requestOtpBtn = page.getByTestId('request-otp');
  await expect(requestOtpBtn).toBeEnabled();
  await requestOtpBtn.click();

  const otpInput = page.getByTestId('otp-input');
  await expect(otpInput).toBeVisible();

  // Wait for demo OTP auto-fill or extract from Demo Code chip
  const currentOtp = await otpInput.inputValue();
  if (currentOtp.trim().length !== 6) {
    const demoChip = page.getByText(/Demo Code:\s*\d{6}/);
    await expect(demoChip).toBeVisible();
    const text = await demoChip.textContent();
    const match = text?.match(/(\d{6})/);
    if (match) {
      await otpInput.fill(match[1]);
    }
  }

  const verifyOtpBtn = page.getByTestId('verify-otp');
  await expect(verifyOtpBtn).toBeEnabled();
  await verifyOtpBtn.click();

  // Complete required profile fields on ProfileScreen
  await expect(page.getByText('Start with who you are.')).toBeVisible();

  await page.getByTestId('profile-display_name').fill('RAG Planner QA');
  await page.getByTestId('profile-country').fill('Thailand');
  await page.getByTestId('profile-birth_date').fill('1998-06-15');
  await page.getByTestId('profile-gender').fill('Female');
  await page.getByTestId('profile-status').fill('Single');
  await page.getByTestId('profile-education').fill('B.Eng. Computer Engineering');
  await page.getByTestId('profile-occupation').fill('ML Engineer');
  await page.getByTestId('profile-hobbies').fill('Hiking, Coffee, Art');
  await page.getByTestId('profile-preferences').fill('Looking for a thoughtful partner in Bangkok');

  const saveProfileBtn = page.getByTestId('save-profile');
  await expect(saveProfileBtn).toBeEnabled();
  await saveProfileBtn.click();

  // Verify navigation to DiscoverScreen
  await expect(page.getByText('Start with what matters.')).toBeVisible();
}

test.describe('03 - Live RAG 2-Way Query Planner & Facet Decomposition', () => {
  test('Test 1: Quick Idea Chips & RAG Multi-Aspect Facet Category Filtering', async ({ page }) => {
    await loginAndCompleteProfile(page);

    // 1. Click quick idea chip and verify Matching prompt input value updates
    const ideaText = 'Someone in Thailand who loves hiking and coffee';
    const quickIdeaChip = page.getByRole('button', {
      name: `Try ${ideaText}`,
    });
    await expect(quickIdeaChip).toBeVisible();
    await quickIdeaChip.click();

    const promptInput = page.getByTestId('matching-prompt');
    await expect(promptInput).toHaveValue(ideaText);

    // 2. Expand the Collapsible Prompt Criteria & RAG Controls Panel
    const toggleCriteriaBtn = page.getByRole('button', {
      name: 'Toggle prompt criteria controls',
    });
    await expect(toggleCriteriaBtn).toBeVisible();
    await toggleCriteriaBtn.click();

    await expect(
      page.getByText('RAG MULTI-ASPECT FACETS (QUICK-SELECT)')
    ).toBeVisible();

    // 3. Verify the 5 Aspect Category tabs and their exact counts
    const allTab = page.getByRole('button', { name: 'Filter by All category' });
    const lifestyleTab = page.getByRole('button', { name: 'Filter by Lifestyle category' });
    const valuesTab = page.getByRole('button', { name: 'Filter by Values category' });
    const dealbreakersTab = page.getByRole('button', { name: 'Filter by Dealbreakers category' });
    const idealVibeTab = page.getByRole('button', { name: 'Filter by Ideal Vibe category' });

    await expect(allTab).toBeVisible();
    await expect(allTab).toContainText('All (25)');
    await expect(lifestyleTab).toBeVisible();
    await expect(lifestyleTab).toContainText('Lifestyle (12)');
    await expect(valuesTab).toBeVisible();
    await expect(valuesTab).toContainText('Values (5)');
    await expect(dealbreakersTab).toBeVisible();
    await expect(dealbreakersTab).toContainText('Dealbreakers (4)');
    await expect(idealVibeTab).toBeVisible();
    await expect(idealVibeTab).toContainText('Ideal Vibe (4)');

    // 4. Click "Filter by Values category" -> verify Values chips are visible while Lifestyle chips are hidden
    await valuesTab.click();

    const introvertChip = page.getByRole('button', {
      name: 'Toggle aspect 🧘 Introverted / Calm',
    });
    const creativeChip = page.getByRole('button', {
      name: 'Toggle aspect 🎨 Creative / Artistic',
    });
    const cafeChip = page.getByRole('button', {
      name: 'Toggle aspect ☕ Cafe Hopping',
    });

    await expect(introvertChip).toBeVisible();
    await expect(creativeChip).toBeVisible();
    await expect(cafeChip).toBeHidden();

    // 5. Click "Filter by All category" -> click "Clear all selected aspect chips" ("Clear (3)")
    await allTab.click();
    await expect(cafeChip).toBeVisible();

    const clearChipsBtn = page.getByRole('button', {
      name: 'Clear all selected aspect chips',
    });
    await expect(clearChipsBtn).toBeVisible();
    await expect(clearChipsBtn).toContainText('Clear (3)');
    await clearChipsBtn.click();

    // Verify the Clear button disappears and "No strict dealbreakers extracted yet" appears
    await expect(clearChipsBtn).toBeHidden();
    await expect(
      page.getByText(/No strict dealbreakers extracted yet/)
    ).toBeVisible();
  });

  test('Test 2: Real-Time Thai & English NLP Hard Filter Extraction & 4-Aspect Sub-Query Decomposition', async ({
    page,
  }) => {
    await loginAndCompleteProfile(page);

    // Expand the Prompt Criteria & RAG Controls Panel
    await page
      .getByRole('button', { name: 'Toggle prompt criteria controls' })
      .click();

    await expect(
      page.getByText('LIVE RAG 2-WAY QUERY PLANNER & FILTER EXTRACTION')
    ).toBeVisible();

    // Clear default aspect chips
    const clearChipsBtn = page.getByRole('button', {
      name: 'Clear all selected aspect chips',
    });
    await expect(clearChipsBtn).toBeVisible();
    await clearChipsBtn.click();
    await expect(clearChipsBtn).toBeHidden();

    // Enter Thai natural language prompt
    const thaiPrompt = 'หาแฟน ผู้หญิง 22-26 กทม ไม่สูบบุหรี่ ไม่ดื่ม';
    const promptInput = page.getByTestId('matching-prompt');
    await promptInput.fill(thaiPrompt);
    await expect(promptInput).toHaveValue(thaiPrompt);

    // Verify LIVE RAG 2-WAY QUERY PLANNER & FILTER EXTRACTION displays extracted hard filter pills
    await expect(page.getByText('Gender:')).toBeVisible();
    await expect(page.getByText('Female', { exact: true })).toBeVisible();

    await expect(page.getByText('Age:')).toBeVisible();
    await expect(page.getByText('22 - 26', { exact: true })).toBeVisible();

    await expect(page.getByText('Location:')).toBeVisible();
    await expect(page.getByText('📍 Bangkok', { exact: true })).toBeVisible();

    await expect(page.getByText('Smoking:')).toBeVisible();
    await expect(page.getByText('🚭 Never', { exact: true })).toBeVisible();

    await expect(page.getByText('Drinking:')).toBeVisible();
    await expect(page.getByText('🍷 Never', { exact: true })).toBeVisible();

    await expect(page.getByText('Intent:')).toBeVisible();
    await expect(page.getByText('🎯 SeriousRelationship', { exact: true })).toBeVisible();

    await expect(
      page.getByText(/No strict dealbreakers extracted yet/)
    ).toBeHidden();

    // Select aspect chips: ☕ Cafe Hopping (Lifestyle), 🧘 Introverted / Calm (Values), 🚭 Non-Smoker (Dealbreakers)
    const cafeChip = page.getByRole('button', {
      name: 'Toggle aspect ☕ Cafe Hopping',
    });
    const introvertChip = page.getByRole('button', {
      name: 'Toggle aspect 🧘 Introverted / Calm',
    });
    const noSmokeChip = page.getByRole('button', {
      name: 'Toggle aspect 🚭 Non-Smoker',
    });

    await cafeChip.click();
    await introvertChip.click();
    await noSmokeChip.click();

    await expect(cafeChip).toContainText('✓ ☕ Cafe Hopping');
    await expect(introvertChip).toContainText('✓ 🧘 Introverted / Calm');
    await expect(noSmokeChip).toContainText('✓ 🚭 Non-Smoker');

    // Verify the 4 Multi-Aspect Sub-Query blocks update counts and content
    await expect(page.getByText('☕ Lifestyle & Hobbies (1)')).toBeVisible();
    await expect(page.getByText('🧘 Personality & Values (1)')).toBeVisible();
    await expect(
      page.getByText('🎯 Partner Criteria & Dealbreakers (1)')
    ).toBeVisible();
    await expect(page.getByText('✦ Expanded Hashtags (3)')).toBeVisible();
    await expect(
      page.getByText('#cafehopping #introvert #nosmoke', { exact: true })
    ).toBeVisible();
  });

  test('Test 3: Formatted RAG Prompt Preview Toggle', async ({ page }) => {
    await loginAndCompleteProfile(page);

    // Expand the Prompt Criteria & RAG Controls Panel
    await page
      .getByRole('button', { name: 'Toggle prompt criteria controls' })
      .click();

    // Set up deterministic chips: clear defaults, then select Cafe Hopping, Introverted / Calm, Non-Smoker
    const clearChipsBtn = page.getByRole('button', {
      name: 'Clear all selected aspect chips',
    });
    await clearChipsBtn.click();

    const promptInput = page.getByTestId('matching-prompt');
    await promptInput.fill('หาแฟน ผู้หญิง 22-26 กทม ไม่สูบบุหรี่ ไม่ดื่ม');

    await page
      .getByRole('button', { name: 'Toggle aspect ☕ Cafe Hopping' })
      .click();
    await page
      .getByRole('button', { name: 'Toggle aspect 🧘 Introverted / Calm' })
      .click();
    await page
      .getByRole('button', { name: 'Toggle aspect 🚭 Non-Smoker' })
      .click();

    // Click "Toggle formatted prompt preview" ("▼ View Formatted RAG Prompt for Hybrid Engine")
    const togglePreviewBtn = page.getByRole('button', {
      name: 'Toggle formatted prompt preview',
    });
    await expect(togglePreviewBtn).toBeVisible();
    await expect(togglePreviewBtn).toContainText(
      '▼ View Formatted RAG Prompt for Hybrid Engine'
    );

    await togglePreviewBtn.click();

    await expect(togglePreviewBtn).toContainText('▲ Hide Formatted RAG Prompt');

    // Verify the formatted prompt code box appears containing Preferred facets and Tags
    const formattedPromptCode = page.getByText(/Preferred facets:/);
    await expect(formattedPromptCode).toBeVisible();
    await expect(formattedPromptCode).toContainText(
      'Preferred facets: [☕ Cafe Hopping, 🧘 Introverted / Calm, 🚭 Non-Smoker]'
    );
    await expect(formattedPromptCode).toContainText(
      'Tags: #cafehopping #introvert #nosmoke'
    );

    // Click "Toggle formatted prompt preview" again ("▲ Hide Formatted RAG Prompt") -> verify hidden
    await togglePreviewBtn.click();
    await expect(togglePreviewBtn).toContainText(
      '▼ View Formatted RAG Prompt for Hybrid Engine'
    );
    await expect(formattedPromptCode).toBeHidden();
  });
});
