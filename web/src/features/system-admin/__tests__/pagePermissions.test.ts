import test from "node:test";
import assert from "node:assert/strict";

import {
  ALL_PAGE_KEYS,
  canEditPage,
  canViewPage,
  countCustomPagePermissions,
  getEffectivePageAccess,
  isPageForcedReadOnly,
  sanitizePagePermissionsForRole,
} from "../../../lib/page-permissions.ts";
import type { MeResponse, PageAccessLevel, RoleCode } from "../../../lib/types.ts";

function makeMe(
  role: RoleCode,
  pagePermissions?: Record<string, PageAccessLevel>,
  flags: MeResponse["permission_flags"] = [],
): MeResponse {
  return {
    user: {
      id: "u1",
      email: "user@lab.test",
      employee_code: "LABA-TEST",
      full_name: "Test Member",
      role,
      account_tier: role === "SUPER_ADMIN" ? "ACC-001" : role === "LAB_ADMIN" ? "ACC-002" : "ACC-003",
      is_active: true,
      totp_enabled: false,
    },
    tenant: {
      id: "t1",
      code: "LAB-A",
      name: "Lab A",
      status: "ACTIVE",
      lab_code: "LAB-04",
      plan_code: "PRO_1Y",
      expires_at: null,
      organization_name: null,
      logo_s3_key: null,
      logo_url: null,
      enabled_modules: ["MOD-001", "MOD-004", "MOD-015"],
      settings_json: {},
    },
    role,
    account_tier: role === "SUPER_ADMIN" ? "ACC-001" : role === "LAB_ADMIN" ? "ACC-002" : "ACC-003",
    permission_flags: flags,
    scoped_permissions: {
      iso2429_chapters: [],
      hiv_drawers: [],
      knowledge_mods: [],
      documents_editor: false,
      page_permissions: pagePermissions,
    },
    session_locked: false,
    super_context: null,
  };
}

test("20 canonical page keys match backend whitelist", () => {
  assert.equal(ALL_PAGE_KEYS.length, 20);
  assert.ok(ALL_PAGE_KEYS.includes("hiv-dossier"));
  assert.ok(ALL_PAGE_KEYS.includes("articles"));
  assert.equal(ALL_PAGE_KEYS.includes("system-admin" as never), false);
});

test("LAB_STAFF honors NONE, VIEW, EDIT and defaults safely", () => {
  const staff = makeMe("LAB_STAFF", {
    "hiv-dossier": "NONE",
    eqa: "VIEW",
    documents: "EDIT",
  });
  assert.equal(canViewPage(staff, "hiv-dossier"), false);
  assert.equal(canEditPage(staff, "hiv-dossier"), false);
  assert.equal(canViewPage(staff, "eqa"), true);
  assert.equal(canEditPage(staff, "eqa"), false);
  assert.equal(isPageForcedReadOnly(staff, "eqa"), true);
  assert.equal(canEditPage(staff, "documents"), true);
  assert.equal(isPageForcedReadOnly(staff, "documents"), false);
  assert.equal(canViewPage(staff, "iqc"), true);
  assert.equal(canEditPage(staff, "iqc"), true);
  assert.equal(countCustomPagePermissions(staff.scoped_permissions.page_permissions), 3);
});

test("LAB_ADMIN and SUPER_ADMIN bypass page_permissions restrictions", () => {
  const admin = makeMe("LAB_ADMIN", { iqc: "NONE", eqa: "VIEW" });
  assert.equal(getEffectivePageAccess(admin, "iqc"), undefined);
  assert.equal(canViewPage(admin, "iqc"), true);
  assert.equal(canEditPage(admin, "eqa"), true);
  assert.equal(isPageForcedReadOnly(admin, "eqa"), false);
});

test("VIEWER allows NONE/VIEW restriction, clamps EDIT to VIEW, and blocks audit-logs", () => {
  const viewer = makeMe("VIEWER", {
    capa: "NONE",
    iqc: "EDIT",
    "audit-logs": "VIEW",
  });
  assert.equal(canViewPage(viewer, "capa"), false);
  assert.equal(getEffectivePageAccess(viewer, "iqc"), "VIEW");
  assert.equal(canEditPage(viewer, "iqc"), false);
  assert.equal(canViewPage(viewer, "audit-logs"), false);

  const sanitized = sanitizePagePermissionsForRole("VIEWER", {
    capa: "NONE",
    iqc: "EDIT",
    "audit-logs": "VIEW",
    unknown: "NONE",
  });
  assert.deepEqual(sanitized, { capa: "NONE", iqc: "VIEW" });
});
