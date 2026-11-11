import { chromium } from '@playwright/test';
import path from 'node:path';
import fs from 'node:fs';

async function main() {
  const artifactDir = path.resolve(process.cwd(), 'artifacts');
  fs.mkdirSync(artifactDir, { recursive: true });
  const browser = await chromium.launch({
    executablePath: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless: true,
  });

  // 1. Mobile Version (Single Card Deck)
  const mobileContext = await browser.newContext({
    viewport: { width: 414, height: 896 },
    isMobile: true,
    hasTouch: true,
  });
  const mobilePage = await mobileContext.newPage();
  await mobilePage.goto('http://localhost:8081');

  await mobilePage.evaluate(() => {
    localStorage.setItem('hastag_token', 'e49735d3-7275-4863-b76a-98a4101ea962f38ffccc-123c-4219-a75d-e80f8f7b8884');
    localStorage.setItem('hastag_user', JSON.stringify({
      id: 'f8595ec5-3c41-4eda-a0b1-991141e211af',
      phone: '+66810000001',
      display_name: 'Charlie R.'
    }));
  });
  await mobilePage.reload();
  await mobilePage.waitForTimeout(3000);

  const mobilePath = path.join(artifactDir, 'screenshot_single_card_mobile.png');
  await mobilePage.screenshot({ path: mobilePath, fullPage: false });
  console.log('Saved Mobile Single Card:', mobilePath);

  // Test swapping to next card via arrow button ›
  const nextBtn = mobilePage.getByRole('button', { name: 'คนถัดไป' });
  if (await nextBtn.isVisible()) {
    await nextBtn.click();
    await mobilePage.waitForTimeout(1000);
    const mobileNextPath = path.join(artifactDir, 'screenshot_single_card_mobile_swapped.png');
    await mobilePage.screenshot({ path: mobileNextPath, fullPage: false });
    console.log('Saved Mobile Swapped Card #2:', mobileNextPath);
  }

  // 2. Desktop Web Version
  const desktopContext = await browser.newContext({
    viewport: { width: 1280, height: 950 },
  });
  const desktopPage = await desktopContext.newPage();
  await desktopPage.goto('http://localhost:8081');

  await desktopPage.evaluate(() => {
    localStorage.setItem('hastag_token', 'e49735d3-7275-4863-b76a-98a4101ea962f38ffccc-123c-4219-a75d-e80f8f7b8884');
    localStorage.setItem('hastag_user', JSON.stringify({
      id: 'f8595ec5-3c41-4eda-a0b1-991141e211af',
      phone: '+66810000001',
      display_name: 'Charlie R.'
    }));
  });
  await desktopPage.reload();
  await desktopPage.waitForTimeout(3000);

  const desktopPath = path.join(artifactDir, 'screenshot_single_card_desktop.png');
  await desktopPage.screenshot({ path: desktopPath, fullPage: false });
  console.log('Saved Desktop Single Card:', desktopPath);

  await browser.close();
}

main().catch(err => {
  console.error(err);
  process.exit(1);
});

