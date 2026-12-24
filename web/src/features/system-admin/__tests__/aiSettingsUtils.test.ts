import assert from "node:assert/strict";
import test from "node:test";
import {
  MODE_LABELS,
  PRESET_DEFAULTS,
  buildOpenRouterAuthUrl,
  createCodeChallenge,
  createCodeVerifier,
  providerKind,
  validateBaseUrl,
  validateModel,
  validateQuota,
} from "../aiSettingsUtils.ts";

test("OpenRouter PKCE verifier, challenge and auth URL are valid S256", async () => {
  const verifier = createCodeVerifier();
  assert.ok(verifier.length >= 43 && verifier.length <= 128);
  assert.match(verifier, /^[A-Za-z0-9_-]+$/);
  const challenge = await createCodeChallenge(verifier);
  assert.match(challenge, /^[A-Za-z0-9_-]+$/);
  const authUrl = new URL(await buildOpenRouterAuthUrl("https://lab.vietqora.vn", verifier));
  assert.equal(authUrl.origin, "https://openrouter.ai");
  assert.equal(authUrl.pathname, "/auth");
  assert.equal(authUrl.searchParams.get("callback_url"), "https://lab.vietqora.vn/system-admin?tab=ai");
  assert.equal(authUrl.searchParams.get("code_challenge_method"), "S256");
  assert.equal(authUrl.searchParams.get("code_challenge"), challenge);
});

test("AI presets, provider kinds and validators enforce safe URLs, models and quotas", () => {
  assert.equal(providerKind("gemini"), "gemini");
  assert.equal(providerKind("openrouter"), "openai_compatible");
  assert.ok(PRESET_DEFAULTS.openrouter);
  assert.equal(PRESET_DEFAULTS.gemini.model, "gemini-4-helium");
  assert.ok(PRESET_DEFAULTS.gemini.models.includes("gemini-4-helium"));
  assert.ok(PRESET_DEFAULTS.gemini.models.includes("gemini-3.8-flash"));
  assert.equal(Object.keys(PRESET_DEFAULTS).length, 6);
  for (const preset of Object.values(PRESET_DEFAULTS)) {
    assert.ok(preset.badge.length > 0);
    assert.equal(preset.steps.length, 2);
  }
  assert.ok(MODE_LABELS.OPENROUTER_OAUTH.includes("OpenRouter"));

  assert.equal(validateModel("gemini-2.5-flash"), null);
  assert.ok(validateModel("   "));
  assert.equal(validateQuota(100), null);
  assert.ok(validateQuota(0));
  assert.ok(validateQuota(100_001));

  assert.equal(validateBaseUrl("https://openrouter.ai/api/v1"), null);
  assert.equal(validateBaseUrl("http://localhost:11434/v1"), null);
  assert.ok(validateBaseUrl("http://169.254.169.254/latest/meta-data"));
  assert.ok(validateBaseUrl("https://user:pass@evil.example/v1"));
  assert.ok(validateBaseUrl("javascript:alert(1)"));
});
