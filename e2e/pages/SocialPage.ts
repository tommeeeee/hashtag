import { expect, Locator, Page } from '@playwright/test';

export class SocialPage {
  readonly page: Page;

  // Header & WebSocket status indicator
  readonly wsStatusBadge: Locator;
  readonly notificationsDrawerToggle: Locator;
  readonly refreshButton: Locator;
  readonly errorAlert: Locator;

  // Notification Drawer locators
  readonly drawerHeading: Locator;
  readonly showAllNotificationsTab: Locator;
  readonly showUnreadNotificationsTab: Locator;
  readonly markAllDrawerReadButton: Locator;
  readonly closeDrawerButton: Locator;

  // Primary Cards
  readonly interestedInYouHeading: Locator;
  readonly yourConversationsHeading: Locator;
  readonly primaryNotificationsHeading: Locator;
  readonly markPrimaryNotificationsReadButton: Locator;

  // Active Chat Card (`testID="conversation"`)
  readonly activeConversationCard: Locator;
  readonly messageInput: Locator;
  readonly sendMessageButton: Locator;

  constructor(page: Page) {
    this.page = page;

    // Header & Toolbar
    this.wsStatusBadge = page.getByText(
      /Realtime WebSocket active|Reconnecting stream…|Connecting stream…/
    );
    this.notificationsDrawerToggle = page.getByRole('button', {
      name: /^Notifications drawer with \d+ unread$/,
    });
    this.refreshButton = page.getByRole('button', { name: 'Refresh', exact: true });
    this.errorAlert = page.getByRole('alert');

    // Notification Drawer
    this.drawerHeading = page.getByText('Notification Drawer', { exact: true });
    this.showAllNotificationsTab = page.getByRole('button', {
      name: 'Show all notifications',
      exact: true,
    });
    this.showUnreadNotificationsTab = page.getByRole('button', {
      name: 'Show unread notifications only',
      exact: true,
    });
    this.markAllDrawerReadButton = page.getByRole('button', {
      name: 'Mark all notifications as read',
      exact: true,
    });
    this.closeDrawerButton = page.getByRole('button', {
      name: 'Close notification drawer',
      exact: true,
    });

    // Primary Section Headings
    this.interestedInYouHeading = page.getByText('Interested in you', { exact: true });
    this.yourConversationsHeading = page.getByText('Your conversations', { exact: true });
    this.primaryNotificationsHeading = page.getByText('Notifications', { exact: true });
    this.markPrimaryNotificationsReadButton = page.getByRole('button', {
      name: 'Mark notifications as read',
      exact: true,
    });

    // Active Chat
    this.activeConversationCard = page.getByTestId('conversation');
    this.messageInput = page.getByLabel('Message', { exact: true });
    this.sendMessageButton = page.getByRole('button', { name: 'Send message', exact: true });
  }

  async expectLoaded(): Promise<void> {
    await expect(this.interestedInYouHeading).toBeVisible();
    await expect(this.yourConversationsHeading).toBeVisible();
  }

  async openNotificationsDrawer(): Promise<void> {
    if (!(await this.drawerHeading.isVisible().catch(() => false))) {
      await this.notificationsDrawerToggle.click();
      await expect(this.drawerHeading).toBeVisible();
    }
  }

  async closeNotificationsDrawer(): Promise<void> {
    if (await this.drawerHeading.isVisible().catch(() => false)) {
      await this.closeDrawerButton.click();
      await expect(this.drawerHeading).toBeHidden();
    }
  }

  acceptInterestButton(interestId?: string): Locator {
    if (interestId) {
      return this.page.getByRole('button', { name: `Accept interest ${interestId}`, exact: true });
    }
    return this.page.getByRole('button', { name: /^Accept interest / }).first();
  }

  declineInterestButton(interestId?: string): Locator {
    if (interestId) {
      return this.page.getByRole('button', { name: `Decline interest ${interestId}`, exact: true });
    }
    return this.page.getByRole('button', { name: /^Decline interest / }).first();
  }

  chatWithButton(otherName: string): Locator {
    return this.page.getByRole('button', { name: `Chat with ${otherName}`, exact: true });
  }

  blockUserButton(otherName: string): Locator {
    return this.page.getByRole('button', { name: `Block ${otherName}`, exact: true });
  }

  async acceptFirstIncomingInterest(): Promise<void> {
    const acceptBtn = this.acceptInterestButton();
    await expect(acceptBtn).toBeVisible({ timeout: 10000 });
    await acceptBtn.click();
  }

  async declineFirstIncomingInterest(): Promise<void> {
    const declineBtn = this.declineInterestButton();
    await expect(declineBtn).toBeVisible({ timeout: 10000 });
    await declineBtn.click();
  }

  async openConversationWith(otherName: string): Promise<void> {
    const btn = this.chatWithButton(otherName);
    await expect(btn).toBeVisible({ timeout: 10000 });
    await btn.click();
    await expect(this.activeConversationCard).toBeVisible();
  }

  async sendMessage(text: string): Promise<void> {
    await this.messageInput.fill(text);
    await this.sendMessageButton.click();
    await expect(this.page.getByText(text, { exact: true })).toBeVisible();
  }

  async blockUser(otherName: string): Promise<void> {
    await this.blockUserButton(otherName).click();
    await expect(this.chatWithButton(otherName)).toHaveCount(0);
  }

  async refresh(): Promise<void> {
    await this.refreshButton.click();
  }
}
