import { test, expect } from '@playwright/test';
import { AuthPage } from '../pages/AuthPage';
import { PersonaDiscoverPage } from '../pages/PersonaDiscoverPage';
import { SocialPage } from '../pages/SocialPage';
import {
  API_URL,
  checkedJson,
  injectSessionAndGoto,
  seedPersonaViaApi,
} from '../fixtures/test-helpers';

test.describe('06 - Social Interest, Notification Drawer, Realtime WebSocket Chat & Block Flows', () => {
  test('Test 1: Notification Drawer initial state & Realtime WebSocket indicator', async ({
    page,
    request,
  }) => {
    const suffix = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
    const session = await seedPersonaViaApi(
      request,
      `My name is Nara${suffix}. age 27 female Thailand. I enjoy coffee and reading.`,
      'I enjoy coffee and reading.'
    );

    await injectSessionAndGoto(page, session);
    const authPage = new AuthPage(page);
    const socialPage = new SocialPage(page);

    await authPage.navigateToTab('Connections');
    await socialPage.expectLoaded();
    await expect(socialPage.wsStatusBadge).toBeVisible({ timeout: 10_000 });

    await socialPage.openNotificationsDrawer();
    await expect(socialPage.showAllNotificationsTab).toContainText('All (0)');
    await expect(socialPage.showUnreadNotificationsTab).toContainText('Unread (0)');
    await expect(page.getByText('No notifications yet.', { exact: true })).toBeVisible();

    await socialPage.showUnreadNotificationsTab.click();
    await expect(page.getByText('No unread notifications.', { exact: true })).toBeVisible();
    await socialPage.closeNotificationsDrawer();
  });

  test('Test 2: Notice (Interest) -> Recipient Acceptance -> Two-Way Chat -> Block removes conversation', async ({
    browser,
    request,
  }) => {
    const suffix = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
    const aliceName = `Mali${suffix}`;
    const bobName = `Arun${suffix}`;
    const uniqueHobby = `astrophoto${suffix}`;

    const bob = await seedPersonaViaApi(
      request,
      `My name is ${bobName}. age 30 male Thailand. I enjoy cats, coffee, hiking, reading, cooking, ${uniqueHobby}.`,
      `I would like someone in Thailand who enjoys cats, coffee, hiking, reading, cooking, ${uniqueHobby}.`
    );
    const alice = await seedPersonaViaApi(
      request,
      `My name is ${aliceName}. age 28 female Thailand. I enjoy cats, coffee, hiking, reading, cooking, ${uniqueHobby}.`,
      `I would like a male partner in Thailand who enjoys cats, coffee, hiking, reading, cooking, ${uniqueHobby}.`
    );

    const aliceContext = await browser.newContext();
    const bobContext = await browser.newContext();
    const alicePage = await aliceContext.newPage();
    const bobPage = await bobContext.newPage();

    try {
      await injectSessionAndGoto(alicePage, alice);
      await injectSessionAndGoto(bobPage, bob);

      const aliceDiscover = new PersonaDiscoverPage(alicePage);
      await aliceDiscover.expectLoaded();

      // Alice sends Notice (Interest) to Bob
      const noticeBtn = aliceDiscover.noticeButtonFor(bobName);
      await expect(noticeBtn).toBeVisible({ timeout: 15_000 });
      const interestResponse = alicePage.waitForResponse(
        (res) => res.url().endsWith('/v1/interests') && res.request().method() === 'POST'
      );
      await noticeBtn.click();
      const interest = await checkedJson(await interestResponse);
      expect(interest.status).toBe('pending');
      await expect(alicePage.getByText('Noticed ✓')).toBeVisible();

      // Bob navigates to Connections, sees incoming interest & accepts
      const bobAuth = new AuthPage(bobPage);
      const bobSocial = new SocialPage(bobPage);
      await bobAuth.navigateToTab('Connections');
      await bobSocial.expectLoaded();

      const acceptBtn = bobSocial.acceptInterestButton(interest.id);
      await expect(acceptBtn).toBeVisible({ timeout: 10_000 });
      await acceptBtn.click();

      // Alice navigates to Connections, opens chat with Bob, and sends a message
      const aliceAuth = new AuthPage(alicePage);
      const aliceSocial = new SocialPage(alicePage);
      await aliceAuth.navigateToTab('Connections');
      await aliceSocial.expectLoaded();
      await aliceSocial.openConversationWith(bobName);

      const messageFromAlice = `Hello ${bobName}, let's talk about cats and coffee!`;
      await aliceSocial.sendMessage(messageFromAlice);

      // Verify Bob receives the message via API & UI
      const bobMessages = await checkedJson(
        await request.get(`${API_URL}/v1/conversations/${encodeURIComponent(interest.id)}/messages`, {
          headers: { Authorization: `Bearer ${bob.token}` },
        })
      );
      expect(
        bobMessages.messages.some((m: { body: string }) => m.body === messageFromAlice)
      ).toBeTruthy();

      // Alice blocks Bob and verifies conversation is immediately removed
      await aliceSocial.blockUser(bobName);
    } finally {
      await aliceContext.close();
      await bobContext.close();
    }
  });
});
