import { expect, Page } from '@playwright/test';
import { AuthPage } from '../pages/AuthPage';
import { ProfileFormValues, ProfilePage } from '../pages/ProfilePage';

export interface OnboardUserOverrides extends Partial<ProfileFormValues> {
  phone?: string;
  name?: string;
  gender?: string;
  cohortTag?: string;
}

export interface OnboardedUserResult {
  phone: string;
  name: string;
  gender: string;
  cohortTag: string;
}

/**
 * Generates a unique, valid 11-digit E.164 phone number (`+1` + 10 digits)
 * that satisfies backend `validate_and_normalize_phone` (7..=15 digits)
 * and prevents parallel test collisions.
 */
export function generateUniquePhone(prefix = '+1'): string {
  const digits = prefix.replace(/\D/g, '') || '1';
  const remainingLength = Math.max(7, 11 - digits.length);
  const min = Math.pow(10, remainingLength - 1);
  const max = Math.pow(10, remainingLength) - 1;
  const randomPart = Math.floor(min + Math.random() * (max - min));
  return `+${digits}${randomPart}`;
}

/**
 * Logs in a new or existing user via Phone OTP and populates + saves the Profile form.
 * Returns `{ phone, name, gender, cohortTag }`.
 */
export async function onboardNewUser(
  page: Page,
  overrides: OnboardUserOverrides = {}
): Promise<OnboardedUserResult> {
  const randomSuffix = `${Date.now().toString().slice(-4)}${Math.floor(100 + Math.random() * 899)}`;
  const phone = overrides.phone ?? generateUniquePhone();
  const name = overrides.displayName ?? overrides.name ?? `User ${randomSuffix}`;
  const gender = overrides.gender ?? 'female';
  const cohortTag = overrides.cohortTag ?? `cohort${randomSuffix}`;

  const authPage = new AuthPage(page);
  const profilePage = new ProfilePage(page);

  await authPage.goto();
  await authPage.loginWithPhone(phone);

  // If directed to Profile screen (new user) or if Display name input appears, populate & save
  try {
    if (await profilePage.displayNameInput.isVisible({ timeout: 3500 })) {
      const formValues: ProfileFormValues = {
        displayName: name,
        country: overrides.country ?? 'Thailand',
        birthDate: overrides.birthDate ?? '1995-04-12',
        gender,
        status: overrides.status ?? 'Financially independent',
        education: overrides.education ?? 'University',
        occupation: overrides.occupation ?? 'Designer',
        hobbies:
          overrides.hobbies ??
          (cohortTag ? `hiking, coffee, art, ${cohortTag}` : 'hiking, coffee, art'),
        preferences: overrides.preferences ?? 'A thoughtful adult who likes hiking and coffee',
        birthChart: overrides.birthChart ?? 'Optional private birth chart notes',
      };
      await profilePage.populateAndSave(formValues);
    }
  } catch {
    // Profile already populated
  }

  await expect(page.getByLabel('Matching prompt', { exact: true })).toBeVisible();

  return {
    phone,
    name,
    gender,
    cohortTag,
  };
}
