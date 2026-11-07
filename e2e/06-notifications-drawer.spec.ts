import { test, expect, Page } from '@playwright/test';

function generateUniquePhone(): string {
  const digits = Math.floor(2000000000 + Math.random() * 7999999999);
  return `+1${digits}`;
}

async function onboardUser(
  page: Page,
  phone: string,
  displayName: string,
  gender: 'female' | 'male',
  cohortTag: string
) {
  await page.goto('/');

  const phoneInput = page.getByLabel('Phone number', { exact: true });
  await expect(phoneInput).toBeVisible();
  await phoneInput.fill(phone);

  await page.getByRole('button', { name: 'Request OTP', exact: true }).click();

  const otpInput = page.getByLabel('6-digit OTP', { exact: true });
  await expect(otpInput).toBeVisible();

  let code = '123456';
  const demoCodeChip = page.getByText(/Demo Code:\s*(\d{6})/);
  try {
    if (await demoCodeChip.isVisible({ timeout: 2500 })) {
      const text = await demoCodeChip.textContent();
      const match = text?.match(/\d{6}/);
      if (match) {
        code = match[0];
      }
    }
  } catch {
    // Fallback to default test OTP
  }

  await otpInput.fill(code);
  await page.getByRole('button', { name: 'Verify OTP', exact: true }).click();

  const displayNameInput = page.getByLabel('Display name', { exact: true });
  await expect(displayNameInput).toBeVisible({ timeout: 10000 });

  await displayNameInput.fill(displayName);
  await page.getByLabel('Country', { exact: true }).fill('Thailand');
  await page.getByLabel('Birth date', { exact: true }).fill('1995-05-15');
  await page.getByLabel('Gender', { exact: true }).fill(gender);
  await page.getByLabel('Status', { exact: true }).fill('Financially independent');
  await page.getByLabel('Education', { exact: true }).fill('University');
  await page.getByLabel('Occupation', { exact: true }).fill('Architect');
  await page.getByLabel('Hobbies', { exact: true }).fill(`hiking, coffee, art, ${cohortTag}`);
  await page
    .getByLabel('Preferences', { exact: true })
    .fill(`Looking for a thoughtful connection who enjoys hiking and ${cohortTag}`);
  await page
    .getByLabel('Birth chart (optional)', { exact: true })
    .fill('Sun in Taurus, Moon in Cancer');

  await page.getByRole('button', { name: 'Save profile', exact: true }).click();
  await expect(page.getByLabel('Matching prompt', { exact: true })).toBeVisible({ timeout: 10000 });
}

