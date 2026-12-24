import assert from "node:assert/strict";
import test from "node:test";
import {
  STORAGE_BOX_PRESETS,
  clampBoxDimension,
  compareItemCode,
  detectClientPii,
  formatValidityRange,
  getEmbeddableUrl,
  getMediaKind,
  getSafeExternalUrl,
  upsertStorageSlot,
} from "../constants.ts";
import {
  canEditHivDossier,
  canEditHivDrawer,
  canManageHivCabinet,
  canReopenHivCabinet,
  hasHivDossierAccess,
} from "../permissions.ts";
import type { MeResponse } from "../../../lib/types.ts";

function fakeMe(
  overrides: Partial<MeResponse> = {},
  enabledModules: string[] = ["MOD-004"],
): MeResponse {
  return {
    user_id: "u1",
    email: "adm@laba.local",
    employee_code: "LABA-ADM",
    full_name: "Admin A",
    role: "LAB_ADMIN",
    account_tier: "ACC-002",
    totp_enabled: false,
    permission_flags: [],
    scoped_permissions: {
      iso2429_chapters: [],
      knowledge_mods: [],
      documents_editor: false,
    },
    tenant: {
      id: "t1",
      code: "LABA",
      name: "Lab A",
      status: "ACTIVE",
      lab_code: "LABA",
      plan_code: "PRO",
      expires_at: null,
      enabled_modules: enabledModules,
    },
    super_context: null,
    ...overrides,
  } as MeResponse;
}

test("HIV dossier RBAC permissions follow VIEWER read-only & REOPEN flag", () => {
  assert.equal(hasHivDossierAccess(fakeMe({}, ["MOD-004"])), true);
  assert.equal(hasHivDossierAccess(fakeMe({}, [])), false);
  assert.equal(canEditHivDossier(fakeMe({ role: "LAB_ADMIN" })), true);
  assert.equal(canEditHivDossier(fakeMe({ role: "QA" })), true);
  assert.equal(canEditHivDossier(fakeMe({ role: "VIEWER" })), false);
  assert.equal(canEditHivDossier(fakeMe({ role: "LAB_STAFF" })), false);
  const ktvScoped = fakeMe({
    role: "LAB_STAFF",
    scoped_permissions: {
      iso2429_chapters: [1],
      hiv_drawers: [4, 5],
      knowledge_mods: [],
      documents_editor: false,
    },
  });
  assert.equal(canEditHivDossier(ktvScoped), true);
  assert.equal(canEditHivDrawer(ktvScoped, 4), true);
  assert.equal(canEditHivDrawer(ktvScoped, 5), true);
  assert.equal(canEditHivDrawer(ktvScoped, 1), false);
  assert.equal(canManageHivCabinet(ktvScoped), false);
  assert.equal(canManageHivCabinet(fakeMe({ role: "QA" })), true);
  assert.equal(
    canEditHivDossier(
      fakeMe({
        role: "LAB_STAFF",
        scoped_permissions: {
          iso2429_chapters: [1],
          hiv_drawers: [],
          knowledge_mods: [],
          documents_editor: false,
        },
      }),
    ),
    false,
  );
  assert.equal(canReopenHivCabinet(fakeMe({ role: "LAB_ADMIN", permission_flags: [] })), false);
  assert.equal(canReopenHivCabinet(fakeMe({ role: "LAB_ADMIN", permission_flags: ["REOPEN_LOCKED_PERIOD"] })), true);
  assert.equal(canReopenHivCabinet(fakeMe({ role: "VIEWER", permission_flags: ["REOPEN_LOCKED_PERIOD"] })), false);
});

test("Zero-PII detector catches CCCD/phone and HL7 PID while allowing anonymous codes", () => {
  assert.equal(detectClientPii("HIV-26-0042"), null);
  assert.equal(detectClientPii("Determine HIV-1/2 Lot A2026"), null);
  assert.ok(detectClientPii("0912345678"));
  assert.ok(detectClientPii("PID|1||BN001"));
});

test("Validity, item sorting, media kind, safe URL & HIVBM005 7x10 grid helpers work", () => {
  assert.equal(formatValidityRange(2026, null), "2026+");
  assert.equal(formatValidityRange(2026, 2028), "2026–2028");
  assert.ok(compareItemCode("1.2", "1.10") < 0);
  assert.equal(getMediaKind("scan.PDF"), "pdf");
  assert.equal(getMediaKind("photo.webp"), "image");
  assert.equal(getMediaKind("brief.mp3"), "audio");
  assert.equal(getMediaKind("demo.mp4"), "video");
  assert.equal(getSafeExternalUrl("javascript:alert(1)"), null);
  assert.equal(getSafeExternalUrl("http://evil.example/x"), null);
  assert.equal(getSafeExternalUrl("https://moh.gov.vn/doc"), "https://moh.gov.vn/doc");
  assert.equal(getEmbeddableUrl("https://youtu.be/abc123"), "https://www.youtube.com/embed/abc123");

  const s1 = upsertStorageSlot([], { slot: 12, code: "HIV-26-012", status: "POS" }, 12);
  assert.equal(s1.length, 1);
  assert.equal(s1[0]?.code, "HIV-26-012");
  const s2 = upsertStorageSlot(s1, null, 12);
  assert.equal(s2.length, 0);
  assert.ok(STORAGE_BOX_PRESETS.length >= 6);
  assert.equal(clampBoxDimension(0, 7), 1);
  assert.equal(clampBoxDimension(99, 10), 12);
  assert.equal(clampBoxDimension(9, 7), 9);
});
