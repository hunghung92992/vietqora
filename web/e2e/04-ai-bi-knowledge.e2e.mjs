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

const EXTRA_ROUTES = [
  "/calendar",
  "/reports",
  "/slides",
  "/test-library",
  "/3d-simulation",
  "/regulations",
  "/news",
  "/articles",
];

test("E2E-04: Lab AI Settings (BYOK/DISABLED/Default), Calendar, BI Reports, and Knowledge", async () => {
  const browser = await launchBrowser();
  try {
    const { ctx, page, errors } = await createTrackedContext(browser);
    await loginAs(page, "LABA-ADM");

    // 1. Open floating Assistant chatbox -> navigate via Sidebar to another page -> verify chatbox stays open & preserves draft!
    await page.waitForSelector('button:has-text("Trợ lý AI")', { timeout: 15000 });
    await page.locator('button:has-text("Trợ lý AI")').first().click();
    await page.waitForSelector('[data-testid="assistant-floating-panel"]', { timeout: 10000 });
    await page.locator('[data-testid="assistant-chat-input"]').fill("Kiểm tra giữ khung chat khi chuyển trang");
    await page.locator('aside a[href="/iqc"]').first().click();
    await page.waitForURL("**/iqc", { timeout: 10000 });
    await page.waitForSelector('[data-testid="assistant-floating-panel"]', { timeout: 5000 });
    assert.equal(
      await page.locator('[data-testid="assistant-chat-input"]').inputValue(),
      "Kiểm tra giữ khung chat khi chuyển trang",
      "Floating chatbox must stay open and preserve draft across subpage navigation"
    );
    await saveShot(page, "e2e04_adm_floating_chat_cross_route.png");

    // Jump to /system-admin?tab=ai via gear shortcut
    await page.waitForSelector('[data-testid="assistant-settings-shortcut"]', { timeout: 10000 });
    await page.locator('[data-testid="assistant-settings-shortcut"]').click();
    await page.waitForURL("**/system-admin?tab=ai", { timeout: 10000 });
    await page.waitForSelector("text=Cấu hình Trợ lý AI cho phòng xét nghiệm", { timeout: 10000 });

    // Save BYOK OpenRouter key via visual provider cards -> verify masked hint & raw secret hidden
    await page.locator('input[name="ai-mode"][value="LAB_API_KEY"]').check();
    await page.waitForSelector('[data-testid="ai-preset-gemini"]', { timeout: 5000 });
    await page.locator('[data-testid="ai-preset-openrouter"]').click();
    await page.locator("#ai-key").fill("sk-or-v1-gatep5-secret-9876");
    await page.locator("#ai-quota").fill("250");
    await page.getByRole("button", { name: /Lưu cấu hình/i }).click();
    await page.waitForSelector("text=sk-o…9876", { timeout: 10000 });
    const bodyText = await page.locator("body").innerText();
    assert.ok(!bodyText.includes("sk-or-v1-gatep5-secret-9876"), "Raw API key must never appear");
    await saveShot(page, "e2e04_adm_ai_byok.png");

    // Save DISABLED cleanly, then clear key and restore SYSTEM_DEFAULT
    await page.locator('input[name="ai-mode"][value="DISABLED"]').check();
    await page.getByRole("button", { name: /Lưu cấu hình/i }).click();
    await page.waitForSelector("text=Đã lưu cấu hình Trợ lý AI của phòng xét nghiệm.", {
      timeout: 10000,
    });
    await page.locator('input[name="ai-mode"][value="LAB_API_KEY"]').check();
    await page.getByRole("button", { name: /Xóa key đã lưu/i }).click();
    await page.locator('input[name="ai-mode"][value="SYSTEM_DEFAULT"]').check();
    await page.getByRole("button", { name: /Lưu cấu hình/i }).click();
    await page.waitForSelector("text=Đã lưu cấu hình Trợ lý AI của phòng xét nghiệm.", {
      timeout: 10000,
    });

    // 2. Calendar, BI Reports, and 6 Knowledge portals
    for (const route of EXTRA_ROUTES) {
      await page.goto(`${BASE_URL}${route}`, { waitUntil: "domcontentloaded" });
      await page.waitForSelector("h1", { timeout: 15000 });
      await assertNoVisibleZeroPii(page);
      assert.equal(await horizontalOverflowPx(page), 0, `Overflow on ADM ${route}`);
    }
    await saveShot(page, "e2e04_adm_articles.png");
    assert.deepEqual(errors, []);
    await ctx.close();
  } finally {
    await browser.close();
  }
});
