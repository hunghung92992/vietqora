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

test("E2E-01: Auth, Auto-Lock, HIV 8-drawer scoped RBAC, and VIEWER/KTV denial", async () => {
  const browser = await launchBrowser();
  try {
    // 1. LABA-ADM desktop: login + HIV 8-drawer permission toggle on Tab 1 + restore
    const { ctx: admCtx, page, errors: admErrors } = await createTrackedContext(browser);
    await loginAs(page, "LABA-ADM");
    await page.goto(`${BASE_URL}/system-admin`, { waitUntil: "domcontentloaded" });
    await page.waitForSelector('text=LABA-KTV', { timeout: 12000 });
    await assertNoVisibleZeroPii(page);

    const ktvRow = page.locator("tr", { hasText: "LABA-KTV" }).first();
    await ktvRow.getByRole("button", { name: /Sửa|Phân quyền/i }).first().click();
    await page.waitForSelector('[data-testid="hiv-drawer-perm-4"]', { timeout: 10000 });
    await page.locator('[data-testid="hiv-drawer-perm-4"]').click();
    await page.waitForSelector('[data-testid="hiv-drawer-perm-4"][aria-pressed="true"]', {
      timeout: 5000,
    });
    await page.getByRole("button", { name: /Lưu phân quyền/i }).click();
    await page.waitForSelector('[data-testid="admin-success-banner"]', { timeout: 10000 });
    assert.ok((await ktvRow.innerText()).includes("1/8 ngăn HIV"), "Expected 1/8 ngăn HIV badge");

    // Restore LABA-KTV back to 0/8 ngăn HIV
    await ktvRow.getByRole("button", { name: /Sửa|Phân quyền/i }).first().click();
    await page.waitForSelector('[data-testid="hiv-drawer-perm-4"][aria-pressed="true"]', {
      timeout: 10000,
    });
    await page.locator('[data-testid="hiv-drawer-perm-4"]').click();
    await page.getByRole("button", { name: /Lưu phân quyền/i }).click();
    await page.waitForSelector('[data-testid="admin-success-banner"]', { timeout: 10000 });

    // 2. Per-page permissions matrix: hide hiv-dossier & set eqa=VIEW for LABA-KTV
    await ktvRow.getByRole("button", { name: /Sửa|Phân quyền/i }).first().click();
    await page.waitForSelector('[data-testid="page-permissions-matrix"]', { timeout: 10000 });
    await page.locator('[data-testid="page-perm-hiv-dossier-NONE"]').click();
    await page.locator('[data-testid="page-perm-eqa-VIEW"]').click();
    await saveShot(page, "e2e01_adm_page_permissions.png");
    await page.getByRole("button", { name: /Lưu phân quyền/i }).click();
    await ktvRow.getByText("2 trang tùy chỉnh").waitFor({ timeout: 10000 });

    // 3. LABA-KTV desktop: verify hiv-dossier hidden in Sidebar + blocked by guard, eqa read-only
    const { ctx: ktvDeskCtx, page: pDesk, errors: ktvDeskErrors } =
      await createTrackedContext(browser);
    await loginAs(pDesk, "LABA-KTV");
    assert.equal(await pDesk.locator('a[href="/hiv-dossier"]').count(), 0, "Hidden page leaked in sidebar");
    await pDesk.goto(`${BASE_URL}/hiv-dossier`, { waitUntil: "domcontentloaded" });
    await pDesk.waitForSelector('[data-testid="access-denied-card"]', { timeout: 12000 });
    await pDesk.goto(`${BASE_URL}/eqa`, { waitUntil: "domcontentloaded" });
    await pDesk.waitForSelector('[data-testid="page-readonly-banner"]', { timeout: 12000 });
    await saveShot(pDesk, "e2e01_ktv_page_restricted.png");
    assert.equal(await horizontalOverflowPx(pDesk), 0);
    assert.deepEqual(ktvDeskErrors, []);
    await ktvDeskCtx.close();

    // Restore LABA-KTV per-page permissions back to role default
    await ktvRow.getByRole("button", { name: /Sửa|Phân quyền/i }).first().click();
    await page.waitForSelector('[data-testid="page-permissions-matrix"]', { timeout: 10000 });
    await page.getByRole("button", { name: /Mặc định vai trò/i }).click();
    await page.getByRole("button", { name: /Lưu phân quyền/i }).click();
    await page.waitForSelector('[data-testid="page-permissions-matrix"]', {
      state: "hidden",
      timeout: 10000,
    });
    await page.waitForFunction(
      () => {
        const rows = Array.from(document.querySelectorAll("tr"));
        const row = rows.find((r) => r.textContent?.includes("LABA-KTV"));
        return Boolean(row && !row.textContent?.includes("trang tùy chỉnh"));
      },
      { timeout: 10000 },
    );

    assert.equal(await horizontalOverflowPx(page), 0);
    await saveShot(page, "e2e01_adm_system_admin.png");
    assert.deepEqual(admErrors, []);
    await admCtx.close();

    // 4. LABA-KTV mobile 375x812: denied /system-admin?tab=ai, 0px overflow, no AI gear shortcut
    const { ctx: ktvCtx, page: p2, errors: ktvErrors } = await createTrackedContext(browser, {
      width: 375,
      height: 812,
    });
    await loginAs(p2, "LABA-KTV");
    await p2.goto(`${BASE_URL}/system-admin?tab=ai`, { waitUntil: "domcontentloaded" });
    await p2.waitForSelector('[data-testid="access-denied-card"]', { timeout: 12000 });
    const deniedText = await p2.locator('[data-testid="access-denied-card"]').innerText();
    assert.ok(!/MOD-017|ACC-00|FORBIDDEN/.test(deniedText), "KTV denied card leaked IT codes");
    assert.equal(await horizontalOverflowPx(p2), 0);
    assert.equal(await p2.locator('[data-testid="assistant-settings-shortcut"]').count(), 0);
    await saveShot(p2, "e2e01_ktv_denied_mobile.png");
    assert.deepEqual(ktvErrors, []);
    await ktvCtx.close();

    // 3. LABA-VWR desktop: denied /system-admin?tab=ai
    const { ctx: vwrCtx, page: p3, errors: vwrErrors } = await createTrackedContext(browser);
    await loginAs(p3, "LABA-VWR");
    await p3.goto(`${BASE_URL}/system-admin?tab=ai`, { waitUntil: "domcontentloaded" });
    await p3.waitForSelector('[data-testid="access-denied-card"]', { timeout: 12000 });
    assert.equal(await horizontalOverflowPx(p3), 0);
    assert.deepEqual(vwrErrors, []);
    await vwrCtx.close();
  } finally {
    await browser.close();
  }
});
