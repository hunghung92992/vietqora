import assert from "node:assert/strict";
import test from "node:test";
import {
  BASE_URL,
  assertNoVisibleZeroPii,
  createTrackedContext,
  horizontalOverflowPx,
  launchBrowser,
  loginAs,
  saveShot,
} from "./helpers.mjs";

test("E2E-03: ISO 2429-BYT, HIV Strategy III (custom 9x9 box), and Documents SOP", async () => {
  const browser = await launchBrowser();
  try {
    const { ctx: admCtx, page, errors: admErrors } = await createTrackedContext(browser);
    await loginAs(page, "LABA-ADM");

    // 1. /iso-2429 12 chapters
    await page.goto(`${BASE_URL}/iso-2429`, { waitUntil: "domcontentloaded" });
    await page.waitForSelector('text=Ch.I', { timeout: 15000 });
    await assertNoVisibleZeroPii(page);
    assert.equal(await horizontalOverflowPx(page), 0);

    // 2. /hiv-dossier: tabs "Chiến Lược III" + "Biểu Mẫu" + custom 9x9 -20C box
    await page.goto(`${BASE_URL}/hiv-dossier`, { waitUntil: "domcontentloaded" });
    await page.waitForSelector('button[role="tab"]:has-text("Chiến Lược III")', { timeout: 15000 });
    await page.waitForSelector('button[role="tab"]:has-text("Biểu Mẫu")', { timeout: 10000 });
    await assertNoVisibleZeroPii(page);

    await page.getByRole("tab", { name: /Hộp lưu -20°C/i }).click();
    await page.getByRole("button", { name: /Thêm hộp -20°C/i }).click();
    const tag = Date.now().toString().slice(-5);
    await page.locator('input[placeholder*="Số hộp"]').fill(`G5-9X9-${tag}`);
    await page.locator('select[aria-label="Kích thước hộp lưu mẫu"]').selectOption("9x9");
    await page.getByRole("button", { name: /Tạo hộp 9×9 \(81 ô\)/i }).click();
    await page.waitForSelector(`text=G5-9X9-${tag} (9×9)`, { timeout: 10000 });
    await page.locator("button", { hasText: `G5-9X9-${tag}` }).first().click();
    await page.waitForSelector("text=9×9 = 81 vị trí", { timeout: 10000 });
    await saveShot(page, "e2e03_adm_hiv_9x9.png");

    // 3. /documents admin view
    await page.goto(`${BASE_URL}/documents`, { waitUntil: "domcontentloaded" });
    await page.waitForSelector("h1", { timeout: 15000 });
    await assertNoVisibleZeroPii(page);
    assert.equal(await horizontalOverflowPx(page), 0);
    assert.deepEqual(admErrors, []);
    await admCtx.close();

    // 4. VIEWER on /documents & /hiv-dossier: strictly read-only
    const { ctx: vwrCtx, page: pv, errors: vwrErrors } = await createTrackedContext(browser);
    await loginAs(pv, "LABA-VWR");
    await pv.goto(`${BASE_URL}/documents`, { waitUntil: "domcontentloaded" });
    await pv.waitForSelector("h1", { timeout: 15000 });
    assert.equal(await pv.getByRole("button", { name: /Lập chỉ mục AI/i }).count(), 0);
    await pv.goto(`${BASE_URL}/hiv-dossier`, { waitUntil: "domcontentloaded" });
    await pv.waitForSelector('button[role="tab"]:has-text("Chiến Lược III")', { timeout: 15000 });
    assert.equal(await pv.getByRole("button", { name: /Chốt khóa năm/i }).count(), 0);
    assert.equal(await horizontalOverflowPx(pv), 0);
    assert.deepEqual(vwrErrors, []);
    await vwrCtx.close();
  } finally {
    await browser.close();
  }
});
