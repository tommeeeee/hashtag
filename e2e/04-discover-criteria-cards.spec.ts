import { test, expect, Page } from '@playwright/test';

function generateUniquePhone(): string {
  // 11-digit E.164 phone number (+1 + 10 random digits)
  const tenDigits = Math.floor(2000000000 + Math.random() * 7999999999);
  return `+1${tenDigits}`;
}

async function loginAndCompleteProfile(page: Page, displayName: string) {
  const phone = generateUniquePhone();
  await page.goto('/');

  // Step 1: Request OTP
  const phoneInput = page.getByTestId('phone-input');
  await expect(phoneInput).toBeVisible();
  await phoneInput.fill(phone);

  const requestOtpBtn = page.getByTestId('request-otp');
  await expect(requestOtpBtn).toBeEnabled();
  await requestOtpBtn.click();

  // Step 2: Verify OTP (Demo mode auto-fills or displays Demo Code)
  const otpInput = page.getByTestId('otp-input');
  await expect(otpInput).toBeVisible();
  const currentOtp = await otpInput.inputValue();
  if (!currentOtp || currentOtp.trim().length !== 6) {
    const demoChip = page.getByText(/Demo Code:\s*(\d{6})/);
    await expect(demoChip).toBeVisible();
    const text = await demoChip.textContent();
    const match = text?.match(/(\d{6})/);
    expect(match).not.toBeNull();
    await otpInput.fill(match![1]);
  }

  const verifyOtpBtn = page.getByTestId('verify-otp');
  await expect(verifyOtpBtn).toBeEnabled();
  await verifyOtpBtn.click();

  // Step 3: Complete Profile to reach Discover
  await expect(page.getByText('Start with who you are.')).toBeVisible();
  await page.getByTestId('profile-display_name').fill(displayName);
  await page.getByTestId('profile-country').fill('Thailand');
  await page.getByTestId('profile-birth_date').fill('1996-05-15');
  await page.getByTestId('profile-gender').fill('Female');
  await page.getByTestId('profile-status').fill('Professional');
  await page.getByTestId('profile-education').fill('Master of Science');
  await page.getByTestId('profile-occupation').fill('Product Designer');
  await page.getByTestId('profile-hobbies').fill('Hiking, Coffee, Art, Travel');
  await page
    .getByTestId('profile-preferences')
    .fill('Looking for a thoughtful partner in Thailand who enjoys hiking and coffee.');

  const saveProfileBtn = page.getByTestId('save-profile');
  await expect(saveProfileBtn).toBeEnabled();
  await saveProfileBtn.click();

  // Verify navigation to Discover screen
  await expect(page.getByText('Start with what matters.')).toBeVisible();
  await expect(page.getByTestId('matching-prompt')).toBeVisible();
}

