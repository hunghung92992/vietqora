import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

export const BASE_URL = process.env.E2E_BASE_URL || "http://127.0.0.1:5173";
export const SEED_PASSWORD = process.env.E2E_SEED_PASSWORD || "VietqoraDemo#2026";
export const SHOT_DIR = process.env.E2E_SCREENSHOT_DIR || path.resolve("e2e-artifacts");

function resolvePlaywright() {
  const candidates = [
    process.env.PLAYWRIGHT_MODULE_PATH,
    "playwright",
    "C:/Users/User/AppData/Local/npm-cache/_npx/9833c18b2d85bc59/node_modules/playwright",
  ].filter(Boolean);
  for (const mod of candidates) {
    try {
      return require(mod);
    } catch {
      // try next candidate
    }
  }
  throw new Error(
    "Playwright package not found. Install playwright or set PLAYWRIGHT_MODULE_PATH."
  );
}

function resolveChromiumPath() {
  if (process.env.PLAYWRIGHT_CHROMIUM_PATH && fs.existsSync(process.env.PLAYWRIGHT_CHROMIUM_PATH)) {
    return process.env.PLAYWRIGHT_CHROMIUM_PATH;
  }
  const winDefault =
    "C:/Users/User/AppData/Local/ms-playwright/chromium-1255/chrome-win64/chrome.exe";
  if (fs.existsSync(winDefault)) return winDefault;
  return undefined;
}

export async function launchBrowser() {
  const { chromium } = resolvePlaywright();
  const executablePath = resolveChromiumPath();
  return chromium.launch({ headless: true, ...(executablePath ? { executablePath } : {}) });
}

export async function createTrackedContext(browser, viewport = { width: 1440, height: 900 }) {
  const ctx = await browser.newContext({ viewport });
  const page = await ctx.newPage();
  const errors = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") errors.push(`console.error: ${msg.text()}`);
  });
  page.on("pageerror", (err) => errors.push(`pageerror: ${err.message}`));
  page.on("response", (resp) => {
    if (resp.status() >= 500) errors.push(`HTTP ${resp.status()} ${resp.url()}`);
  });
  return { ctx, page, errors };
}

export async function loginAs(page, identifier) {
  await page.goto(`${BASE_URL}/login`, { waitUntil: "domcontentloaded" });
  await page
    .locator('input[type="text"], input[name="identifier"], input[id="login-identifier"]')
    .first()
    .fill(identifier);
  await page.locator("#login-password").fill(SEED_PASSWORD);
  await page.locator('button[type="submit"]').click();
  await page.waitForURL((u) => !u.pathname.includes("/login"), { timeout: 15000 });
}

export async function horizontalOverflowPx(page) {
  return page.evaluate(() => Math.max(0, document.documentElement.scrollWidth - window.innerWidth));
}

export async function assertNoVisibleZeroPii(page) {
  const text = await page.locator("body").innerText();
  if (/Zero-PII|0 PII/i.test(text)) {
    throw new Error(`Found forbidden visible Zero-PII text on ${page.url()}`);
  }
}

export async function saveShot(page, name) {
  fs.mkdirSync(SHOT_DIR, { recursive: true });
  await page.screenshot({ path: path.join(SHOT_DIR, name), fullPage: false });
}
