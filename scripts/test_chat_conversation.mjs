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
  await page.waitForTimeout(3000);

  // Click the quick prompt chip: "มึงๆ มีหนุ่มตี๋จุฬาแนะนำไหม 🎓"
  console.log('Clicking quick chip...');
  const chip = page.locator('text=มึงๆ มีหนุ่มตี๋จุฬาแนะนำไหม').first();
  if (await chip.isVisible()) {
    await chip.click();
    console.log('Clicked chip! Waiting for AI reply...');
    await page.waitForTimeout(6000);
  } else {
    console.log('Chip not found, typing into input...');
    const input = page.locator('input[placeholder*="บอกสเปค"]').first();
    await input.fill('มึงๆ มีหนุ่มตี๋จุฬาแนะนำไหม');
    const sendBtn = page.locator('text=ส่ง').first();
    await sendBtn.click();
    await page.waitForTimeout(6000);
  }

  const convMobileScreen = path.join(artifactDir, 'screenshot_agent_chat_dialogue.png');
  await page.screenshot({ path: convMobileScreen, fullPage: false });
  console.log('Saved Dialogue screenshot:', convMobileScreen);

  await browser.close();
}

main().catch(err => {
  console.error('Error running test script:', err);
  process.exit(1);
});