test.describe('06 - Realtime WebSocket & Notification Drawer E2E Verification', () => {
  test('Test 1: WebSocket Status Indicator & Initial Caught-Up Notification State', async ({
    page,
  }) => {
    const phone = generateUniquePhone();
    const cohortTag = `notifinit${Math.floor(100000 + Math.random() * 899999)}`;
    const userName = `Nara ${cohortTag}`;

    await onboardUser(page, phone, userName, 'female', cohortTag);

    // Navigate to Connections tab
    const connectionsTab = page.getByTestId('tab-connections');
    await expect(connectionsTab).toBeVisible();
    await connectionsTab.click();

    // Verify header and WebSocket status indicator
    await expect(page.getByText('A connection starts with two yeses.')).toBeVisible();
    const wsStatusLocator = page.getByText(
      /Realtime WebSocket active|Connecting.*stream|Reconnecting.*stream/i
    );
    await expect(wsStatusLocator).toBeVisible({ timeout: 10000 });

    // Verify initial caught-up empty notifications state in Activity & Notifications card
    await expect(
      page.getByText('You’re all caught up. New interest will appear here.')
    ).toBeVisible({ timeout: 10000 });

    // Verify header button shows 0 unread
    const drawerToggleBtn = page.getByRole('button', {
      name: /Notifications drawer with 0 unread/i,
    });
    await expect(drawerToggleBtn).toBeVisible();
    await drawerToggleBtn.click();

    // Verify Notification Drawer opens with All (0) and Unread (0)
    await expect(page.getByText('Notification Drawer', { exact: true })).toBeVisible();
    const allTab = page.getByRole('button', { name: 'Show all notifications', exact: true });
    const unreadTab = page.getByRole('button', {
      name: 'Show unread notifications only',
      exact: true,
    });
    await expect(allTab).toBeVisible();
    await expect(allTab).toContainText('All (0)');
    await expect(unreadTab).toBeVisible();
    await expect(unreadTab).toContainText('Unread (0)');

    // Verify empty message in 'All' tab
    await expect(page.getByText('No notifications yet.', { exact: true })).toBeVisible();

    // Switch to 'Unread' tab and verify empty message
    await unreadTab.click();
    await expect(page.getByText('No unread notifications.', { exact: true })).toBeVisible();

    // Close the drawer via Close notification drawer button
    const closeDrawerBtn = page.getByRole('button', {
      name: 'Close notification drawer',
      exact: true,
    });
    await expect(closeDrawerBtn).toBeVisible();
    await closeDrawerBtn.click();

    // Verify drawer is closed
    await expect(page.getByText('Notification Drawer', { exact: true })).toHaveCount(0);
  });

  test('Test 2: Unread Notification Badges, Drawer Filtering (All vs Unread), Single Tap-to-Read & Mark All Read', async ({
    browser,
  }) => {
    const senderPhone = generateUniquePhone();
    const receiverPhone = generateUniquePhone();
    const cohortTag = `notif${Math.floor(100000 + Math.random() * 899999)}`;
    const senderName = `Kiran ${cohortTag}`;
    const receiverName = `Lalin ${cohortTag}`;

    const senderContext = await browser.newContext();
    const receiverContext = await browser.newContext();
    const sender = await senderContext.newPage();
    const receiver = await receiverContext.newPage();

    try {
      await onboardUser(sender, senderPhone, senderName, 'male', cohortTag);
      await onboardUser(receiver, receiverPhone, receiverName, 'female', cohortTag);

      // Sender searches for receiver using unique cohortTag
      await sender
        .getByLabel('Matching prompt', { exact: true })
        .fill(`A woman in Thailand who enjoys hiking and coffee #${cohortTag}`);
      await sender.getByRole('button', { name: 'Find matches', exact: true }).click();

      const expressInterestBtn = sender.getByRole('button', {
        name: `Interested in ${receiverName}`,
        exact: true,
      });
      await expect(expressInterestBtn).toBeVisible({ timeout: 15000 });
      await expressInterestBtn.click();
      await expect(sender.getByText('They have been notified.', { exact: false })).toBeVisible();

      // Receiver navigates to Connections
      await receiver.getByTestId('tab-connections').click();
      const refreshBtn = receiver.getByRole('button', { name: 'Refresh', exact: true });
      await expect(refreshBtn).toBeVisible();
      await refreshBtn.click();

      // Verify unread badge ("1 unread") and header toggle ("Notifications (1)") appear
      const drawerToggleWithUnread = receiver.getByRole('button', {
        name: /Notifications drawer with 1 unread/i,
      });
      await expect(drawerToggleWithUnread).toBeVisible({ timeout: 10000 });
      await expect(drawerToggleWithUnread).toContainText('Notifications (1)');
      await expect(receiver.getByText('1 unread').first()).toBeVisible();

      // Receiver opens Notification Drawer
      await drawerToggleWithUnread.click();
      await expect(receiver.getByText('Notification Drawer', { exact: true })).toBeVisible();

      // Verify Notification Drawer header shows "1 unread" badge and "✓ Mark all read" button
      const markAllDrawerBtn = receiver.getByRole('button', {
        name: 'Mark all notifications as read',
        exact: true,
      });
      await expect(markAllDrawerBtn).toBeVisible();
      await expect(markAllDrawerBtn).toContainText('✓ Mark all read');

      // Switch to "Show unread notifications only" (Unread (1))
      const showUnreadTab = receiver.getByRole('button', {
        name: 'Show unread notifications only',
        exact: true,
      });
      await expect(showUnreadTab).toContainText('Unread (1)');
      await showUnreadTab.click();

      // Verify unread interest notification details in drawer
      const drawerNotifItem = receiver
        .getByRole('button', { name: /Notification:.*Tap to mark as read/i })
        .first();
      await expect(drawerNotifItem).toBeVisible();
      await expect(drawerNotifItem).toContainText('✦ INTEREST');
      await expect(drawerNotifItem).toContainText('● Unread');
      await expect(drawerNotifItem).toContainText('Someone is interested in connecting.');

      // Tap the notification in the drawer to mark it as read
      await drawerNotifItem.click();

      // Verify Unread (0) and "No unread notifications." appear under the Unread tab
      await expect(showUnreadTab).toContainText('Unread (0)');
      await expect(
        receiver.getByText('No unread notifications.', { exact: true })
      ).toBeVisible();
      await expect(
        receiver.getByRole('button', { name: /Notifications drawer with 0 unread/i })
      ).toBeVisible();

      // Switch to "Show all notifications" (All (1)) and verify "✓ Read"
      const showAllTab = receiver.getByRole('button', {
        name: 'Show all notifications',
        exact: true,
      });
      await expect(showAllTab).toContainText('All (1)');
      await showAllTab.click();
      await expect(receiver.getByText('✓ Read', { exact: true })).toBeVisible();

      // Close receiver's notification drawer
      await receiver
        .getByRole('button', { name: 'Close notification drawer', exact: true })
        .click();

      // Receiver accepts the interest and sends a chat message to sender
      const acceptBtn = receiver.getByRole('button', { name: /^Accept interest/i }).first();
      await expect(acceptBtn).toBeVisible();
      await acceptBtn.click();

      const chatBtn = receiver.getByRole('button', {
        name: `Chat with ${senderName}`,
        exact: true,
      });
      await expect(chatBtn).toBeVisible({ timeout: 10000 });
      await chatBtn.click();

      const chatMessage = `Hi ${senderName}, excited to connect over #${cohortTag}!`;
      await receiver.getByLabel('Message', { exact: true }).fill(chatMessage);
      await receiver.getByRole('button', { name: 'Send message', exact: true }).click();
      await expect(receiver.getByText(chatMessage, { exact: true })).toBeVisible();

      // Sender opens Connections and refreshes to ensure both 'accepted' and 'message' notifications are loaded
      await sender.getByTestId('tab-connections').click();
      await sender.getByRole('button', { name: 'Refresh', exact: true }).click();

      // Verify sender has unread notifications (accepted + message => 2 unread)
      await expect(
        sender.getByText('Your interest was accepted. You can chat now.').first()
      ).toBeVisible({ timeout: 10000 });
      await expect(sender.getByText(chatMessage).first()).toBeVisible({ timeout: 10000 });

      const senderDrawerToggle = sender.getByRole('button', {
        name: /Notifications drawer with [1-9]\d* unread/i,
      });
      await expect(senderDrawerToggle).toBeVisible();

      // Open sender's drawer to verify both notifications and click "Mark all notifications as read"
      await senderDrawerToggle.click();
      await expect(sender.getByText('Notification Drawer', { exact: true })).toBeVisible();
      await expect(sender.getByText('✓ MATCH').first()).toBeVisible();
      await expect(sender.getByText('💬 MESSAGE').first()).toBeVisible();

      const senderMarkAllBtn = sender.getByRole('button', {
        name: 'Mark all notifications as read',
        exact: true,
      });
      await expect(senderMarkAllBtn).toBeVisible();
      await senderMarkAllBtn.click();

      // Verify all unread badges clear to 0!
      await expect(
        sender.getByRole('button', { name: /Notifications drawer with 0 unread/i })
      ).toBeVisible();
      await expect(
        sender.getByRole('button', { name: 'Show unread notifications only', exact: true })
      ).toContainText('Unread (0)');
      await expect(
        sender.getByRole('button', { name: 'Mark all notifications as read', exact: true })
      ).toHaveCount(0);
      await expect(
        sender.getByRole('button', { name: 'Mark notifications as read', exact: true })
      ).toHaveCount(0);
    } finally {
      await senderContext.close();
      await receiverContext.close();
    }
  });
});
