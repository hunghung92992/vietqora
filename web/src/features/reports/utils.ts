import type { PermissionFlag, RoleCode } from "@/lib/types";
import type { ReportsUser } from "./types";

export function canExportRaw(user: ReportsUser): boolean {
  return user.permission_flags.includes("EXPORT_RAW_BI_DATA");
}

export function canLockManagementReview(role: RoleCode): boolean {
  return role === "LAB_ADMIN" || role === "TRUONG_KHOA" || role === "SUPER_ADMIN";
}

export function canViewMultiLab(role: RoleCode): boolean {
  return role === "SUPER_ADMIN";
}

export function hasPermission(flags: PermissionFlag[], flag: PermissionFlag): boolean {
  return flags.includes(flag);
}

export function dateRangeError(from: string, to: string): string | null {
  if (!from || !to) return "Chọn đầy đủ ngày bắt đầu và ngày kết thúc.";
  if (from > to) return "Ngày bắt đầu không được sau ngày kết thúc.";
  const start = new Date(`${from}T00:00:00Z`).getTime();
  const end = new Date(`${to}T00:00:00Z`).getTime();
  if (!Number.isFinite(start) || !Number.isFinite(end)) return "Khoảng ngày không hợp lệ.";
  if ((end - start) / 86_400_000 > 366) return "Khoảng ngày không được vượt quá 366 ngày.";
  return null;
}

export function formatNumber(value: number | null | undefined): string {
  return value == null || !Number.isFinite(value)
    ? "—"
    : new Intl.NumberFormat("vi-VN").format(value);
}

export function formatPercent(value: number | null | undefined): string {
  return value == null || !Number.isFinite(value) ? "Chưa đủ dữ liệu" : `${value.toFixed(1)}%`;
}

export function formatVnd(value: number | null | undefined): string {
  return value == null || !Number.isFinite(value)
    ? "—"
    : `${new Intl.NumberFormat("vi-VN").format(value)} ₫`;
}

export function escapeHtml(value: string): string {
  return value.replace(
    /[&<>'"]/g,
    (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", "'": "&#39;", '"': "&quot;" })[char] ?? char,
  );
}

export function correlationStrengthLabel(strength: string): string {
  switch (strength.toUpperCase()) {
    case "STRONG":
      return "Mạnh";
    case "MODERATE":
      return "Trung bình";
    case "WEAK":
      return "Yếu";
    default:
      return "Không đáng kể";
  }
}

export function correlationText(value: { r: number; strength: string } | null): string {
  if (!value) return "Chưa đủ cặp dữ liệu để tính tương quan.";
  const direction = value.r < 0 ? "nghịch chiều" : "thuận chiều";
  return `Tương quan ${direction}, r = ${value.r.toFixed(2)} (${correlationStrengthLabel(value.strength)}).`;
}

const CLUSTER_METRIC_LABELS: Record<string, string> = {
  iqc_runs: "Lượt IQC hợp lệ",
  iqc_passed: "Lượt IQC đạt",
  open_violations: "Vi phạm IQC đang mở",
  open_eqa_rounds: "Đợt EQA đang mở",
  valid_eqa_rounds: "Đợt EQA hợp lệ",
  passed_eqa_rounds: "Đợt EQA đạt",
  active_equipment: "Thiết bị hoạt động",
  unavailable_equipment: "Thiết bị hỏng / bảo trì",
  overdue_calibration: "Quá hạn hiệu chuẩn",
  expiring_lots: "Lô cận hạn (≤ 30 ngày)",
  expired_lots: "Lô đã hết hạn",
  inventory_value_vnd: "Giá trị tồn kho",
  validation_open: "Hồ sơ XNGTSD đang mở",
  validation_locked: "Hồ sơ XNGTSD đã khóa",
  capa_open: "Phiếu CAPA đang mở",
  capa_overdue: "Phiếu CAPA quá hạn",
  alerts_open: "Cảnh báo đang mở",
  alerts_unacknowledged: "Cảnh báo chưa xác nhận",
  practice_completions: "Lượt tự luyện CME",
  document_acknowledgements: "Lượt ký nhận tài liệu",
};

export function clusterMetricLabel(key: string): string {
  return CLUSTER_METRIC_LABELS[key] ?? key.replaceAll("_", " ");
}

export function flattenClusterMetrics(cluster: Record<string, unknown>): Array<{ key: string; label: string; display: string }> {
  const rows: Array<{ key: string; label: string; display: string }> = [];
  const pushEntry = (key: string, val: unknown) => {
    const label = clusterMetricLabel(key);
    if (key === "inventory_value_vnd") {
      rows.push({ key, label, display: typeof val === "number" ? formatVnd(val) : "—" });
      return;
    }
    if (typeof val === "number") {
      rows.push({ key, label, display: formatNumber(val) });
      return;
    }
    rows.push({ key, label, display: val == null ? "—" : String(val) });
  };
  for (const [key, value] of Object.entries(cluster)) {
    if (key === "id" || key === "label" || key === "modules") continue;
    if (key === "metrics" && value && typeof value === "object" && !Array.isArray(value)) {
      for (const [subKey, subVal] of Object.entries(value as Record<string, unknown>)) {
        pushEntry(subKey, subVal);
      }
      continue;
    }
    pushEntry(key, value);
  }
  return rows;
}
