import { test, expect } from '@playwright/test';
import { AuthPage } from '../pages/AuthPage';
import {
  assertZeroHorizontalOverflow,
  injectSessionAndGoto,
  seedPersonaViaApi,
} from '../fixtures/test-helpers';

const VIEWPORTS = [
  { name: 'Mobile (390x844)', width: 390, height: 844 },
  { name: 'Tablet (768x1024)', width: 768, height: 1024 },
  { name: 'Desktop (1280x800)', width: 1280, height: 800 },
] as const;

test.describe('07 - Multi-Viewport Responsive Layout & Accessibility Gatekeeper Contract', () => {
  test('Test 1: Zero horizontal overflow across Mobile, Tablet, and Desktop on Sign-In and all 4 authenticated tabs', async ({
    page,
    request,
  }) => {
    // 1. Unauthenticated Sign-In across all 3 viewports
    await page.goto('/');
    if (await page.getByTestId('intro-skip').isVisible().catch(() => false)) {
      await page.getByTestId('intro-skip').click();
    }
    await expect(page.getByText('Sign in with Phone')).toBeVisible();

    for (const vp of VIEWPORTS) {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      await expect(page.getByTestId('phone-input')).toBeVisible();
      await assertZeroHorizontalOverflow(page, `Unauthenticated Sign-In @ ${vp.name}`);
    }

    // 2. Authenticated 4-Tab Navigation across all 3 viewports
    const suffix = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
    const session = await seedPersonaViaApi(
      request,
      `My name is Aria${suffix}. age 29 female Thailand. I enjoy coffee, cats, hiking and design systems.`,
      'I would like someone thoughtful who enjoys coffee and cats.'
    );

    await injectSessionAndGoto(page, session);
    const authPage = new AuthPage(page);

    const tabs = [
      { tab: 'Discover' as const, testId: 'tab-discover', expectedText: 'Find people who relate to you' },
      { tab: 'History' as const, testId: 'tab-history', expectedText: 'Your matches, saved for review' },
      { tab: 'Connections' as const, testId: 'tab-connections', expectedText: 'A connection starts with two yeses.' },
      { tab: 'Profile' as const, testId: 'tab-profile', expectedText: 'What we found about you' },
    ];

    for (const vp of VIEWPORTS) {
      await page.setViewportSize({ width: vp.width, height: vp.height });

      for (const item of tabs) {
        await authPage.navigateToTab(item.tab);
        await expect(page.getByText(item.expectedText)).toBeVisible();
        await assertZeroHorizontalOverflow(page, `${item.tab} Tab @ ${vp.name}`);
      }
    }

    // 3. Verify Header Branding & Footer Contract
    await expect(page.getByText('hastag#')).toBeVisible();
    await expect(
      page.getByText('hastag# · Made for mutual interest. Share only what feels right.')
    ).toBeVisible();
  });
});