test.describe('04 - Discover Strict Criteria Controls & MatchAspectCard Breakdown', () => {
  test('Test 1: Prompt Criteria & Strict Constraints Panel Controls', async ({ page }) => {
    await loginAndCompleteProfile(page, 'CriteriaTesterOne');

    // Verify PROMPT CRITERIA & STRICT CONSTRAINTS section header is visible
    await expect(page.getByText('PROMPT CRITERIA & STRICT CONSTRAINTS')).toBeVisible();
    await expect(
      page.getByText('Optional filters & multi-aspect preferences (2 tags, 1 exclusions)')
    ).toBeVisible();

    const toggleControlsBtn = page.getByRole('button', {
      name: 'Toggle prompt criteria controls',
    });
    await expect(toggleControlsBtn).toBeVisible();

    // Expand controls if initially collapsed ("Customize"), then test collapse and re-expand
    if (await toggleControlsBtn.getByText('Customize').isVisible()) {
      await toggleControlsBtn.click();
    }
    await expect(toggleControlsBtn.getByText(/Hide|▲ Collapse/)).toBeVisible();
    await expect(page.getByText('Mandatory Tags & Interests')).toBeVisible();

    // Collapse controls and verify panel hides
    await toggleControlsBtn.click();
    await expect(toggleControlsBtn.getByText(/Customize|▼ Expand/)).toBeVisible();
    await expect(page.getByText('Mandatory Tags & Interests')).toHaveCount(0);

    // Click again to expand
    await toggleControlsBtn.click();
    await expect(toggleControlsBtn.getByText(/Hide|▲ Collapse/)).toBeVisible();
    await expect(page.getByText('Mandatory Tags & Interests')).toBeVisible();

    // Initial Active Criteria summary check: 2 default tags (Hiking, Coffee), 1 intent, 1 exclusion (Smoking), 2 mutual constraints
    await expect(
      page.getByText(
        'Active Criteria: 2 tag(s), 1 intent, 1 exclusion(s), 2 mutual constraint(s).'
      )
    ).toBeVisible();

    // 1. Test Mandatory Tags: toggle Art, add custom tag Astrophotography
    const toggleArtBtn = page.getByRole('button', { name: 'Toggle tag Art' });
    await expect(toggleArtBtn).toBeVisible();
    await expect(toggleArtBtn).toContainText('+ Art');
    await toggleArtBtn.click();
    await expect(toggleArtBtn).toContainText('✓ Art');
    await expect(
      page.getByText(
        'Active Criteria: 3 tag(s), 1 intent, 1 exclusion(s), 2 mutual constraint(s).'
      )
    ).toBeVisible();

    const customTagInput = page.getByLabel('Custom tag input');
    await expect(customTagInput).toBeVisible();
    await customTagInput.fill('Astrophotography');
    const addCustomTagBtn = page.getByRole('button', { name: 'Add custom tag' });
    await expect(addCustomTagBtn).toContainText('+ Add');
    await addCustomTagBtn.click();

    // Verify custom tag input cleared and tag count incremented to 4 tags
    await expect(customTagInput).toHaveValue('');
    await expect(
      page.getByText('Optional filters & multi-aspect preferences (4 tags, 1 exclusions)')
    ).toBeVisible();
    await expect(
      page.getByText(
        'Active Criteria: 4 tag(s), 1 intent, 1 exclusion(s), 2 mutual constraint(s).'
      )
    ).toBeVisible();

    // 2. Test Connection Intent: select Long-term relationship, click again to deselect ('no intent'), then select Meaningful connection
    const longTermIntentBtn = page.getByRole('button', {
      name: 'Select intent Long-term relationship',
    });
    await expect(longTermIntentBtn).toBeVisible();
    await longTermIntentBtn.click();
    await expect(longTermIntentBtn).toContainText('✓ Long-term relationship');
    await expect(
      page.getByText(
        'Active Criteria: 4 tag(s), 1 intent, 1 exclusion(s), 2 mutual constraint(s).'
      )
    ).toBeVisible();

    // Click again to deselect -> verify 'no intent' in Active Criteria summary
    await longTermIntentBtn.click();
    await expect(longTermIntentBtn).not.toContainText('✓');
    await expect(
      page.getByText(
        'Active Criteria: 4 tag(s), no intent, 1 exclusion(s), 2 mutual constraint(s).'
      )
    ).toBeVisible();

    // Select 'Meaningful connection'
    const meaningfulIntentBtn = page.getByRole('button', {
      name: 'Select intent Meaningful connection',
    });
    await meaningfulIntentBtn.click();
    await expect(meaningfulIntentBtn).toContainText('✓ Meaningful connection');
    await expect(
      page.getByText(
        'Active Criteria: 4 tag(s), 1 intent, 1 exclusion(s), 2 mutual constraint(s).'
      )
    ).toBeVisible();

    // 3. Test Strict Exclusions: toggle Nightlife, add custom exclusion Gambling
    const nightlifeExclusionBtn = page.getByRole('button', {
      name: 'Toggle exclusion Nightlife',
    });
    await expect(nightlifeExclusionBtn).toBeVisible();
    await expect(nightlifeExclusionBtn).toContainText('+ Nightlife');
    await nightlifeExclusionBtn.click();
    await expect(nightlifeExclusionBtn).toContainText('✕ Nightlife (Excluded)');
    await expect(
      page.getByText(
        'Active Criteria: 4 tag(s), 1 intent, 2 exclusion(s), 2 mutual constraint(s).'
      )
    ).toBeVisible();

    const customExclusionInput = page.getByLabel('Custom exclusion input');
    await expect(customExclusionInput).toBeVisible();
    await customExclusionInput.fill('Gambling');
    const addCustomExclusionBtn = page.getByRole('button', {
      name: 'Add custom exclusion',
    });
    await expect(addCustomExclusionBtn).toContainText('+ Exclude');
    await addCustomExclusionBtn.click();

    await expect(customExclusionInput).toHaveValue('');
    await expect(
      page.getByText('Optional filters & multi-aspect preferences (4 tags, 3 exclusions)')
    ).toBeVisible();
    await expect(
      page.getByText(
        'Active Criteria: 4 tag(s), 1 intent, 3 exclusion(s), 2 mutual constraint(s).'
      )
    ).toBeVisible();

    // 4. Test Mutual Constraints: toggle same country requirement and verified profile requirement
    const sameCountryBtn = page.getByRole('button', {
      name: 'Toggle same country requirement',
    });
    await expect(sameCountryBtn).toContainText('○ Any Country');
    await sameCountryBtn.click();
    await expect(sameCountryBtn).toContainText('✓ Same Region Required');
    await expect(
      page.getByText(
        'Active Criteria: 4 tag(s), 1 intent, 3 exclusion(s), 3 mutual constraint(s).'
      )
    ).toBeVisible();

    const verifiedOnlyBtn = page.getByRole('button', {
      name: 'Toggle verified profile requirement',
    });
    await expect(verifiedOnlyBtn).toContainText('○ All Profiles');
    await verifiedOnlyBtn.click();
    await expect(verifiedOnlyBtn).toContainText('✓ Verified Profile Only');

    // Final exact count verification in Active Criteria summary
    await expect(
      page.getByText(
        'Active Criteria: 4 tag(s), 1 intent, 3 exclusion(s), 4 mutual constraint(s).'
      )
    ).toBeVisible();
  });

  test('Test 2: Candidate Search Execution, Strict Constraint Badges & MatchAspectCard Breakdown', async ({
    page,
  }) => {
    await loginAndCompleteProfile(page, 'CriteriaSearcherTwo');

    // Expand criteria controls and clear default Bangkok chip so Thailand candidates pass 100% hard location dealbreakers
    const toggleControlsBtn = page.getByRole('button', {
      name: 'Toggle prompt criteria controls',
    });
    await toggleControlsBtn.click();
    const clearChipsBtn = page.getByRole('button', {
      name: 'Clear all selected aspect chips',
    });
    if (await clearChipsBtn.isVisible()) {
      await clearChipsBtn.click();
    }

    // Also enable Same Country & Verified Profile so all 4 mutual constraint bullets can be verified
    await page.getByRole('button', { name: 'Toggle same country requirement' }).click();
    await page.getByRole('button', { name: 'Toggle verified profile requirement' }).click();

    // Enter prompt and click Find matches
    const promptInput = page.getByTestId('matching-prompt');
    await promptInput.fill('Someone in Thailand who loves hiking and coffee');

    const findMatchesBtn = page.getByTestId('find-matches');
    await expect(findMatchesBtn).toBeEnabled();
    await findMatchesBtn.click();

    // Wait for results heading and candidate cards
    await expect(page.getByText('A few people worth meeting')).toBeVisible();
    const candidateCards = page.locator('[data-testid^="candidate-"]');
    await expect(candidateCards.first()).toBeVisible();
    const candidateCount = await candidateCards.count();
    expect(candidateCount).toBeGreaterThan(0);

    const firstCard = candidateCards.first();

    // Verify top-right badges on the first candidate card
    await expect(firstCard.getByText('✓ STRICT CONSTRAINTS: PASSED')).toBeVisible();
    await expect(firstCard.getByText(/^\d+% similarity$/)).toBeVisible();

    // Verify Prompt Criteria & Constraint Verification section
    await expect(
      firstCard.getByText('PROMPT CRITERIA & CONSTRAINT VERIFICATION')
    ).toBeVisible();
    await expect(firstCard.getByText('HARD FILTER: 100% SATISFIED')).toBeVisible();

    // Verify Satisfied Constraints bullet points (Exclusion filter, Intent match, Mutual requirement)
    await expect(firstCard.getByText('Satisfied Constraints:')).toBeVisible();
    await expect(
      firstCard.getByText(/• Passed exclusion filter: 0 conflicts \(Smoking\)/)
    ).toBeVisible();
    await expect(
      firstCard.getByText(/• Intent match: Verified for "Meaningful connection"/)
    ).toBeVisible();
    await expect(
      firstCard.getByText(/• Mutual requirement: Consent & intent compatibility verified/)
    ).toBeVisible();
    await expect(
      firstCard.getByText(/• Mutual requirement: Shared interest verified/)
    ).toBeVisible();

    // Verify Semantic Similarity Ranking and Why This Suggestion sections
    await expect(firstCard.getByText('SEMANTIC SIMILARITY RANKING')).toBeVisible();
    await expect(
      firstCard.getByText(
        'Ranked by vector cosine similarity after passing all hard constraint filters.'
      )
    ).toBeVisible();
    await expect(firstCard.getByText('WHY THIS SUGGESTION')).toBeVisible();

    // Verify MatchAspectCard component inside the first candidate card
    await expect(firstCard.getByText('✓ Meets all dealbreakers')).toBeVisible();
    await expect(firstCard.getByText('Two-Way Mutual Compatibility')).toBeVisible();
    await expect(firstCard.getByText('Forward Match (You → Them):')).toBeVisible();
    await expect(firstCard.getByText('Reverse Fit (Them → You):')).toBeVisible();

    // Verify the 4 aspect breakdown items (expanded by default)
    await expect(
      firstCard.getByText(/Lifestyle & (Hobbies|All Shared Interests)/)
    ).toBeVisible();
    await expect(
      firstCard.getByText(/Personality(& Values|, Career & Education)/)
    ).toBeVisible();
    await expect(
      firstCard.getByText(/Ideal Partner Criteria|Dealbreakers & Mutual Criteria/)
    ).toBeVisible();
    await expect(
      firstCard.getByText(/Synthesized Persona & Vibe|🔮 Natal Chart, Zodiac & Persona Synergy/)
    ).toBeVisible();

    // Click '▲ Hide Aspect Breakdown' and verify aspect items collapse
    const hideAspectBtn = firstCard.getByText('▲ Hide Aspect Breakdown');
    await expect(hideAspectBtn).toBeVisible();
    await hideAspectBtn.click();

    const showAspectBtn = firstCard.getByText('▼ View Matched Aspects & Snippets');
    await expect(showAspectBtn).toBeVisible();
    await expect(
      firstCard.getByText(/Lifestyle & (Hobbies|All Shared Interests)/)
    ).toHaveCount(0);
    await expect(
      firstCard.getByText(/Personality(& Values|, Career & Education)/)
    ).toHaveCount(0);

    // Click '▼ View Matched Aspects & Snippets' again to expand
    await showAspectBtn.click();
    await expect(firstCard.getByText('▲ Hide Aspect Breakdown')).toBeVisible();
    await expect(
      firstCard.getByText(/Lifestyle & (Hobbies|All Shared Interests)/)
    ).toBeVisible();
    await expect(
      firstCard.getByText(/Personality(& Values|, Career & Education)/)
    ).toBeVisible();
    await expect(
      firstCard.getByText(/Ideal Partner Criteria|Dealbreakers & Mutual Criteria/)
    ).toBeVisible();
    await expect(
      firstCard.getByText(/Synthesized Persona & Vibe|🔮 Natal Chart, Zodiac & Persona Synergy/)
    ).toBeVisible();
  });
});
