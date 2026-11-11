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

  // Mobile Context
  const mobileContext = await browser.newContext({
    viewport: { width: 414, height: 896 },
    isMobile: true,
    hasTouch: true,
  });
  const page = await mobileContext.newPage();

  let consoleErrors = [];
  page.on('console', msg => {
    if (msg.type() === 'error') consoleErrors.push(msg.text());
  });
  page.on('pageerror', err => consoleErrors.push(err.message));

  console.log('Navigating to http://localhost:8081...');
  await page.goto('http://localhost:8081', { timeout: 30000 });

  await page.evaluate(() => {
    localStorage.setItem('hastag_token', 'e49735d3-7275-4863-b76a-98a4101ea962f38ffccc-123c-4219-a75d-e80f8f7b8884');
    localStorage.setItem('hastag_user', JSON.stringify({
      id: 'f8595ec5-3c41-4eda-a0b1-991141e211af',
      phone: '+66810000001',
      display_name: 'Charlie R.'
    }));
  });

  await page.reload({ timeout: 30000 });
  await page.waitForTimeout(4000);

  console.log('Page loaded cleanly! Console errors:', consoleErrors.length);
  if (consoleErrors.length > 0) {
    console.log('Console errors:', consoleErrors);
  }

  const mobileScreen = path.join(artifactDir, 'screenshot_agent_chat_mobile.png');
  await page.screenshot({ path: mobileScreen, fullPage: false });
  console.log('Saved Mobile Agent Chat screenshot:', mobileScreen);

  // Desktop Context
  const desktopContext = await browser.newContext({
    viewport: { width: 1280, height: 950 },
  });
  const desktopPage = await desktopContext.newPage();
  await desktopPage.goto('http://localhost:8081', { timeout: 30000 });
  await desktopPage.evaluate(() => {
    localStorage.setItem('hastag_token', 'e49735d3-7275-4863-b76a-98a4101ea962f38ffccc-123c-4219-a75d-e80f8f7b8884');
    localStorage.setItem('hastag_user', JSON.stringify({
      id: 'f8595ec5-3c41-4eda-a0b1-991141e211af',
      display_name: 'Charlie R.'
    }));
  });
  await desktopPage.reload({ timeout: 30000 });
  await desktopPage.waitForTimeout(4000);

  const desktopScreen = path.join(artifactDir, 'screenshot_agent_chat_desktop.png');
  await desktopPage.screenshot({ path: desktopScreen, fullPage: false });
  console.log('Saved Desktop Agent Chat screenshot:', desktopScreen);

  await browser.close();
}

main().catch(err => {
  console.error('Error running test script:', err);
  process.exit(1);
});

