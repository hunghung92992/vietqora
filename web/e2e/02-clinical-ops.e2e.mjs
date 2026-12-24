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

const CORE_ROUTES = [
  "/dashboard",
  "/catalogs",
  "/iqc",
  "/eqa",
  "/validation",
  "/capa",
  "/equipment-inventory",
  "/lis-bridge",
];

test("E2E-02: Core clinical operations routes render cleanly across 3 roles", async () => {
  const browser = await launchBrowser();
  try {
    // 1. LABA-ADM desktop walkthrough
    const { ctx: admCtx, page, errors: admErrors } = await createTrackedContext(browser);
    await loginAs(page, "LABA-ADM");
    for (const route of CORE_ROUTES) {
      await page.goto(`${BASE_URL}${route}`, { waitUntil: "domcontentloaded" });
      await page.waitForSelector("h1", { timeout: 15000 });
      await assertNoVisibleZeroPii(page);
      assert.equal(await horizontalOverflowPx(page), 0, `Overflow on ADM ${route}`);
    }
    await saveShot(page, "e2e02_adm_lis_bridge.png");
    assert.deepEqual(admErrors, []);
    await admCtx.close();

    // 2. LABA-VWR read-only check on dashboard & equipment (no VND financial column)
    const { ctx: vwrCtx, page: pv, errors: vwrErrors } = await createTrackedContext(browser);
    await loginAs(pv, "LABA-VWR");
    await pv.goto(`${BASE_URL}/dashboard`, { waitUntil: "domcontentloaded" });
    await pv.waitForSelector("h1", { timeout: 15000 });
    const dashText = await pv.locator("body").innerText();
    assert.ok(!/Giá trị tồn kho|VNĐ/i.test(dashText), "VIEWER dashboard must hide financial VND");
    assert.equal(await horizontalOverflowPx(pv), 0);
    await saveShot(pv, "e2e02_vwr_dashboard.png");
    assert.deepEqual(vwrErrors, []);
    await vwrCtx.close();

    // 3. LABA-KTV mobile 375px check on /dashboard & /iqc
    const { ctx: ktvCtx, page: pk, errors: ktvErrors } = await createTrackedContext(browser, {
      width: 375,
      height: 812,
    });
    await loginAs(pk, "LABA-KTV");
    for (const route of ["/dashboard", "/iqc"]) {
      await pk.goto(`${BASE_URL}${route}`, { waitUntil: "domcontentloaded" });
      await pk.waitForSelector("h1", { timeout: 15000 });
      assert.equal(await horizontalOverflowPx(pk), 0, `Mobile overflow on KTV ${route}`);
    }
    assert.deepEqual(ktvErrors, []);
    await ktvCtx.close();
  } finally {
    await browser.close();
  }
});
