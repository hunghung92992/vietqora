import assert from "node:assert/strict";
import test from "node:test";
import { bumpDocumentVersion, formatIsoDateVi, parseCriteriaCsv } from "../constants.ts";
import {
  canAckDocument,
  canCreateNewVersion,
  canEditDocuments,
  canReindexDocument,
  canViewAckReport,
  isDocumentsEnabled,
} from "../permissions.ts";
import type { MeResponse } from "../../../lib/types.ts";

function makeMe(overrides: Partial<MeResponse>): MeResponse {
  return {
    user: {
      id: "u1",
      email: "doc@vietqora.local",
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
      enabled_modules: ["DOCUMENTS"],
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

test("Documents helpers bump version, parse criteria CSV, and format Vietnamese dates", () => {
  assert.equal(bumpDocumentVersion("1.0"), "2.0");
  assert.equal(bumpDocumentVersion("v2.3"), "v3.0");
  assert.equal(bumpDocumentVersion("3"), "4");
  assert.deepEqual(parseCriteriaCsv("1.1, 2.1; 1.1  2.3"), ["1.1", "2.1", "2.3"]);
  assert.equal(formatIsoDateVi("2026-12-23"), "23/12/2026");
  assert.equal(formatIsoDateVi(null), "—");
});

test("Documents RBAC enforces 2-tier edit, VIEWER read+ACK only, and scoped documents_editor", () => {
  const admin = makeMe({ role: "LAB_ADMIN" });
  const staffPlain = makeMe({ role: "LAB_STAFF" });
  const staffEditor = makeMe({
    role: "LAB_STAFF",
    scoped_permissions: {
      documents_editor: true,
      iso2429_chapters: [],
      knowledge_mods: [],
      validation_guide_editor: false,
    },
  });
  const viewer = makeMe({ role: "VIEWER" });

  assert.equal(isDocumentsEnabled(admin), true);
  assert.equal(
    isDocumentsEnabled(makeMe({ tenant: { ...admin.tenant, enabled_modules: ["MOD-004"] } })),
    true,
  );
  assert.equal(
    isDocumentsEnabled(makeMe({ tenant: { ...admin.tenant, enabled_modules: ["MOD-001"] } })),
    false,
  );
  assert.equal(canEditDocuments(admin), true);
  assert.equal(canEditDocuments(staffPlain), false);
  assert.equal(canEditDocuments(staffEditor), true);
  assert.equal(canEditDocuments(viewer), false);
  assert.equal(canViewAckReport(viewer), false);
  assert.equal(canViewAckReport(staffEditor), true);
  assert.equal(canAckDocument(viewer, "ACTIVE"), true);
  assert.equal(canAckDocument(viewer, "DRAFT"), false);
  assert.equal(canCreateNewVersion(admin, "ACTIVE"), true);
  assert.equal(canCreateNewVersion(admin, "OBSOLETE"), false);
  assert.equal(canReindexDocument(admin, "ACTIVE"), true);
  assert.equal(canReindexDocument(admin, "DRAFT"), false);
  assert.equal(canReindexDocument(admin, "PENDING"), false);
  assert.equal(canReindexDocument(admin, "OBSOLETE"), false);
  assert.equal(canReindexDocument(staffEditor, "ACTIVE"), true);
  assert.equal(canReindexDocument(staffPlain, "ACTIVE"), false);
  assert.equal(canReindexDocument(viewer, "ACTIVE"), false);
});
