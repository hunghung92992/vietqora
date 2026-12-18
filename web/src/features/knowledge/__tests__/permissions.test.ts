import test from "node:test";
import assert from "node:assert/strict";
import type { MeResponse, RoleCode } from "@/lib/types";
import type { ModuleCode } from "../types.ts";
import { canEditItem, canEditModule, canPractice, canViewLabCmeSummary, isSimplified } from "../permissions.ts";

const moduleCode: ModuleCode = "MOD-007";
function user(role: RoleCode, modules: string[] = []): MeResponse {
  return {
    user: { id: "u", email: "u@example.test", employee_code: null, full_name: "Test", role, account_tier: role === "SUPER_ADMIN" ? "ACC-001" : role === "LAB_ADMIN" ? "ACC-002" : "ACC-003", is_active: true, totp_enabled: false },
    tenant: { id: "lab", code: "LAB", name: "Lab", status: "ACTIVE", lab_code: "LAB", plan_code: "TEST", expires_at: null, organization_name: null, logo_s3_key: null, logo_url: null, enabled_modules: [], settings_json: {} },
    role, account_tier: role === "SUPER_ADMIN" ? "ACC-001" : role === "LAB_ADMIN" ? "ACC-002" : "ACC-003", permission_flags: [], scoped_permissions: { iso2429_chapters: [], knowledge_mods: modules, documents_editor: false }, session_locked: false, super_context: null,
  };
}

test("module editing obeys role and scoped permissions", () => {
  assert.equal(canEditModule(null, moduleCode), false);
  assert.equal(canEditModule(user("VIEWER", [moduleCode]), moduleCode), false);
  assert.equal(canEditModule(user("SUPER_ADMIN"), moduleCode), true);
  assert.equal(canEditModule(user("LAB_ADMIN"), moduleCode), true);
  assert.equal(canEditModule(user("QA", [moduleCode]), moduleCode), true);
  assert.equal(canEditModule(user("QA"), moduleCode), false);
  assert.equal(canEditModule(user("QA", ["MOD-006"]), moduleCode), false);
  assert.equal(canEditModule(user("LAB_STAFF", [moduleCode]), moduleCode), true);
  assert.equal(canEditModule(user("LAB_STAFF"), moduleCode), false);
});

test("GLOBAL content is editable only by SUPER_ADMIN", () => {
  const globalItem = { tenant_id: null, module_code: moduleCode };
  const labItem = { tenant_id: "lab", module_code: moduleCode };
  assert.equal(canEditItem(user("LAB_ADMIN"), globalItem), false);
  assert.equal(canEditItem(user("SUPER_ADMIN"), globalItem), true);
  assert.equal(canEditItem(user("LAB_ADMIN"), labItem), true);
  assert.equal(canEditItem(user("VIEWER"), labItem), false);
});

test("CME visibility, practice and simplified roles follow permissions", () => {
  assert.equal(canViewLabCmeSummary(user("QA")), true);
  assert.equal(canViewLabCmeSummary(user("LAB_STAFF")), false);
  assert.equal(canPractice(user("LAB_STAFF")), true);
  const inactive = user("LAB_STAFF");
  inactive.user.is_active = false;
  assert.equal(canPractice(inactive), false);
  assert.equal(isSimplified("LAB_STAFF"), true);
  assert.equal(isSimplified("VIEWER"), true);
  assert.equal(isSimplified("LAB_ADMIN"), false);
});
