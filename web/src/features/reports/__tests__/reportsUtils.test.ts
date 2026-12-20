import test from "node:test";
import assert from "node:assert/strict";
import { canExportRaw, canLockManagementReview, canViewMultiLab, correlationStrengthLabel, dateRangeError, escapeHtml, flattenClusterMetrics, formatNumber, formatPercent, formatVnd } from "../utils.ts";

test("report permissions follow RBAC and explicit export flag", () => {
  assert.equal(canExportRaw({ permission_flags: ["EXPORT_RAW_BI_DATA"], role: "QA", tenant: {} as never }), true);
  assert.equal(canExportRaw({ permission_flags: [], role: "LAB_ADMIN", tenant: {} as never }), false);
  assert.equal(canLockManagementReview("LAB_ADMIN"), true);
  assert.equal(canLockManagementReview("QA"), false);
  assert.equal(canViewMultiLab("SUPER_ADMIN"), true);
  assert.equal(canViewMultiLab("LAB_ADMIN"), false);
});

test("date range rejects reversed and overlong periods", () => {
  assert.match(dateRangeError("2026-02-01", "2026-01-01") ?? "", /sau/);
  assert.match(dateRangeError("2025-01-01", "2026-01-03") ?? "", /366/);
  assert.equal(dateRangeError("2026-01-01", "2026-01-31"), null);
});

test("number, percent and VND formatting handle missing values safely", () => {
  assert.equal(formatNumber(1234567), "1.234.567");
  assert.equal(formatNumber(null), "—");
  assert.equal(formatPercent(98.25), "98.3%");
  assert.equal(formatPercent(undefined), "Chưa đủ dữ liệu");
  assert.match(formatVnd(1200000), /1\.200\.000/);
});

test("tooltip text escapes HTML metacharacters", () => {
  assert.equal(escapeHtml(`<img src=x onerror='x'>`), "&lt;img src=x onerror=&#39;x&#39;&gt;");
});

test("correlation strength and cluster metrics format in Vietnamese without raw JSON", () => {
  assert.equal(correlationStrengthLabel("STRONG"), "Mạnh");
  assert.equal(correlationStrengthLabel("NEGLIGIBLE"), "Không đáng kể");
  const rows = flattenClusterMetrics({
    id: "operations-assets",
    label: "Thiết bị–Kho FEFO–LIS",
    modules: ["MOD-013", "MOD-014"],
    metrics: { active_equipment: 4, inventory_value_vnd: 5000000 },
  });
  assert.equal(rows.length, 2);
  assert.equal(rows[0].label, "Thiết bị hoạt động");
  assert.equal(rows[0].display, "4");
  assert.equal(rows[1].label, "Giá trị tồn kho");
  assert.match(rows[1].display, /5\.000\.000/);
});
