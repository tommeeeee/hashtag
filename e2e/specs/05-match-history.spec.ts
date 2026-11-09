import { test, expect } from '@playwright/test';
import { AuthPage } from '../pages/AuthPage';
import { MatchHistoryPage } from '../pages/MatchHistoryPage';
import {
  API_URL,
  apiOtpLogin,
  checkedJson,
  injectSessionAndGoto,
  seedPersonaViaApi,
} from '../fixtures/test-helpers';

test.describe('05 - Saved Match History & Weekly Insights (English / Thai)', () => {
  test('Saves match impressions and renders weekly English & Thai insights without leaking to outsiders', async ({
    page,
    request,
  }) => {
    const suffix = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
    const candidateNames = [1, 2, 3].map((idx) => `Kanda${suffix}${idx}`);

    await Promise.all(
      candidateNames.map((name) =>
        seedPersonaViaApi(
          request,
          `My name is ${name}. age 29 female Thailand. I enjoy cats, coffee and reading.`,
          'I enjoy cats, coffee and reading.'
        )
      )
    );

    const viewer = await seedPersonaViaApi(
      request,
      `My name is Mali${suffix}. age 28 female Thailand. I enjoy cats, coffee and reading.`,
      'I enjoy cats, coffee and reading.'
    );

    const matchesResponse = page.waitForResponse(
      (res) => res.url().endsWith('/v2/matches') && res.request().method() === 'POST'
    );
    await injectSessionAndGoto(page, viewer);
    const matches = await checkedJson(await matchesResponse);

    expect(matches.match_history_queued).toBe(true);
    expect(matches.search_id).toMatch(/^[0-9a-f-]{36}$/);

    const returned = [...(matches.matches || []), ...(matches.also_like || [])];
    expect(returned.length).toBeGreaterThanOrEqual(2);

    const visibleNames = candidateNames.filter((name) =>
      returned.some((m: { profile: { display_name: string } }) => m.profile.display_name === name)
    );
    expect(visibleNames.length).toBeGreaterThanOrEqual(2);
    const uniquePeople = new Set(
      returned.map((m: { profile: { id: string } }) => m.profile.id)
    ).size;

    // Match history is written asynchronously by the Kafka worker. Wait for the
    // consumer instead of coupling this test to broker/DB scheduling latency.
    await expect
      .poll(
        async () => {
          const history = await checkedJson(
            await request.get(`${API_URL}/v2/match-history?lang=en`, {
              headers: { Authorization: `Bearer ${viewer.token}` },
            })
          );
          return history.items.length;
        },
        { timeout: 15_000 }
      )
      .toBeGreaterThanOrEqual(2);

    const authPage = new AuthPage(page);
    const historyPage = new MatchHistoryPage(page);

    await authPage.navigateToTab('History');
    await historyPage.expectLoaded();

    await expect(
      page.getByText(`You matched with ${uniquePeople} people this week!`, { exact: true })
    ).toBeVisible();
    await expect(page.getByText(/also share coffee/i)).toBeVisible();

    for (const name of visibleNames) {
      await expect(page.getByText(name, { exact: true }).first()).toBeVisible();
    }

    await historyPage.switchLanguage('th');
    await expect(
      page.getByText(`สัปดาห์นี้คุณ match ไปแล้ว ${uniquePeople} คน!`, { exact: true })
    ).toBeVisible();

    // Verify isolation: another user cannot see viewer's match history
    const outsider = await apiOtpLogin(request);
    const outsiderHistory = await checkedJson(
      await request.get(`${API_URL}/v2/match-history?lang=en`, {
        headers: { Authorization: `Bearer ${outsider.token}` },
      })
    );
    expect(outsiderHistory.items).toHaveLength(0);
  });
});
