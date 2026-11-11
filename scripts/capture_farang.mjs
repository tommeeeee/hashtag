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

  const mobileContext = await browser.newContext({
    viewport: { width: 414, height: 896 },
    isMobile: true,
    hasTouch: true,
  });
  const page = await mobileContext.newPage();
  await page.goto('http://localhost:8081');

  // Set token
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

  // Directly call the API through the page context to trigger refined search with 'หาสาวฝรั่ง'
  await page.evaluate(async () => {
    const token = localStorage.getItem('hastag_token');
    await fetch('http://127.0.0.1:8080/v2/matches', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Authorization': `Bearer ${token}`
      },
      body: JSON.stringify({ prompt: 'หาสาวฝรั่ง' })
    });
  });

  // Reload page to display the new search matches
  await page.reload();
  await page.waitForTimeout(4000);

  // Scroll down to the match card
  await page.mouse.wheel(0, 300);
  await page.waitForTimeout(3000);

  const farangScreenshot = path.join(artifactDir, 'screenshot_farang_match.png');
  await page.screenshot({ path: farangScreenshot, fullPage: false });
  console.log(`Saved farang match screenshot: ${farangScreenshot}`);

  await browser.close();
}

main().catch(console.error);

