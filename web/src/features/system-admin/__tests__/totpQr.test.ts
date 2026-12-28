import test from "node:test";
import assert from "node:assert/strict";

import {
  generateTotpQrDataUrl,
  isValidOtpauthUri,
} from "../../../lib/totp-qr.ts";

test("isValidOtpauthUri accepts valid TOTP URIs and rejects invalid schemes", () => {
  assert.equal(
    isValidOtpauthUri(
      "otpauth://totp/VIETQORA:admin@vietqora.io.vn?secret=JBSWY3DPEHPK3PXP&issuer=VIETQORA&algorithm=SHA1&digits=6&period=30",
    ),
    true,
  );
  assert.equal(isValidOtpauthUri("https://evil.example/?secret=abc"), false);
  assert.equal(isValidOtpauthUri("otpauth://totp/VIETQORA:no-secret"), false);
  assert.equal(isValidOtpauthUri(""), false);
});

test("generateTotpQrDataUrl creates a local PNG data URL for valid otpauth URI", async () => {
  const uri =
    "otpauth://totp/VIETQORA:admin@vietqora.io.vn?secret=JBSWY3DPEHPK3PXP&issuer=VIETQORA";
  const url = await generateTotpQrDataUrl(uri);
  assert.ok(url.startsWith("data:image/png;base64,"));
  assert.ok(url.length > 200);
});
