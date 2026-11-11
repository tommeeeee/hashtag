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

  const page = await browser.newPage({ viewport: { width: 414, height: 896 } });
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

  // Scroll all scrollable elements by 500px
  await page.evaluate(() => {
    const divs = Array.from(document.querySelectorAll('div'));
    for (const d of divs) {
      if (d.scrollHeight > d.clientHeight && d.clientHeight > 200) {
        d.scrollTop = 550;
      }
    }
  });
  await page.waitForTimeout(1000);

  const outPath = path.join(artifactDir, 'screenshot_mobile_buttons.png');
  await page.screenshot({ path: outPath, fullPage: false });
  console.log('Saved:', outPath);
  await browser.close();
}

main();
