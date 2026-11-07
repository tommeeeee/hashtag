import { expect, Locator, Page } from '@playwright/test';

export type AspectCategoryTab = 'All' | 'Lifestyle' | 'Values' | 'Dealbreakers' | 'Ideal Vibe';

export class DiscoverPage {
  readonly page: Page;

  // Matching prompt & primary actions
  readonly matchingPromptInput: Locator;
  readonly findMatchesButton: Locator;
  readonly errorAlert: Locator;

  // Prompt Criteria & Strict Constraints panel toggle
  readonly toggleCriteriaButton: Locator;
  readonly criteriaHeading: Locator;

  // RAG Multi-Aspect Facets
  readonly clearAspectChipsButton: Locator;
  readonly categoryAllTab: Locator;
  readonly categoryLifestyleTab: Locator;
  readonly categoryValuesTab: Locator;
  readonly categoryDealbreakersTab: Locator;
  readonly categoryIdealVibeTab: Locator;

  // Live RAG 2-Way Query Planner & Filter Extraction preview
  readonly ragPlannerHeading: Locator;
  readonly toggleFormattedPromptButton: Locator;

  // Custom tag & custom exclusion inputs/buttons
  readonly customTagInput: Locator;
  readonly addCustomTagButton: Locator;
  readonly customExclusionInput: Locator;
  readonly addCustomExclusionButton: Locator;

  // 4 Mutual Constraints toggles
  readonly mutualIntentToggle: Locator;
  readonly sharedHobbyToggle: Locator;
  readonly sameCountryToggle: Locator;
  readonly verifiedProfileToggle: Locator;

  // Active Criteria Summary
  readonly activeCriteriaSummary: Locator;

  // Candidate results
  readonly candidateCards: Locator;

  constructor(page: Page) {
    this.page = page;

    // Prompt & Search
    this.matchingPromptInput = page.getByLabel('Matching prompt', { exact: true });
    this.findMatchesButton = page.getByRole('button', { name: 'Find matches', exact: true });
    this.errorAlert = page.getByRole('alert');

    // Criteria Toggle
    this.toggleCriteriaButton = page.getByRole('button', {
      name: 'Toggle prompt criteria controls',
      exact: true,
    });
    this.criteriaHeading = page.getByText('PROMPT CRITERIA & STRICT CONSTRAINTS', { exact: true });

    // RAG Multi-Aspect Facets
    this.clearAspectChipsButton = page.getByRole('button', {
      name: 'Clear all selected aspect chips',
      exact: true,
    });
    this.categoryAllTab = page.getByRole('button', { name: 'Filter by All category', exact: true });
    this.categoryLifestyleTab = page.getByRole('button', {
      name: 'Filter by Lifestyle category',
      exact: true,
    });
    this.categoryValuesTab = page.getByRole('button', {
      name: 'Filter by Values category',
      exact: true,
    });
    this.categoryDealbreakersTab = page.getByRole('button', {
      name: 'Filter by Dealbreakers category',
      exact: true,
    });
    this.categoryIdealVibeTab = page.getByRole('button', {
      name: 'Filter by Ideal Vibe category',
      exact: true,
    });

    // Live RAG 2-Way Query Planner
    this.ragPlannerHeading = page.getByText(
      'LIVE RAG 2-WAY QUERY PLANNER & FILTER EXTRACTION',
      { exact: true }
    );
    this.toggleFormattedPromptButton = page.getByRole('button', {
      name: 'Toggle formatted prompt preview',
      exact: true,
    });

    // Custom Tags & Exclusions
    this.customTagInput = page.getByLabel('Custom tag input', { exact: true });
    this.addCustomTagButton = page.getByRole('button', { name: 'Add custom tag', exact: true });
    this.customExclusionInput = page.getByLabel('Custom exclusion input', { exact: true });
    this.addCustomExclusionButton = page.getByRole('button', {
      name: 'Add custom exclusion',
      exact: true,
    });

    // 4 Mutual Constraints
    this.mutualIntentToggle = page.getByRole('button', {
      name: 'Toggle mutual intent requirement',
      exact: true,
    });
    this.sharedHobbyToggle = page.getByRole('button', {
      name: 'Toggle shared hobby requirement',
      exact: true,
    });
    this.sameCountryToggle = page.getByRole('button', {
      name: 'Toggle same country requirement',
      exact: true,
    });
    this.verifiedProfileToggle = page.getByRole('button', {
      name: 'Toggle verified profile requirement',
      exact: true,
    });

    // Summary
    this.activeCriteriaSummary = page.getByText(/^Active Criteria:/);

    // Candidate result cards
    this.candidateCards = page.locator('[data-testid^="candidate-"]');
  }

