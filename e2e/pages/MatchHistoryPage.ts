import { expect, Locator, Page } from '@playwright/test';

export class MatchHistoryPage {
  readonly page: Page;

  readonly langEnButton: Locator;
  readonly langThButton: Locator;
  readonly insightsCard: Locator;
  readonly insightHeadline: Locator;
  readonly errorAlert: Locator;

  constructor(page: Page) {
    this.page = page;

    this.langEnButton = page.getByTestId('match-history-lang-en');
    this.langThButton = page.getByTestId('match-history-lang-th');
    this.insightsCard = page.getByTestId('match-insights-card');
    this.insightHeadline = page.getByTestId('match-insight-headline');
    this.errorAlert = page.getByRole('alert');
  }

  async expectLoaded(): Promise<void> {
    await expect(this.insightsCard).toBeVisible();
  }

  async switchLanguage(lang: 'en' | 'th'): Promise<void> {
    if (lang === 'en') {
      await this.langEnButton.click();
    } else {
      await this.langThButton.click();
    }
  }
}
