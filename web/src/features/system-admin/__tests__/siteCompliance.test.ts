import test from "node:test";
import assert from "node:assert/strict";

import {
  DEFAULT_SITE_SETTINGS,
  SITE_COMPLIANCE_CERTIFICATES,
  isSafeCertificateUrl,
  resolveComplianceFooterVisible,
} from "../../../lib/site-compliance.ts";

test("compliance footer is hidden by default until SUPER_ADMIN enables it", () => {
  assert.equal(DEFAULT_SITE_SETTINGS.compliance_footer_visible, false);
  assert.equal(resolveComplianceFooterVisible(undefined), false);
  assert.equal(resolveComplianceFooterVisible(null), false);
  assert.equal(resolveComplianceFooterVisible({}), false);
  assert.equal(resolveComplianceFooterVisible({ compliance_footer_visible: false }), false);
  assert.equal(resolveComplianceFooterVisible({ compliance_footer_visible: true }), true);
});

test("compliance footer reserves MOIT and additional certificate slots", () => {
  assert.ok(SITE_COMPLIANCE_CERTIFICATES.length >= 3);
  assert.ok(SITE_COMPLIANCE_CERTIFICATES.some((item) => item.id === "moit"));
});

test("certificate URL validator allows HTTPS and online.gov.vn only", () => {
  assert.equal(isSafeCertificateUrl("https://vietqora.io.vn/certs"), true);
  assert.equal(isSafeCertificateUrl("http://online.gov.vn/Home/WebDetails/12345"), true);
  assert.equal(isSafeCertificateUrl("http://evil.example/phish"), false);
  assert.equal(isSafeCertificateUrl("javascript:alert(1)"), false);
  assert.equal(isSafeCertificateUrl("https://user:pass@vietqora.io.vn"), false);
  assert.equal(isSafeCertificateUrl(undefined), false);
});