  async expectLoaded(): Promise<void> {
    await expect(this.matchingPromptInput).toBeVisible();
  }

  quickIdeaChip(ideaText: string): Locator {
    return this.page.getByRole('button', { name: `Try ${ideaText}`, exact: true });
  }

  categoryTab(category: AspectCategoryTab): Locator {
    return this.page.getByRole('button', {
      name: `Filter by ${category} category`,
      exact: true,
    });
  }

  aspectChip(label: string): Locator {
    return this.page.getByRole('button', { name: `Toggle aspect ${label}`, exact: true });
  }

  mandatoryTagChip(tag: string): Locator {
    return this.page.getByRole('button', { name: `Toggle tag ${tag}`, exact: true });
  }

  connectionIntentChip(intent: string): Locator {
    return this.page.getByRole('button', { name: `Select intent ${intent}`, exact: true });
  }

  exclusionChip(exclusion: string): Locator {
    return this.page.getByRole('button', { name: `Toggle exclusion ${exclusion}`, exact: true });
  }

  interestButtonForCandidate(displayName: string): Locator {
    return this.page.getByRole('button', { name: `Interested in ${displayName}`, exact: true });
  }

  async openCriteriaControls(): Promise<void> {
    if (!(await this.ragPlannerHeading.isVisible().catch(() => false))) {
      await this.toggleCriteriaButton.click();
      await expect(this.ragPlannerHeading).toBeVisible();
    }
  }

  async closeCriteriaControls(): Promise<void> {
    if (await this.ragPlannerHeading.isVisible().catch(() => false)) {
      await this.toggleCriteriaButton.click();
      await expect(this.ragPlannerHeading).toBeHidden();
    }
  }

  async clearAllAspectChips(): Promise<void> {
    await this.openCriteriaControls();
    if (await this.clearAspectChipsButton.isVisible().catch(() => false)) {
      await this.clearAspectChipsButton.click();
    }
  }

  async addCustomTag(tag: string): Promise<void> {
    await this.openCriteriaControls();
    await this.customTagInput.fill(tag);
    await this.addCustomTagButton.click();
  }

  async addCustomExclusion(exclusion: string): Promise<void> {
    await this.openCriteriaControls();
    await this.customExclusionInput.fill(exclusion);
    await this.addCustomExclusionButton.click();
  }

  async searchWithPrompt(promptText: string): Promise<void> {
    await this.matchingPromptInput.fill(promptText);
    await this.findMatchesButton.click();
  }

  async expressInterestIn(displayName: string): Promise<void> {
    const btn = this.interestButtonForCandidate(displayName);
    await expect(btn).toBeVisible({ timeout: 10000 });
    await btn.click();
    await expect(this.page.getByText('They have been notified.', { exact: false })).toBeVisible();
  }

  async expectMatchAspectCardVisible(candidateCard?: Locator): Promise<void> {
    const scope = candidateCard ?? this.candidateCards.first();
    await expect(scope.getByText('Two-Way Mutual Compatibility')).toBeVisible();
    await expect(scope.getByText(/Forward Match \(You → Them\):/)).toBeVisible();
    await expect(scope.getByText(/Reverse Fit \(Them → You\):/)).toBeVisible();
  }
}
