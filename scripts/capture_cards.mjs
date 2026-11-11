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

  // 1. Mobile View - Expand suggestions and show candidate cards
  console.log('--- Mobile View: Expanding cards ---');
  const mobileContext = await browser.newContext({
    viewport: { width: 414, height: 896 },
    isMobile: true,
    hasTouch: true,
  });
  const page = await mobileContext.newPage();
  await page.goto('http://localhost:8081');
  await page.evaluate(() => {
    localStorage.setItem('hastag_token', 'e49735d3-7275-4863-b76a-98a4101ea962f38ffccc-123c-4219-a75d-e80f8f7b8884');
    localStorage.setItem('hastag_user', JSON.stringify({
      id: 'f8595ec5-3c41-4eda-a0b1-991141e211af',
      phone: '+66810000001',
      display_name: 'Charlie R.'
    }));
  });
  await page.reload();
  await page.waitForTimeout(3000);

  // Click "Explore 12 more suggestions ↓"
  const exploreBtn = page.getByText(/Explore \d+ more suggestions/i);
  if (await exploreBtn.isVisible()) {
    await exploreBtn.click();
    await page.waitForTimeout(1000);
  } else {
    const resetBtn = page.getByText('ดู 5 คนแรกใหม่');
    if (await resetBtn.isVisible()) {
      await resetBtn.click();
      await page.waitForTimeout(1000);
    }
  }

  // Scroll down to the first candidate card
  await page.mouse.wheel(0, 450);
  // Wait for image network requests to finish
  await page.waitForTimeout(5000);

  const mobileCardsPath = path.join(artifactDir, 'screenshot_mobile_cards.png');
  await page.screenshot({ path: mobileCardsPath, fullPage: false });
  console.log(`Saved: ${mobileCardsPath}`);

  // 2. Desktop View - Expand suggestions and show candidate cards
  console.log('--- Desktop View: Expanding cards ---');
  const desktopContext = await browser.newContext({
    viewport: { width: 1280, height: 900 },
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

  const desktopExploreBtn = desktopPage.getByText(/Explore \d+ more suggestions/i);
  if (await desktopExploreBtn.isVisible()) {
    await desktopExploreBtn.click();
    await desktopPage.waitForTimeout(1000);
  } else {
    const resetBtn = desktopPage.getByText('ดู 5 คนแรกใหม่');
    if (await resetBtn.isVisible()) {
      await resetBtn.click();
      await desktopPage.waitForTimeout(1000);
    }
  }

  await desktopPage.mouse.wheel(0, 400);
  await desktopPage.waitForTimeout(5000);

  const desktopCardsPath = path.join(artifactDir, 'screenshot_desktop_cards.png');
  await desktopPage.screenshot({ path: desktopCardsPath, fullPage: false });
  console.log(`Saved: ${desktopCardsPath}`);

  await browser.close();
}

main().catch(err => {
  console.error(err);
  process.exit(1);
});

