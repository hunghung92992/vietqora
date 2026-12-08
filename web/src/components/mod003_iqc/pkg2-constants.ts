import * as React from "react";

import { ApiError } from "@/lib/api";
import type {
  AliquotBatchStatus,
  AliquotSampleRole,
  AliquotSourceType,
  AliquotTubeControlType,
  AliquotTubeStatus,
  HardLockEventType,
  HardLockLastUnlockMode,
  HardLockTrigger,
  IqcComplianceStatus,
  IqcScheduleFrequency,
  MonthLockStatus,
  QualApprovalStatus,
  QualConclusion,
  QualControlLineC,
  QualControlType,
  QualTestLineT,
  SigmaTier,
  SnapshotApprovalStatus,
  YoudenDominantError,
} from "@/lib/types";
import { vietnamTodayIso } from "@/components/mod003_iqc/constants";

export type ClinicalBadgeVariant =
  | "default"
  | "secondary"
  | "destructive"
  | "success"
  | "warning"
  | "super"
  | "outline";

export const IQC_DEPARTMENT_OPTIONS: readonly { value: string; label: string }[] = [
  { value: "BIOCHEMISTRY", label: "Sinh hóa" },
  { value: "HEMATOLOGY", label: "Huyết học" },
  { value: "IMMUNOLOGY", label: "Miễn dịch" },
  { value: "COAGULATION", label: "Đông máu" },
  { value: "URINALYSIS", label: "Nước tiểu" },
  { value: "MICROBIOLOGY", label: "Vi sinh" },
  { value: "MOLECULAR", label: "Sinh học phân tử" },
  { value: "GENERAL", label: "Tổng hợp" },
  { value: "OTHER", label: "Khác" },
];

export const IQC_DEPARTMENT_LABELS: Record<string, string> = Object.fromEntries(
  IQC_DEPARTMENT_OPTIONS.map((d) => [d.value, d.label]),
);

export function formatDepartmentLabel(code: string | null | undefined): string {
  if (!code) return "—";
  return IQC_DEPARTMENT_LABELS[code] ?? code;
}

export function currentVietnamPeriodYm(): string {
  return vietnamTodayIso().slice(0, 7);
}

