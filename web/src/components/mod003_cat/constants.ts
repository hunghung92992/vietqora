import type {
  ControlLimitSource,
  ExpiryStatus,
  QcLevelCode,
  TeaSource,
  TestDataType,
  WestgardRuleCode,
} from "@/lib/types";

export const DEPARTMENT_OPTIONS: { value: string; label: string }[] = [
  { value: "BIOCHEMISTRY", label: "Sinh hóa" },
  { value: "HEMATOLOGY", label: "Huyết học" },
  { value: "IMMUNOLOGY", label: "Miễn dịch" },
  { value: "COAGULATION", label: "Đông máu" },
  { value: "URINALYSIS", label: "Nước tiểu" },
  { value: "MICROBIOLOGY", label: "Vi sinh" },
  { value: "MOLECULAR", label: "Sinh học phân tử" },
  { value: "OTHER", label: "Khác" },
];

export const DEPARTMENT_LABELS: Record<string, string> = Object.fromEntries(
  DEPARTMENT_OPTIONS.map((d) => [d.value, d.label]),
);

export const TEST_DATA_TYPE_META: Record<
  TestDataType,
  { label: string; shortLabel: string; variant: "default" | "warning" | "super" }
> = {
  QUANT: { label: "Định lượng", shortLabel: "Định lượng", variant: "default" },
  SEMI_QUANT: {
    label: "Bán định lượng",
    shortLabel: "Bán ĐL",
    variant: "warning",
  },
  QUAL: { label: "Định tính", shortLabel: "Định tính", variant: "super" },
};

export const TEA_SOURCE_OPTIONS: { value: TeaSource; label: string }[] = [
  { value: "CLIA", label: "CLIA" },
  { value: "RICOS", label: "Ricos" },
  { value: "BV", label: "Biến thiên sinh học (BV)" },
  { value: "LAB", label: "Nội bộ Lab" },
  { value: "OTHER", label: "Nguồn khác" },
];

export const TEA_SOURCE_LABELS: Record<TeaSource, string> = Object.fromEntries(
  TEA_SOURCE_OPTIONS.map((t) => [t.value, t.label]),
) as Record<TeaSource, string>;

export const QC_LEVEL_LABELS: Record<QcLevelCode, string> = {
  L1: "Mức 1 (L1)",
  L2: "Mức 2 (L2)",
  L3: "Mức 3 (L3)",
};

export const EXPIRY_STATUS_META: Record<
  ExpiryStatus,
  { label: string; variant: "success" | "warning" | "destructive" }
> = {
  OK: { label: "Còn hạn", variant: "success" },
  EXPIRING_SOON: { label: "Cận HSD", variant: "warning" },
  EXPIRED: { label: "Hết hạn", variant: "destructive" },
};

export const CONTROL_LIMIT_SOURCE_LABELS: Record<ControlLimitSource, string> = {
  LAB_ESTABLISHED: "Lab tự thiết lập",
  MANUFACTURER: "Theo nhà sản xuất (Insert)",
  PEER_GROUP: "Nhóm đồng đẳng (Peer Group)",
  CLONE_EP26A: "Dự thảo chuyển lô (EP26-A)",
  CLSI_C24_SUGGESTED: "Gợi ý CLSI C24 (≥20 điểm)",
};

export interface WestgardRuleMeta {
  code: WestgardRuleCode;
  label: string;
  severity: "WARNING" | "REJECTION";
  description: string;
}

