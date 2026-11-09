import { test, expect } from '@playwright/test';
import {
  API_URL,
  apiOtpLogin,
  injectSessionAndGoto,
} from '../fixtures/test-helpers';

// Minimal valid 1x1 PNG buffer
const TINY_PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
  'base64'
);

test.describe('03 - Profile Photos Upload, Reorder, Delete & Slot Recovery', () => {
  test('Uploads up to 5 photos, renders ready state, reorders and deletes cleanly', async ({
    page,
    request,
  }) => {
    const session = await apiOtpLogin(request);
    const headers = { Authorization: `Bearer ${session.token}` };

    await injectSessionAndGoto(page, session);
    await page.getByTestId('tab-profile').click();

    await expect(page.getByText('Your photos · 0/5')).toBeVisible();

    for (let i = 0; i < 5; i++) {
      const chooserPromise = page.waitForEvent('filechooser');
      await page.getByRole('button', { name: `Add photo ${i + 1}`, exact: true }).click();
      const chooser = await chooserPromise;
      await chooser.setFiles({
        name: `photo-${i + 1}.png`,
        mimeType: 'image/png',
        buffer: TINY_PNG,
      });

      await expect(page.getByText(`Your photos · ${i + 1}/5`)).toBeVisible({ timeout: 20_000 });
      await expect
        .poll(
          async () => {
            const response = await request.get(`${API_URL}/v1/profile/photos`, { headers });
            const data = await response.json();
            return (data.assets || []).filter((a: { status: string }) => a.status === 'ready')
              .length;
          },
          { timeout: 20_000 }
        )
        .toBe(i + 1);
      await expect(page.getByLabel(`Your photo ${i + 1}`, { exact: true })).toBeVisible({
        timeout: 10_000,
      });
    }

    await expect(page.getByRole('button', { name: /^Add photo/ })).toHaveCount(0);

    const before = (await (await request.get(`${API_URL}/v1/profile/photos`, { headers })).json())
      .assets;
    await page.getByLabel('Move photo 5 left', { exact: true }).click();

    await expect
      .poll(
        async () =>
          (await (await request.get(`${API_URL}/v1/profile/photos`, { headers })).json()).assets[3]
            .id
      )
      .toBe(before[4].id);

    await page.getByLabel('Delete photo 1', { exact: true }).click();
    await expect(page.getByText('Your photos · 4/5')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Add photo 5', exact: true })).toBeVisible();
  });
});