/** Hook đồng bộ ngày hiện tại theo múi giờ Việt Nam (cập nhật 30s & khi chuyển tab, tránh kẹt qua 00:00). */
export function useVietnamToday(): string {
  const [todayVn, setTodayVn] = React.useState<string>(() => vietnamTodayIso());

  React.useEffect(() => {
    const sync = () => {
      const next = vietnamTodayIso();
      setTodayVn((prev) => (prev === next ? prev : next));
    };
    const timer = window.setInterval(sync, 30_000);
    const onVisibility = () => {
      if (document.visibilityState === "visible") sync();
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);

  return todayVn;
}

/** Định dạng số hữu hạn an toàn, tuyệt đối không trả về NaN hoặc Infinity. */
export function formatFiniteNumber(
  value: number | null | undefined,
  decimals = 2,
  suffix = "",
): string {
  if (typeof value !== "number" || !Number.isFinite(value)) return "—";
  return `${value.toFixed(decimals)}${suffix}`;
}

export function formatSignedFiniteNumber(
  value: number | null | undefined,
  decimals = 2,
  suffix = "",
): string {
  if (typeof value !== "number" || !Number.isFinite(value)) return "—";
  const sign = value > 0 ? "+" : "";
  return `${sign}${value.toFixed(decimals)}${suffix}`;
}

export function shortHash(hash: string | null | undefined): string {
  if (!hash) return "—";
  if (hash.length <= 16) return hash;
  return `${hash.slice(0, 8)}…${hash.slice(-8)}`;
}

export function shortUuid(id: string | null | undefined): string {
  if (!id) return "—";
  return id.slice(0, 8);
}

export function extractApiErrorMessage(err: unknown, fallback: string): string {
  if (err instanceof ApiError) {
    return err.detail || err.message || fallback;
  }
  if (err instanceof Error && err.message.trim().length > 0) {
    return err.message;
  }
  return fallback;
}

export async function copyTextToClipboard(text: string): Promise<boolean> {
  if (!text) return false;
  try {
    if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fallback below
  }
  try {
    const textarea = document.createElement("textarea");
    textarea.value = text;
    textarea.setAttribute("readonly", "");
    textarea.style.position = "fixed";
    textarea.style.opacity = "0";
    document.body.appendChild(textarea);
    textarea.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(textarea);
    return ok;
  } catch {
    return false;
  }
}

export const SIGMA_TIER_META: Record<
  SigmaTier,
  { label: string; shortLabel: string; variant: ClinicalBadgeVariant; color: string }
> = {
  WORLD_CLASS: {
    label: "World-class (≥ 6σ)",
    shortLabel: "World-class",
    variant: "success",
    color: "#16A34A",
  },
  EXCELLENT: {
    label: "Xuất sắc (5–6σ)",
    shortLabel: "Xuất sắc",
    variant: "success",
    color: "#0D9488",
  },
  GOOD: {
    label: "Tốt (4–5σ)",
    shortLabel: "Tốt",
    variant: "default",
    color: "#0F4C81",
  },
  MARGINAL: {
    label: "Cận biên (3–4σ)",
    shortLabel: "Cận biên",
    variant: "warning",
    color: "#D97706",
  },
  UNACCEPTABLE: {
    label: "Không chấp nhận (< 3σ)",
    shortLabel: "Không đạt",
    variant: "destructive",
    color: "#DC2626",
  },
};

export const SIGMA_REASON_FALLBACK_LABELS: Record<string, string> = {
  NON_QUANTITATIVE: "Chỉ áp dụng cho xét nghiệm định lượng",
  INSUFFICIENT_DATA_N_LT_2: "Chưa đủ dữ liệu (n < 2 điểm hợp lệ)",
  MISSING_TARGET_VALUE: "Chưa khai báo giá trị đích (Target Mean)",
  ZERO_TARGET_VALUE: "Target Mean = 0 (không thể tính Bias%)",
  ZERO_OBSERVED_MEAN: "Trung bình quan sát = 0 (không thể tính CV%)",
  ZERO_CV: "CV% = 0 (các điểm đo trùng nhau)",
  MISSING_TEA: "Chưa khai báo TEa% cho xét nghiệm",
  NON_FINITE_RESULT: "Kết quả vượt giới hạn hữu hạn",
  CALCULATION_ERROR: "Không thể tính Sigma từ bộ dữ liệu hiện tại",
};

export const YOUDEN_ERROR_META: Record<
  YoudenDominantError,
  { label: string; description: string; variant: ClinicalBadgeVariant }
> = {
  NONE: {
    label: "Ổn định",
    description: "Các cặp điểm nằm trong giới hạn ±2SD, chưa có dấu hiệu sai số nổi trội.",
    variant: "success",
  },
  SYSTEMATIC: {
    label: "Sai số hệ thống",
    description: "Điểm lệch cùng chiều dọc đường chéo 45° — kiểm tra hiệu chuẩn, thuốc thử hoặc nhiệt độ.",
    variant: "destructive",
  },
  RANDOM: {
    label: "Sai số ngẫu nhiên",
    description: "Điểm phân tán xa đường chéo 45° — kiểm tra bọt khí, kim hút hoặc thao tác hoàn nguyên QC.",
    variant: "warning",
  },
  MIXED: {
    label: "Sai số hỗn hợp",
    description: "Xuất hiện đồng thời lệch hệ thống và phân tán ngẫu nhiên — cần rà soát máy & lô QC.",
    variant: "destructive",
  },
};

export const MONTH_LOCK_STATUS_META: Record<
  MonthLockStatus,
  { label: string; variant: ClinicalBadgeVariant }
> = {
  OPEN: { label: "Đang mở", variant: "secondary" },
  LOCKED: { label: "Đã chốt sổ SHA-256", variant: "super" },
  REOPENED: { label: "Đã mở lại kỳ", variant: "warning" },
};

export const SNAPSHOT_STATUS_META: Record<
  SnapshotApprovalStatus,
  { label: string; variant: ClinicalBadgeVariant }
> = {
  OPEN: { label: "Chưa rà soát", variant: "secondary" },
  QA_CHECKED: { label: "QA đã rà soát", variant: "default" },
  LOCKED: { label: "Đã chốt sổ", variant: "super" },
};

export const SCHEDULE_FREQUENCY_LABELS: Record<IqcScheduleFrequency, string> = {
  PER_SHIFT: "Theo ca",
  DAILY: "Hằng ngày",
  WEEKLY: "Hằng tuần",
  CUSTOM: "Tùy chỉnh",
};

export const WEEKDAY_OPTIONS: readonly { value: number; short: string; label: string }[] = [
  { value: 1, short: "T2", label: "Thứ 2" },
  { value: 2, short: "T3", label: "Thứ 3" },
  { value: 3, short: "T4", label: "Thứ 4" },
  { value: 4, short: "T5", label: "Thứ 5" },
  { value: 5, short: "T6", label: "Thứ 6" },
  { value: 6, short: "T7", label: "Thứ 7" },
  { value: 7, short: "CN", label: "Chủ nhật" },
];

export const COMPLIANCE_STATUS_META: Record<
  IqcComplianceStatus,
  { label: string; variant: ClinicalBadgeVariant }
> = {
  PASS: { label: "Đạt", variant: "success" },
  WARNING: { label: "Cảnh báo", variant: "warning" },
  REJECT: { label: "Từ chối", variant: "destructive" },
  OVERDUE: { label: "Quá hạn", variant: "destructive" },
  PENDING: { label: "Chờ chạy", variant: "secondary" },
};

export const HARD_LOCK_TRIGGER_META: Record<
  HardLockTrigger,
  { label: string; variant: ClinicalBadgeVariant }
> = {
  REJECT: { label: "Vi phạm REJECT", variant: "destructive" },
  OVERDUE: { label: "Quá hạn lịch", variant: "warning" },
  MANUAL: { label: "Khóa thủ công", variant: "super" },
};

export const HARD_LOCK_UNLOCK_MODE_LABELS: Record<HardLockLastUnlockMode, string> = {
  PASS_RERUN: "Chạy lại đạt (PASS)",
  CAPA_LINKED: "Liên kết SKPH",
  EMERGENCY: "Gỡ khẩn cấp",
};

export const HARD_LOCK_EVENT_META: Record<
  HardLockEventType,
  { label: string; variant: ClinicalBadgeVariant }
> = {
  LOCKED_AUTO_REJECT: { label: "Tự động khóa (REJECT)", variant: "destructive" },
  LOCKED_AUTO_OVERDUE: { label: "Tự động khóa (Quá hạn)", variant: "warning" },
  LOCKED_MANUAL: { label: "Khóa thủ công", variant: "super" },
  UNLOCKED_PASS_RERUN: { label: "Gỡ khóa (Chạy lại PASS)", variant: "success" },
  UNLOCKED_CAPA: { label: "Gỡ khóa (Liên kết SKPH)", variant: "default" },
  UNLOCKED_EMERGENCY: { label: "Gỡ khóa khẩn cấp", variant: "destructive" },
};

export const ALIQUOT_SOURCE_LABELS: Record<AliquotSourceType, string> = {
  EQA_SAMPLE: "Mẫu ngoại kiểm (EQA)",
  REFERENCE_MATERIAL: "Vật liệu chuẩn",
  IN_HOUSE_POOL: "Mẫu gộp nội bộ (Pool)",
};

export const ALIQUOT_BATCH_STATUS_META: Record<
  AliquotBatchStatus,
  { label: string; variant: ClinicalBadgeVariant }
> = {
  ACTIVE: { label: "Đang sử dụng", variant: "success" },
  COMPLETED: { label: "Hoàn thành", variant: "secondary" },
  ARCHIVED: { label: "Đã lưu trữ", variant: "outline" },
};

export const ALIQUOT_SAMPLE_ROLE_LABELS: Record<AliquotSampleRole, string> = {
  POSITIVE: "Chứng Dương",
  NEGATIVE: "Chứng Âm",
  MIXED: "Hỗn hợp (Dương & Âm)",
};

export const ALIQUOT_CONTROL_TYPE_META: Record<
  AliquotTubeControlType,
  { label: string; prefix: string; variant: ClinicalBadgeVariant }
> = {
  POSITIVE: { label: "Chứng Dương (D)", prefix: "D", variant: "destructive" },
  NEGATIVE: { label: "Chứng Âm (A)", prefix: "A", variant: "default" },
};

export const ALIQUOT_TUBE_STATUS_META: Record<
  AliquotTubeStatus,
  { label: string; variant: ClinicalBadgeVariant }
> = {
  AVAILABLE: { label: "Sẵn dùng", variant: "success" },
  USED: { label: "Đã dùng", variant: "super" },
  DISCARDED: { label: "Đã hủy", variant: "secondary" },
  EXPIRED: { label: "Hết hạn", variant: "destructive" },
};

export const QUAL_CONTROL_TYPE_LABELS: Record<QualControlType, string> = {
  NEGATIVE: "Chứng Âm",
  POSITIVE: "Chứng Dương",
  INTERNAL_CONTROL: "Nội chứng",
  OTHER: "Đối chứng khác",
};

export const QUAL_LINE_C_LABELS: Record<QualControlLineC, string> = {
  PRESENT: "Có vạch C (Hợp lệ)",
  ABSENT: "Không có vạch C",
  INVALID: "Vạch C không hợp lệ",
  NA: "Không áp dụng (N/A)",
};

export const QUAL_LINE_T_LABELS: Record<QualTestLineT, string> = {
  NEGATIVE: "Âm tính (-)",
  POSITIVE: "Dương tính (+)",
  WEAK_POSITIVE: "Dương tính yếu (+/−)",
  INVALID: "Không hợp lệ",
  NA: "Không áp dụng (N/A)",
};

export const QUAL_CONCLUSION_META: Record<
  QualConclusion,
  { label: string; variant: ClinicalBadgeVariant }
> = {
  PASS: { label: "Đạt (PASS)", variant: "success" },
  FAIL: { label: "Không đạt (FAIL)", variant: "destructive" },
};

export const QUAL_APPROVAL_META: Record<
  QualApprovalStatus,
  { label: string; variant: ClinicalBadgeVariant }
> = {
  DRAFT: { label: "Nháp (Chờ duyệt)", variant: "warning" },
  APPROVED: { label: "Đã ký duyệt", variant: "super" },
};

/** Kiểm tra ràng buộc an toàn lâm sàng Vạch C/T: C vắng mặt/lỗi hoặc T lỗi buộc FAIL. */
export function isQualReadingForcedFail(
  controlLineC: QualControlLineC,
  testLineT: QualTestLineT,
): boolean {
  return (
    controlLineC === "ABSENT" ||
    controlLineC === "INVALID" ||
    testLineT === "INVALID"
  );
}
