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

  // 1. Mobile View (iPhone 14)
  console.log('--- 1. Capturing Mobile Tinder Format ---');
  const mobileContext = await browser.newContext({
    viewport: { width: 390, height: 844 },
    isMobile: true,
    hasTouch: true,
  });
  const page = await mobileContext.newPage();
  await page.goto('http://localhost:8081');

  await page.evaluate(async () => {
    localStorage.setItem('hastag_token', 'e49735d3-7275-4863-b76a-98a4101ea962f38ffccc-123c-4219-a75d-e80f8f7b8884');
    localStorage.setItem('hastag_user', JSON.stringify({
      id: 'f8595ec5-3c41-4eda-a0b1-991141e211af',
      phone: '+66810000001',
      display_name: 'Charlie R.'
    }));
  });

  await page.reload();
  await page.waitForTimeout(4000);

  // If there are matches, let's scroll to the candidate card
  await page.mouse.wheel(0, 220);
  await page.waitForTimeout(4000);

  const mobileScreenshot = path.join(artifactDir, 'screenshot_mobile_tinder.png');
  await page.screenshot({ path: mobileScreenshot, fullPage: false });
  console.log(`Saved: ${mobileScreenshot}`);

  // 2. Desktop Web View
  console.log('--- 2. Capturing Desktop Clean View ---');
  const desktopContext = await browser.newContext({
    viewport: { width: 1280, height: 880 },
  });
  const desktopPage = await desktopContext.newPage();
  await desktopPage.goto('http://localhost:8081');
  await desktopPage.evaluate(async () => {
    localStorage.setItem('hastag_token', 'e49735d3-7275-4863-b76a-98a4101ea962f38ffccc-123c-4219-a75d-e80f8f7b8884');
    localStorage.setItem('hastag_user', JSON.stringify({
      id: 'f8595ec5-3c41-4eda-a0b1-991141e211af',
      phone: '+66810000001',
      display_name: 'Charlie R.'
    }));
  });
  await desktopPage.reload();
  await desktopPage.waitForTimeout(4000);

  await desktopPage.mouse.wheel(0, 180);
  await desktopPage.waitForTimeout(4000);

  const desktopScreenshot = path.join(artifactDir, 'screenshot_desktop_tinder.png');
  await desktopPage.screenshot({ path: desktopScreenshot, fullPage: false });
  console.log(`Saved: ${desktopScreenshot}`);

  await browser.close();
  console.log('Done capturing!');
}

main().catch(console.error);

