import { ApiError } from "@/lib/api";
import type {
  DossierStatus,
  DossierTargetType,
  ProtocolResultEnvelope,
  VerdictCode,
} from "./types";

export function formatValidationError(error: unknown): string {
  if (error instanceof ApiError) {
    return error.detail || error.message;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Không thể hoàn tất thao tác. Vui lòng thử lại.";
}

export function fmtNum(value: unknown, digits = 3): string {
  if (typeof value !== "number" || !Number.isFinite(value)) return "—";
  return Number(value.toFixed(digits)).toString();
}

export function fmtPct(value: unknown, digits = 2): string {
  if (typeof value !== "number" || !Number.isFinite(value)) return "—";
  return `${Number(value.toFixed(digits))}%`;
}

export function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

export function extractResultEnvelope(
  payload: Record<string, unknown> | null | undefined,
): ProtocolResultEnvelope | null {
  if (!payload || Object.keys(payload).length === 0) return null;
  const metrics = isRecord(payload.metrics) ? payload.metrics : {};
  const warnings = Array.isArray(payload.warnings)
    ? payload.warnings.filter((w): w is string => typeof w === "string")
    : [];
  const verdict =
    typeof payload.verdict === "string" ? (payload.verdict as VerdictCode) : undefined;
  return {
    protocol_code:
      typeof payload.protocol_code === "string" ? payload.protocol_code : undefined,
    protocol_version:
      typeof payload.protocol_version === "string" ? payload.protocol_version : undefined,
    engine_version:
      typeof payload.engine_version === "string" ? payload.engine_version : undefined,
    verdict,
    warnings,
    metrics,
  };
}

export function verdictBadgeMeta(verdict: VerdictCode | null | undefined): {
  label: string;
  className: string;
} {
  switch (verdict) {
    case "PASS":
      return {
        label: "Đạt",
        className: "border-emerald-200 bg-emerald-50 text-emerald-800",
      };
    case "FAIL":
      return {
        label: "Không đạt",
        className: "border-red-200 bg-red-50 text-red-800",
      };
    case "CONDITIONAL":
      return {
        label: "Có điều kiện",
        className: "border-amber-200 bg-amber-50 text-amber-900",
      };
    case "PENDING":
      return {
        label: "Chờ tính",
        className: "border-slate-200 bg-slate-100 text-slate-700",
      };
    default:
      return {
        label: "Chưa lập",
        className: "border-slate-200 bg-background text-muted-foreground",
      };
  }
}

export function dossierStatusMeta(status: DossierStatus): {
  label: string;
  className: string;
} {
  switch (status) {
    case "DRAFT":
      return {
        label: "Đang soạn",
        className: "border-slate-200 bg-slate-100 text-slate-800",
      };
    case "REVIEW":
      return {
        label: "Chờ soát xét",
        className: "border-amber-200 bg-amber-50 text-amber-900",
      };
    case "APPROVED":
      return {
        label: "Đã phê duyệt",
        className: "border-emerald-200 bg-emerald-50 text-emerald-800",
      };
    case "REJECTED":
      return {
        label: "Từ chối",
        className: "border-red-200 bg-red-50 text-red-800",
      };
    case "LOCKED":
      return {
        label: "Đã khóa SHA-256",
        className: "border-purple-200 bg-purple-50 text-purple-800",
      };
  }
}

export function targetTypeLabel(type: DossierTargetType | string): string {
  switch (type) {
    case "METHOD":
      return "Phương pháp XN";
    case "REAGENT_LOT":
      return "Lô Hóa chất / Sinh phẩm";
    case "CONSUMABLE":
      return "Vật tư tiêu hao";
    default:
      return type;
  }
}

export function lotQcStatusMeta(status: string | null | undefined): {
  label: string;
  className: string;
} {
  switch (status) {
    case "ACCEPTED":
      return {
        label: "Lô Kho: Đã nghiệm thu",
        className: "border-emerald-200 bg-emerald-50 text-emerald-800",
      };
    case "QUARANTINED":
      return {
        label: "Lô Kho: Đang cách ly",
        className: "border-red-200 bg-red-50 text-red-800",
      };
    case "PENDING_ACCEPTANCE":
      return {
        label: "Lô Kho: Chờ nghiệm thu",
        className: "border-amber-200 bg-amber-50 text-amber-900",
      };
    default:
      return {
        label: status ? `Lô Kho: ${status}` : "Lô Kho",
        className: "border-slate-200 bg-slate-100 text-slate-700",
      };
  }
}

const WARNING_LABELS: Record<string, string> = {
  GRUBBS_OUTLIER_FLAGGED:
    "Phát hiện điểm nghi ngờ ngoại lai theo Grubbs 2 phía — cần xem xét nguyên nhân, không tự ý xóa dữ liệu gốc.",
  UNBALANCED_DESIGN_DF:
    "Thiết kế mất cân bằng số lần lặp giữa các ngày; đã áp dụng công thức n0 và Satterthwaite.",
  NO_IQC_DATA:
    "Chưa có điểm Nội kiểm IQC đạt điều kiện trong khoảng thời gian đã chọn.",
  SHORT_TERM_DATA_ONLY:
    "Chuỗi IQC có dưới 30 điểm — ước tính u_Rw chỉ phản ánh biến thiên ngắn hạn.",
  U_RW_UNAVAILABLE:
    "Không thể gộp u_Rw từ các lô IQC hiện có (cần ít nhất 1 lô có >= 2 điểm và độ lệch > 0).",
  IQC_DATA_TRUNCATED: "Dữ liệu IQC vượt ngưỡng tối đa 50.000 dòng, đã cắt theo giới hạn.",
  NO_EQA_DATA:
    "Chưa có kết quả Ngoại kiểm EQA ở trạng thái Đánh giá/Đã khóa trong khoảng thời gian chọn.",
  EQA_DATA_TRUNCATED: "Dữ liệu EQA vượt ngưỡng tối đa 50.000 dòng.",
  EQA_UNASSIGNED_EQUIPMENT_INCLUDED:
    "Bao gồm kết quả EQA chưa gán riêng máy phân tích trong phạm vi chỉ tiêu.",
  CAL_UNCERTAINTY_UNAVAILABLE:
    "Chưa nhập u_cal / U_cal từ chứng chỉ hiệu chuẩn (tạm tính u_cal = 0).",
  R_ZERO_SKIP_DIXON: "Khoảng biến thiên bằng 0 nên bỏ qua kiểm định Dixon-Reed.",
  LOW_N_EP09_LT_40: "Số cặp mẫu nhỏ hơn 40 theo khuyến nghị đầy đủ của CLSI EP09c.",
  UNDEFINED_KAPPA_ZERO_VARIANCE:
    "Không xác định được Cohen's Kappa do mẫu số đồng thuận kỳ vọng bằng 0.",
  EQUIVOCAL_SAMPLES_REPORTED_SEPARATELY:
    "Có mẫu vùng xám/nghi ngờ được báo cáo tách biệt khỏi ma trận 2×2.",
  CUMULATIVE_DRIFT_BASELINE_RESET:
    "Chưa có lịch sử độ trôi các lô trước — lấy lô hiện tại làm mốc theo dõi tích lũy.",
  UNDERPOWERED_LOT_CHECK:
    "Số mẫu đo song song hiện tại nhỏ hơn cỡ mẫu thiết kế (designed_n).",
  CUMULATIVE_DRIFT_REACHED_CD:
    "Độ trôi tích lũy đa lô đã chạm/vượt ngưỡng Sai khác tới hạn (CD).",
  WIDE_CI_TO_RI_RATIO:
    "Tỷ lệ độ rộng khoảng tin cậy 90% CI trên khoảng tham chiếu vượt 0.2 — cân nhắc tăng cỡ mẫu.",
  EP17_ESTABLISH_N_LT_60:
    "Cỡ mẫu thiết lập LoB/LoD nhỏ hơn 60 theo khuyến nghị đầy đủ của CLSI EP17-A2.",
  NON_MONOTONIC_LOQ_PROFILE:
    "Hồ sơ sai số theo mức nồng độ LoQ không đơn điệu — cần rà soát lại các mức đo thấp.",
  LOQ_RAISED_TO_LOD:
    "Giới hạn định lượng LoQ ước tính thấp hơn LoD nên đã được nâng tối thiểu bằng LoD.",
  INTERFERENCE_CI_CROSSES_LIMIT:
    "Khoảng tin cậy của chênh lệch gây nhiễu đi qua giới hạn cho phép, cần xem xét kết quả thận trọng.",
  WILSON_CI_LOWER_BELOW_THRESHOLD:
    "Cận dưới khoảng tin cậy Wilson thấp hơn ngưỡng chấp nhận đã đặt.",
  INVALID_PCR_SLOPE:
    "Độ dốc đường chuẩn PCR nằm ngoài khoảng hiệu suất chấp nhận.",
  LOD_TOTAL_UNDER_20:
    "Số phép thử tại LoD dưới 20, cần cân nhắc tăng cỡ mẫu.",
  PERFECT_SEPARATION_DEGENERATE_SE:
    "Phân tách hoàn hảo làm sai số chuẩn AUC suy biến.",
  SAMPLE_SIZE_UNDER_120:
    "Cỡ mẫu dưới 120, kết luận độ đúng EP21 cần được xem xét theo kế hoạch nghiên cứu.",
  SAMPLE_SIZE_UNDER_40:
    "Cỡ mẫu tương đương ống dưới 40 cặp, cần diễn giải kết quả thận trọng theo thiết kế nghiên cứu.",
  EXTENDED_SERIES_M100_5PCT_RULE:
    "Chuỗi QC M100 dài hơn 30 phép đo, áp dụng quy tắc cho phép tối đa 5% kết quả ngoài dải.",
  STERILITY_FAILED:
    "Phát hiện khuẩn lạc trong phép thử vô khuẩn, lô môi trường không đạt và cần cách ly.",
};

export function translateWarning(code: string): string {
  const direct = WARNING_LABELS[code];
  if (direct) return direct;
  const levelLimit = code.match(/^LEVEL_(\d+)_EXCEEDS_REJECTION_LIMIT$/);
  if (levelLimit) return `Mức ${levelLimit[1]} vượt giới hạn bác bỏ, cần cách ly lô và điều tra nguyên nhân.`;
  const biasExceeded = code.match(/^ALLOWABLE_BIAS_EXCEEDED_(.+)$/);
  if (biasExceeded) {
    const component: Record<string, string> = {
      bias_low: "bias mức thấp",
      bias_mid: "bias mức trung bình",
      bias_high: "bias mức cao",
      nonlinearity: "độ phi tuyến",
      carryover: "nhiễm chéo",
      drift: "độ trôi",
    };
    const key = biasExceeded[1];
    const label = Object.hasOwn(component, key) ? component[key] : key;
    return `${label} vượt giới hạn bias cho phép.`;
  }
  const colonIdx = code.indexOf(": ");
  if (colonIdx > 0) {
    const prefix = code.slice(0, colonIdx);
    const suffix = code.slice(colonIdx + 2);
    const translated = WARNING_LABELS[suffix];
    if (translated) return `${prefix}: ${translated}`;
  }
  return code;
}

export function parseNumberToken(raw: string): number | null {
  const cleaned = raw.trim().replace(",", ".");
  if (!cleaned) return null;
  const parsed = Number(cleaned);
  return Number.isFinite(parsed) ? parsed : null;
}

export function parseTsvNumbers(text: string): number[] {
  const tokens = /[\r\n\t;]/.test(text)
    ? text.split(/[\r\n\t;\s]+/)
    : text.split(/[,\s]+/);
  return tokens
    .map(parseNumberToken)
    .filter((v): v is number => v !== null);
}

export function parseTsvMatrix(text: string): number[][] {
  return text
    .split(/\r?\n/)
    .map((line) => {
      const trimmed = line.trim();
      if (!trimmed) return [];
      const tokens = /[\t;]/.test(trimmed)
        ? trimmed.split(/[\t;]+/)
        : trimmed.split(/[,\s]+/);
      return tokens
        .map(parseNumberToken)
        .filter((v): v is number => v !== null);
    })
    .filter((row) => row.length > 0);
}

export function parseTsvPairs(text: string): Array<[number, number]> {
  const rows = parseTsvMatrix(text);
  return rows
    .filter((row) => row.length >= 2)
    .map((row) => [row[0], row[1]]);
}
