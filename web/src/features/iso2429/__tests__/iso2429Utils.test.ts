import assert from "node:assert/strict";
import test from "node:test";
import {
  canEditChapter,
  canImportXlsx,
  canLockCabinet,
  canReopenCabinet,
  canViewPersonnel,
  isForcedInspectorView,
  isIso2429Enabled,
} from "../permissions.ts";
import {
  ISO2429_CHAPTERS,
  compareCriterionCode,
  escapeHtml,
  formatCriterionText,
  formatPct,
  formatQualityLevel,
  formatSubItemLabel,
  formatValidityRange,
  getEmbeddableLinkUrl,
  getSafeExternalUrl,
  isAudioEvidence,
  isEvidenceExpired,
  isVideoEvidence,
} from "../constants.ts";
import type { MeResponse } from "../../../lib/types.ts";

function makeMe(overrides: Partial<MeResponse>): MeResponse {
  return {
    user: {
      id: "u1",
      email: "a@vietqora.local",
      employee_code: "LABA-ADM",
      full_name: "Admin",
      role: "LAB_ADMIN",
      account_tier: "ACC-002",
      is_active: true,
      totp_enabled: false,
    },
    tenant: {
      id: "t1",
      code: "LABA",
      name: "Lab A",
      status: "ACTIVE",
      lab_code: "LABA",
      plan_code: "PRO",
      expires_at: null,
      enabled_modules: ["MOD-004"],
      organization_name: "Lab A",
      logo_s3_key: null,
      logo_url: null,
      settings_json: {},
    },
    role: "LAB_ADMIN",
    account_tier: "ACC-002",
    permission_flags: [],
    scoped_permissions: {
      documents_editor: false,
      iso2429_chapters: [],
      knowledge_mods: [],
      validation_guide_editor: false,
    },
    session_locked: false,
    super_context: null,
    ...overrides,
  };
}

test("ISO2429_CHAPTERS has 12 sequential chapters, clean hints, and numeric code sorting", () => {
  assert.equal(ISO2429_CHAPTERS.length, 12);
  assert.equal(ISO2429_CHAPTERS[0]?.no, 1);
  assert.equal(ISO2429_CHAPTERS[9]?.hint, "");
  assert.equal(ISO2429_CHAPTERS[10]?.hint, "");
  assert.equal(ISO2429_CHAPTERS[11]?.no, 12);
  const codes = ["1.10", "1.2", "1.1", "1.9", "1.15"].sort(compareCriterionCode);
  assert.deepEqual(codes, ["1.1", "1.2", "1.9", "1.10", "1.15"]);
  assert.equal(
    formatCriterionText("1.4", "1.4. .PXN có xây dựng mục tiêu"),
    "1.4. PXN có xây dựng mục tiêu",
  );
  assert.equal(formatQualityLevel("Muc4"), "Mức 4");
  assert.equal(formatPct(88.24), "88.2%");
  assert.equal(escapeHtml("<img onerror=1>"), "&lt;img onerror=1&gt;");
  assert.equal(isAudioEvidence("audio/mpeg", "voice.mp3"), true);
  assert.equal(isVideoEvidence("video/mp4", "demo.mp4"), true);
  assert.equal(isEvidenceExpired({ status: "ACTIVE", valid_until_year: 2025 }, 2026), true);
  assert.equal(isEvidenceExpired({ status: "ACTIVE", valid_until_year: 2026 }, 2026), false);
  assert.equal(getSafeExternalUrl("javascript:alert(1)"), null);
  assert.equal(getSafeExternalUrl("https://user:pass@example.com"), null);
  assert.equal(getSafeExternalUrl("https://vietqora.vn/docs"), "https://vietqora.vn/docs");
  assert.equal(
    getEmbeddableLinkUrl("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
    "https://www.youtube.com/embed/dQw4w9WgXcQ",
  );
  assert.equal(formatValidityRange(2026, null), "2026+");
  assert.equal(formatValidityRange(2026, 2026), "Năm 2026");
  assert.equal(formatValidityRange(2026, 2028), "2026–2028");
  assert.equal(formatSubItemLabel("1.8.a", "a) Tuyên bố chính sách"), "a) Tuyên bố chính sách");
  assert.equal(formatSubItemLabel("1.8.b", "Cấu trúc hệ thống"), "b) Cấu trúc hệ thống");
});

test("RBAC enforces Inspector View, VIEWER read-only, scoped chapter edit, and lock/reopen", () => {
  const admin = makeMe({ role: "LAB_ADMIN", permission_flags: ["REOPEN_LOCKED_PERIOD"] });
  const staffCh3 = makeMe({
    role: "LAB_STAFF",
    scoped_permissions: {
      documents_editor: false,
      iso2429_chapters: [3],
      knowledge_mods: [],
      validation_guide_editor: false,
    },
  });
  const viewer = makeMe({ role: "VIEWER" });

  assert.equal(isIso2429Enabled(admin), true);
  assert.equal(isForcedInspectorView(viewer), true);
  assert.equal(isForcedInspectorView(admin), false);
  assert.equal(canEditChapter(admin, 1, "OPEN", false), true);
  assert.equal(canEditChapter(admin, 1, "LOCKED", false), false);
  assert.equal(canEditChapter(admin, 1, "OPEN", true), false);
  assert.equal(canEditChapter(staffCh3, 3, "OPEN", false), true);
  assert.equal(canEditChapter(staffCh3, 4, "OPEN", false), false);
  assert.equal(canEditChapter(viewer, 1, "OPEN", false), false);
  assert.equal(canLockCabinet(admin, false), true);
  assert.equal(canLockCabinet(staffCh3, false), false);
  assert.equal(canReopenCabinet(admin, false), true);
  assert.equal(canImportXlsx(admin, "OPEN", false), true);
  assert.equal(canImportXlsx(admin, "LOCKED", false), false);
  assert.equal(canViewPersonnel(viewer), false);
  assert.equal(canViewPersonnel(staffCh3), true);
});
