// Run against an isolated demo API/web build; creates one synthetic account.
import {chromium, expect} from '@playwright/test';
import {mkdir} from 'node:fs/promises';
const apiBase = process.env.MEDIA_TEST_API || 'http://127.0.0.1:8099';
const webBase = process.env.MEDIA_TEST_WEB || 'http://127.0.0.1:8091';
const browser = await chromium.launch({headless: true});
try {
  const page = await browser.newPage({viewport: {width: 1280, height: 1000}});
  const register = await page.request.post(`${apiBase}/v1/auth/register`, {data: {email: `media-${Date.now()}@example.test`, password: 'media-check-password'}});
  expect(register.ok()).toBeTruthy();
  const session = await register.json();
  await page.addInitScript(({token, user_id}) => {
    localStorage.setItem('hastag_token', token);
    localStorage.setItem('hastag_user', JSON.stringify({id: user_id, phone: 'Photo test account'}));
  }, session);
  await page.goto(webBase);
  await page.getByTestId('tab-profile').click();
  await expect(page.getByText('Your photos · 0/5')).toBeVisible();
  const fixture = await page.screenshot();
  const headers = {Authorization: `Bearer ${session.token}`};
  for (let i = 0; i < 5; i++) {
    const chooserPromise = page.waitForEvent('filechooser');
    await page.getByRole('button', {name: `Add photo ${i + 1}`, exact: true}).click();
    const chooser = await chooserPromise;
    await chooser.setFiles({name: `photo-${i + 1}.png`, mimeType: 'image/png', buffer: fixture});
    await expect(page.getByText(`Your photos · ${i + 1}/5`)).toBeVisible({timeout: 20000});
    await expect.poll(async () => {
      const response = await page.request.get(`${apiBase}/v1/profile/photos`, {headers});
      return (await response.json()).assets.filter(a => a.status === 'ready').length;
    }, {timeout: 20000}).toBe(i + 1);
    await expect(page.getByLabel(`Your photo ${i + 1}`, {exact: true})).toBeVisible({timeout: 10000});
  }
  await expect(page.getByRole('button', {name: /^Add photo/})).toHaveCount(0);
  const before = (await (await page.request.get(`${apiBase}/v1/profile/photos`, {headers})).json()).assets;
  await page.getByLabel('Move photo 5 left', {exact: true}).click();
  await expect.poll(async () => (await (await page.request.get(`${apiBase}/v1/profile/photos`, {headers})).json()).assets[3].id).toBe(before[4].id);
  await mkdir('artifacts/media', {recursive: true});
  await page.getByTestId('profile-photos').screenshot({path: 'artifacts/media/profile-photos-desktop.png'});
  await page.setViewportSize({width: 390, height: 844});
  await page.getByTestId('profile-photos').screenshot({path: 'artifacts/media/profile-photos-mobile.png'});
  await page.getByLabel('Delete photo 1', {exact: true}).click();
  await expect(page.getByText('Your photos · 4/5')).toBeVisible();
  await expect(page.getByRole('button', {name: 'Add photo 5', exact: true})).toBeVisible();
  console.log('PASS: browser picker uploads all five photos, renders images, reorders, deletes, and restores a free slot.');
} finally {await browser.close();}
