import { chromium } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';

async function main() {
  const artifactDir = '/Users/nammon/.gemini/antigravity/brain/0bddad2b-85bb-4698-a45b-f3b1c5d3e097';
  await mkdir(artifactDir, { recursive: true });

  const browser = await chromium.launch({
    executablePath: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless: true,
  });

  // 1. Mobile View (iPhone Viewport)
  console.log('--- 1. Testing Mobile View with Refine Search "หาสาวฝรั่ง" ---');
  const mobileContext = await browser.newContext({
    viewport: { width: 414, height: 896 },
    isMobile: true,
    hasTouch: true,
  });
  const page = await mobileContext.newPage();
  await page.goto('http://localhost:8081');

  // Set auth session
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

  // Click "Refine search" button
  const refineBtn = page.getByText('Refine search');
  if (await refineBtn.isVisible()) {
    await refineBtn.click();
    await page.waitForTimeout(1000);

    // Find input field for search prompt
    const input = page.locator('textarea, input[type="text"]').last();
    if (await input.isVisible()) {
      await input.fill('หาสาวฝรั่ง');
      await page.waitForTimeout(500);
      
      // Click search button
      const searchSubmitBtn = page.getByText(/ค้นหา|search|ยืนยัน/i).last();
      if (await searchSubmitBtn.isVisible()) {
        await searchSubmitBtn.click();
        console.log('Submitted search prompt "หาสาวฝรั่ง"');
        await page.waitForTimeout(6000); // Wait for Gemini LLM + Railway scoring
      }
    }
  }

  // Scroll slightly to view cards and photos
  await page.mouse.wheel(0, 200);
  await page.waitForTimeout(2000);

  const mobileScreenshot = path.join(artifactDir, 'screenshot_mobile_match.png');
  await page.screenshot({ path: mobileScreenshot, fullPage: false });
  console.log(`Saved mobile match screenshot: ${mobileScreenshot}`);

  // Also click Profile Tab (CR initials avatar button on tab bar)
  const profileTab = page.getByText('CR').last();
  if (await profileTab.isVisible()) {
    await profileTab.click();
    await page.waitForTimeout(3000);
    const profileScreenshot = path.join(artifactDir, 'screenshot_mobile_profile.png');
    await page.screenshot({ path: profileScreenshot, fullPage: false });
    console.log(`Saved profile screenshot: ${profileScreenshot}`);
  }

  // 2. Desktop Web View
  console.log('--- 2. Testing Desktop Web View ---');
  const desktopContext = await browser.newContext({
    viewport: { width: 1280, height: 850 },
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

  // Click "ดู 5 คนแรกใหม่" if on screen to reset stack
  const resetBtn = desktopPage.getByText('ดู 5 คนแรกใหม่');
  if (await resetBtn.isVisible()) {
    await resetBtn.click();
    await desktopPage.waitForTimeout(1000);
  }

  const desktopScreenshot = path.join(artifactDir, 'screenshot_desktop_matches.png');
  await desktopPage.screenshot({ path: desktopScreenshot, fullPage: false });
  console.log(`Saved desktop screenshot: ${desktopScreenshot}`);

  await browser.close();
  console.log('All screenshots captured successfully!');
}

main().catch(err => {
  console.error('Error:', err);
  process.exit(1);
});
