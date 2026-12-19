import test from "node:test";
import assert from "node:assert/strict";
import {
  escalationLabel,
  eventStatusLabel,
  eventTypeLabel,
  localInputToUtcIso,
  minutesToTime,
  parseJsonArrayText,
  severityLabel,
  SOURCE_META,
  timeToMinutes,
  utcIsoToLocalInput,
} from "../utils.ts";
import { getCalendarPermissions } from "../permissions.ts";
import type { MeResponse, RoleCode } from "@/lib/types";

function user(role: RoleCode): MeResponse {
  return {
    user: {
      id: "u",
      email: "u@example.test",
      employee_code: null,
      full_name: "Test",
      role,
      account_tier: role === "SUPER_ADMIN" ? "ACC-001" : role === "LAB_ADMIN" ? "ACC-002" : "ACC-003",
      is_active: true,
      totp_enabled: false,
    },
    tenant: {
      id: "lab",
      code: "LAB",
      name: "Lab",
      status: "ACTIVE",
      lab_code: "LAB",
      plan_code: "TEST",
      expires_at: null,
      organization_name: null,
      logo_s3_key: null,
      logo_url: null,
      enabled_modules: ["MOD-015"],
      settings_json: {},
    },
    role,
    account_tier: role === "SUPER_ADMIN" ? "ACC-001" : role === "LAB_ADMIN" ? "ACC-002" : "ACC-003",
    permission_flags: [],
    scoped_permissions: { iso2429_chapters: [], knowledge_mods: [], documents_editor: false },
    session_locked: false,
    super_context: null,
  };
}

test("minutes and time conversion clamps safely", () => {
  assert.equal(minutesToTime(450), "07:30");
  assert.equal(minutesToTime(1500), "23:59");
  assert.equal(timeToMinutes("07:30"), 450);
  assert.equal(timeToMinutes("24:00"), 0);
});

test("calendar permissions separate viewer, staff, QA and approvers", () => {
  assert.equal(getCalendarPermissions(user("VIEWER")).canWrite, false);
  assert.equal(getCalendarPermissions(user("LAB_STAFF")).canConfigure, false);
  assert.equal(getCalendarPermissions(user("QA")).canConfigure, true);
  assert.equal(getCalendarPermissions(user("QA")).canApprovePlan, false);
  assert.equal(getCalendarPermissions(user("LAB_ADMIN")).canApprovePlan, true);
});

test("six alert sources, escalation tiers and Vietnamese labels are stable", () => {
  assert.equal(Object.keys(SOURCE_META).length, 6);
  assert.equal(SOURCE_META.IQC.label, "Nội kiểm IQC");
  assert.equal(escalationLabel(1), "Tầng 1 · Kỹ thuật viên");
  assert.equal(escalationLabel(2), "Tầng 2 · QA / Trưởng khoa");
  assert.equal(escalationLabel(3), "Tầng 3 · Admin");
  assert.equal(severityLabel("CRITICAL"), "Nghiêm trọng");
  assert.equal(eventTypeLabel("MAINTENANCE"), "Bảo trì");
  assert.equal(eventStatusLabel("OPEN"), "Đang mở");
});

test("UTC ISO and datetime-local round-trip preserves exact epoch minute", () => {
  const original = "2026-12-20T01:30:00.000Z";
  const localStr = utcIsoToLocalInput(original);
  assert.match(localStr, /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/);
  assert.equal(localInputToUtcIso(localStr), original);
  assert.equal(localInputToUtcIso(""), null);
  assert.equal(utcIsoToLocalInput(null), "");
});

test("parseJsonArrayText handles empty, valid array, non-array and syntax errors", () => {
  assert.deepEqual(parseJsonArrayText(""), { value: [], error: null });
  assert.deepEqual(parseJsonArrayText('[{"name":"IQC"}]'), { value: [{ name: "IQC" }], error: null });
  assert.equal(parseJsonArrayText("{}").value, null);
  assert.ok(parseJsonArrayText("{}").error);
  assert.equal(parseJsonArrayText("[invalid").value, null);
  assert.ok(parseJsonArrayText("[invalid").error);
});
