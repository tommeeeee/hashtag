import { expect, Locator, Page } from '@playwright/test';

export class PersonaDiscoverPage {
  readonly page: Page;

  readonly editStoriesButton: Locator;
  readonly conversationalInput: Locator;
  readonly sendSearchRefinementButton: Locator;
  readonly howScoresWorkButton: Locator;
  readonly deckModeAllButton: Locator;
  readonly deckModeFocusButton: Locator;
  readonly undoSwapButton: Locator;
  readonly resetDeckButton: Locator;
  readonly errorAlert: Locator;

  constructor(page: Page) {
    this.page = page;

    this.editStoriesButton = page.getByRole('button', { name: 'Edit your stories', exact: true });
    this.conversationalInput = page.getByLabel('Conversational partner search', { exact: true });
    this.sendSearchRefinementButton = page.getByRole('button', {
      name: 'Send search refinement',
      exact: true,
    });
    this.howScoresWorkButton = page.getByRole('button', {
      name: 'How matching scores work',
      exact: true,
    });
    this.deckModeAllButton = page.getByTestId('deck-mode-all');
    this.deckModeFocusButton = page.getByTestId('deck-mode-focus');
    this.undoSwapButton = page.getByTestId('undo-swap-btn');
    this.resetDeckButton = page.getByTestId('reset-deck-btn');
    this.errorAlert = page.getByRole('alert');
  }

  async expectLoaded(): Promise<void> {
    await expect(this.conversationalInput).toBeVisible();
  }

  probingChip(label: string): Locator {
    return this.page.getByRole('button', { name: label, exact: true });
  }

  matchCard(candidateId: string): Locator {
    return this.page.getByTestId(`persona-match-${candidateId}`);
  }

  noticeButtonFor(displayName: string): Locator {
    return this.page.getByRole('button', { name: `Interested in ${displayName}`, exact: true });
  }

  swapButtonFor(displayName: string): Locator {
    return this.page.getByRole('button', { name: `Swap ${displayName}`, exact: true });
  }

  whyYouRelateButtonFor(displayName: string): Locator {
    return this.page.getByRole('button', { name: `Why you relate to ${displayName}`, exact: true });
  }

  async refineSearch(promptText: string): Promise<any> {
    await this.conversationalInput.fill(promptText);
    const matchingResponse = this.page.waitForResponse(
      (res) => res.url().endsWith('/v2/matches') && res.request().method() === 'POST'
    );
    await this.sendSearchRefinementButton.click();
    const res = await matchingResponse;
    expect(res.ok()).toBeTruthy();
    return res.json();
  }
}
