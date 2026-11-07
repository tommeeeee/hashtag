import { chromium } from "playwright";

async function run() {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 414, height: 896 }
  });
  const page = await context.newPage();

  const errors = [];
  page.on("pageerror", err => errors.push(err.message));
  page.on("console", msg => { if (msg.type() === "error") errors.push(msg.text()); });

  // 1. Visit Login
  await page.goto("http://localhost:8081", { waitUntil: "networkidle" });
  const phone = "+668" + Math.floor(10000000 + Math.random() * 89999999);
  await page.getByLabel("Phone number").fill(phone);
  await page.getByRole("button", { name: "Request OTP" }).click();
  await page.waitForTimeout(600);
  await page.getByRole("button", { name: "Verify OTP" }).click();
  await page.waitForTimeout(800);

  // 2. Persona Step 1: About You
  await page.screenshot({ path: "docs/persona-step1-about-you.png", fullPage: true });

  await page.getByLabel("About you").fill(
    "เราชื่อแพท อายุ 27 อยู่ไทย จบสถาปัตยกรรมศาสตร์ ทำงาน UX Designer ชอบ specialty coffee, natural wine, ปีนผา bouldering เลี้ยงแมวสีส้ม ชอบอ่านหนังสือ MBTI INFP"
  );
  await page.getByRole("button", { name: "Continue to ideal person" }).click();
  await page.waitForTimeout(500);

  // 3. Persona Step 2: Ideal Partner
  await page.screenshot({ path: "docs/persona-step2-ideal-partner.png", fullPage: true });

  await page.getByLabel("Your ideal person").fill(
    "อยากเจอคนที่ชอบกาแฟ คราฟต์เบียร์ หรือไวน์เหมือนกัน รักสัตว์ เลี้ยงแมว ชอบ outdoor/ปีนผา และต้องไม่สูบบุหรี่"
  );
  await page.getByRole("checkbox", { name: "I am 18 or older" }).click();
  
  // Scroll to extract button and click
  const extractBtn = page.getByRole("button", { name: "Understand me" });
  await extractBtn.scrollIntoViewIfNeeded();
  await extractBtn.click();

  // Wait for Review Step (Step 3)
  await page.getByText("เราเข้าใจคุณแบบนี้").waitFor({ timeout: 15000 });
  await page.waitForTimeout(600);
  await page.screenshot({ path: "docs/persona-step3-review.png", fullPage: true });

  // 4. Click Confirm & Find Matches
  const confirmBtn = page.getByRole("button", { name: "Confirm and find matches" });
  await confirmBtn.scrollIntoViewIfNeeded();
  await confirmBtn.click();

  // Wait for Matches Screen
  await page.getByText("เรื่องราวที่อาจเข้ากับคุณ").waitFor({ timeout: 15000 });
  await page.waitForTimeout(800);
  await page.screenshot({ path: "docs/persona-step4-matches.png", fullPage: true });

  // 5. Expand Score Methodology
  const methodBtn = page.getByRole("button", { name: "How matching scores work" });
  if (await methodBtn.isVisible()) {
    await methodBtn.click();
    await page.waitForTimeout(400);
  }
  await page.screenshot({ path: "docs/persona-step5-matches-method.png", fullPage: true });

  // 6. Expand Match Details for #1 Match
  const whyBtn = page.getByRole("button", { name: /Why you relate to/ }).first();
  if (await whyBtn.isVisible()) {
    await whyBtn.click();
    await page.waitForTimeout(400);
  }
  await page.screenshot({ path: "docs/persona-step6-match-details.png", fullPage: true });

  // Desktop view of Matches Screen
  await page.setViewportSize({ width: 1024, height: 960 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: "docs/persona-desktop-matches.png", fullPage: true });

  console.log("All tour screenshots captured! Page errors:", errors);
  await browser.close();
}

run().catch(console.error);
