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
  await page.waitForTimeout(3000);

  // Type directly into input
  console.log('Typing query into input...');
  const input = page.getByPlaceholder('บอกสเปคคนที่แกตามหา หรือคุยกับเรา...');
  await input.click();
  await input.fill('มึงๆ มีหนุ่มตี๋จุฬาแนะนำไหม');
  await page.waitForTimeout(500);

  // Click Send button
  console.log('Clicking Send...');
  const sendBtn = page.getByTestId('agent-chat-send');
  await sendBtn.click();

  console.log('Sent! Waiting 5s for AI reply...');
  await page.waitForTimeout(6000);

  const convScreen = path.join(artifactDir, 'screenshot_agent_user_replied.png');
  await page.screenshot({ path: convScreen, fullPage: false });
  console.log('Saved Replied screenshot:', convScreen);

  await browser.close();
}

main().catch(err => {
  console.error('Error running test script:', err);
  process.exit(1);
});