export const WESTGARD_RULES_META: WestgardRuleMeta[] = [
  {
    code: "1_2s",
    label: "1-2s",
    severity: "WARNING",
    description: "Cảnh báo: 1 điểm vượt ±2SD (kích hoạt kiểm tra đa quy tắc).",
  },
  {
    code: "1_3s",
    label: "1-3s",
    severity: "REJECTION",
    description: "Từ chối: 1 điểm vượt ±3SD (sai số ngẫu nhiên lớn).",
  },
  {
    code: "2_2s",
    label: "2-2s",
    severity: "REJECTION",
    description: "Từ chối: 2 điểm liên tiếp cùng vượt +2SD hoặc cùng dưới -2SD.",
  },
  {
    code: "R_4s",
    label: "R-4s",
    severity: "REJECTION",
    description: "Từ chối: Hiệu giữa 2 điểm trong cùng lần chạy vượt 4SD.",
  },
  {
    code: "2of3_2s",
    label: "2of3-2s",
    severity: "REJECTION",
    description: "Từ chối: 2 trong 3 điểm liên tiếp vượt ±2SD cùng phía.",
  },
  {
    code: "3_1s",
    label: "3-1s",
    severity: "REJECTION",
    description: "Từ chối: 3 điểm liên tiếp vượt ±1SD cùng phía.",
  },
  {
    code: "4_1s",
    label: "4-1s",
    severity: "REJECTION",
    description: "Từ chối: 4 điểm liên tiếp vượt ±1SD cùng phía.",
  },
  {
    code: "6_x",
    label: "6-x",
    severity: "REJECTION",
    description: "Từ chối: 6 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  {
    code: "8_x",
    label: "8-x",
    severity: "REJECTION",
    description: "Từ chối: 8 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  {
    code: "9_x",
    label: "9-x",
    severity: "REJECTION",
    description: "Từ chối: 9 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  {
    code: "10_x",
    label: "10-x",
    severity: "REJECTION",
    description: "Từ chối: 10 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  {
    code: "12_x",
    label: "12-x",
    severity: "REJECTION",
    description: "Từ chối: 12 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  {
    code: "7T",
    label: "7T",
    severity: "REJECTION",
    description: "Xu hướng: 7 điểm liên tiếp tăng dần hoặc giảm dần đều.",
  },
];

export function formatDateVn(iso: string | null | undefined): string {
  if (!iso) return "—";
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (m) return `${m[3]}/${m[2]}/${m[1]}`;
  return iso;
}

export function formatDateTimeVn(iso: string | null | undefined): string {
  if (!iso) return "—";
  try {
    return new Intl.DateTimeFormat("vi-VN", {
      dateStyle: "short",
      timeStyle: "short",
    }).format(new Date(iso));
  } catch {
    return iso;
  }
}

export function formatNum(
  val: number | null | undefined,
  decimals = 2,
): string {
  if (val === null || val === undefined || !Number.isFinite(val)) return "—";
  const safeDecimals = Math.min(6, Math.max(0, Math.trunc(decimals)));
  return val.toFixed(safeDecimals);
}

export interface ParsedTrialValues {
  values: number[];
  invalidTokens: string[];
}

/**
 * Tách danh sách số thực từ chuỗi nhập tay (ngăn cách bằng khoảng trắng, xuống dòng, dấu chấm phẩy hoặc dấu phẩy).
 * - Nếu chuỗi không chứa dấu chấm nhưng có phân tách rõ ràng theo dòng/chấm phẩy/tab, hỗ trợ dấu phẩy thập phân kiểu Việt (VD: `5,50`).
 * - Ghi nhận rõ mọi token lỗi (`invalidTokens`) để cảnh báo người dùng thay vì âm thầm bỏ qua.
 */
export function parseTrialValuesDetailed(raw: string): ParsedTrialValues {
  const trimmed = raw.trim();
  if (!trimmed) return { values: [], invalidTokens: [] };

  const hasDot = trimmed.includes(".");
  const primaryChunks = trimmed.split(/[\n;\t\s]+/).filter(Boolean);

  const tokens: string[] = [];
  for (const chunk of primaryChunks) {
    if (chunk.includes(",")) {
      const subParts = chunk.split(",").filter((s) => s.length > 0);
      // Nếu có dấu chấm ở đâu đó hoặc có >1 dấu phẩy hoặc phần sau dấu phẩy không phải số thập phân đơn
      // (ví dụ "100,102" khi không có khoảng trắng nhưng độ dài phần sau >= 3 và có nhiều token nguyên)
      const looksLikeSingleVnDecimal =
        !hasDot &&
        subParts.length === 2 &&
        /^-?\d+$/.test(subParts[0]) &&
        /^\d{1,2}$/.test(subParts[1]);
      if (looksLikeSingleVnDecimal) {
        tokens.push(`${subParts[0]}.${subParts[1]}`);
      } else {
        tokens.push(...subParts);
      }
    } else {
      tokens.push(chunk);
    }
  }

  const values: number[] = [];
  const invalidTokens: string[] = [];
  for (const tok of tokens) {
    const n = Number(tok);
    if (Number.isFinite(n) && Math.abs(n) <= 1e12) {
      values.push(n);
    } else {
      invalidTokens.push(tok);
    }
  }
  return { values, invalidTokens };
}

export function parseTrialValues(raw: string): number[] {
  return parseTrialValuesDetailed(raw).values;
}
