import type {
  IqcChartPointDto,
  IqcChartViolationDto,
  IqcOperationalChainDto,
  IqcRunStatus,
  IqcViolationScope,
} from "@/lib/types";

export const VIETNAM_TZ = "Asia/Ho_Chi_Minh";

export interface IqcRuleDisplayMeta {
  code: string;
  label: string;
  severity: "WARNING" | "REJECT";
  shortDesc: string;
}

export const IQC_RULE_META: Record<string, IqcRuleDisplayMeta> = {
  "1-2s": {
    code: "1-2s",
    label: "1-2s",
    severity: "WARNING",
    shortDesc: "1 điểm vượt ±2SD (cảnh báo kích hoạt đa quy tắc).",
  },
  "1-3s": {
    code: "1-3s",
    label: "1-3s",
    severity: "REJECT",
    shortDesc: "1 điểm vượt ±3SD (sai số ngẫu nhiên lớn).",
  },
  "2-2s": {
    code: "2-2s",
    label: "2-2s",
    severity: "REJECT",
    shortDesc: "2 điểm liên tiếp hoặc liên mức vượt ±2SD cùng phía.",
  },
  "R-4s": {
    code: "R-4s",
    label: "R-4s",
    severity: "REJECT",
    shortDesc: "Hiệu giữa 2 mức trong cùng lượt chạy vượt 4SD.",
  },
  "2of3-2s": {
    code: "2of3-2s",
    label: "2of3-2s",
    severity: "REJECT",
    shortDesc: "2 trong 3 điểm liên tiếp vượt ±2SD cùng phía.",
  },
  "3-1s": {
    code: "3-1s",
    label: "3-1s",
    severity: "REJECT",
    shortDesc: "3 điểm liên tiếp vượt ±1SD cùng phía.",
  },
  "4-1s": {
    code: "4-1s",
    label: "4-1s",
    severity: "REJECT",
    shortDesc: "4 điểm liên tiếp vượt ±1SD cùng phía.",
  },
  "6x": {
    code: "6x",
    label: "6x",
    severity: "REJECT",
    shortDesc: "6 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  "8x": {
    code: "8x",
    label: "8x",
    severity: "REJECT",
    shortDesc: "8 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  "9x": {
    code: "9x",
    label: "9x",
    severity: "REJECT",
    shortDesc: "9 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  "10x": {
    code: "10x",
    label: "10x",
    severity: "REJECT",
    shortDesc: "10 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  "12x": {
    code: "12x",
    label: "12x",
    severity: "REJECT",
    shortDesc: "12 điểm liên tiếp nằm cùng một phía đường Mean.",
  },
  "7T": {
    code: "7T",
    label: "7T",
    severity: "REJECT",
    shortDesc: "Xu hướng 7 điểm liên tiếp tăng dần hoặc giảm dần đều.",
  },
  STEP_TARGET: {
    code: "STEP_TARGET",
    label: "Lệch bậc",
    severity: "REJECT",
    shortDesc: "Kết quả bán định lượng / định tính vượt dung sai bậc đích.",
  },
};

export const IQC_STATUS_META: Record<
  IqcRunStatus | "PENDING",
  { label: string; variant: "success" | "warning" | "destructive" | "secondary" }
> = {
  PASS: { label: "Đạt", variant: "success" },
  WARNING: { label: "Cảnh báo", variant: "warning" },
  REJECT: { label: "Từ chối", variant: "destructive" },
  PENDING: { label: "Chờ đánh giá", variant: "secondary" },
};

export const IQC_SCOPE_LABELS: Record<IqcViolationScope, string> = {
  WITHIN_LEVEL: "Trong mức",
  ACROSS_LEVEL: "Liên mức",
};

export const IQC_SOURCE_LABELS: Record<string, string> = {
  MANUAL: "Nhập tay",
  EXCEL: "Excel / Dán nhanh",
  LIS: "LIS",
  EDGE: "Máy XN",
  LIS_AUTO: "Tự động từ LIS",
  ANALYZER_AUTO: "Tự động từ Máy XN",
  LIS_DIRECT: "Máy XN trực tiếp",
  LIS_CENTRAL: "LIS trung tâm",
};

export const QUICK_PICK_TROUBLESHOOTING: readonly string[] = [
  "Kiểm tra lại lọ vật liệu QC, hoàn nguyên mới và chạy lại.",
  "Hiệu chuẩn lại (Calibrate) xét nghiệm và kiểm tra đạt.",
  "Kiểm tra hóa chất trên máy, loại bỏ bọt khí / vệ sinh kim hút.",
  "Thay lọ thuốc thử / lô mới, chạy kiểm chứng đạt.",
  "Kiểm tra nhiệt độ buồng ủ và nguồn nước rửa thiết bị.",
  "Tạm dừng trả kết quả mẫu bệnh nhân, báo kỹ sư bảo trì kiểm tra.",
];

export const STEP_TARGET_PRESETS: Record<
  "QUAL" | "SEMI_QUANT",
  readonly { label: string; levels: string[]; expected: string; tolerance_steps: number }[]
> = {
  QUAL: [
    {
      label: "Âm tính / Dương tính",
      levels: ["Âm tính", "Dương tính"],
      expected: "Âm tính",
      tolerance_steps: 0,
    },
    {
      label: "Không phản ứng / Phản ứng",
      levels: ["Không phản ứng", "Phản ứng"],
      expected: "Không phản ứng",
      tolerance_steps: 0,
    },
    {
      label: "Âm / Không xác định / Dương",
      levels: ["Âm tính", "Không xác định", "Dương tính"],
      expected: "Âm tính",
      tolerance_steps: 0,
    },
  ],
  SEMI_QUANT: [
    {
      label: "Nước tiểu (-, Tr, 1+..4+)",
      levels: ["-", "Tr", "1+", "2+", "3+", "4+"],
      expected: "1+",
      tolerance_steps: 1,
    },
    {
      label: "Bán định lượng (-, +/-, 1+..3+)",
      levels: ["-", "+/-", "1+", "2+", "3+"],
      expected: "1+",
      tolerance_steps: 1,
    },
    {
      label: "Hiệu giá (1:2 .. 1:128)",
      levels: ["1:2", "1:4", "1:8", "1:16", "1:32", "1:64", "1:128"],
      expected: "1:16",
      tolerance_steps: 1,
    },
  ],
};

export function normalizeRunStatus(status: string): IqcRunStatus | "PENDING" {
  if (status === "PASS" || status === "WARNING" || status === "REJECT") {
    return status;
  }
  return "PENDING";
}

export function vietnamTodayIso(): string {
  return vietnamIsoDateFromInstant(new Date());
}

export function vietnamIsoDateFromInstant(dateOrIso: Date | string): string {
  const dt = typeof dateOrIso === "string" ? new Date(dateOrIso) : dateOrIso;
  try {
    return new Intl.DateTimeFormat("en-CA", {
      timeZone: VIETNAM_TZ,
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
    }).format(dt);
  } catch {
    const y = dt.getFullYear();
    const m = String(dt.getMonth() + 1).padStart(2, "0");
    const d = String(dt.getDate()).padStart(2, "0");
    return `${y}-${m}-${d}`;
  }
}

export function vietnamNowTimeHm(): string {
  try {
    const parts = new Intl.DateTimeFormat("en-GB", {
      timeZone: VIETNAM_TZ,
      hour: "2-digit",
      minute: "2-digit",
      hourCycle: "h23",
    }).formatToParts(new Date());
    const rawHh = parts.find((p) => p.type === "hour")?.value ?? "08";
    const hh = rawHh === "24" ? "00" : rawHh;
    const mm = parts.find((p) => p.type === "minute")?.value ?? "00";
    return `${hh}:${mm}`;
  } catch {
    return "08:00";
  }
}

export function shiftIsoDate(isoDate: string, deltaDays: number): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(isoDate);
  if (!m) return isoDate;
  const dt = new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])));
  dt.setUTCDate(dt.getUTCDate() + deltaDays);
  const y = dt.getUTCFullYear();
  const mo = String(dt.getUTCMonth() + 1).padStart(2, "0");
  const d = String(dt.getUTCDate()).padStart(2, "0");
  return `${y}-${mo}-${d}`;
}

export function vietnamDateTimeToUtcIso(dateIso: string, timeHm: string): string | null {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(dateIso)) return null;
  if (!/^\d{2}:\d{2}(:\d{2})?$/.test(timeHm)) return null;
  const fullTime = timeHm.length === 5 ? `${timeHm}:00` : timeHm;
  const dt = new Date(`${dateIso}T${fullTime}+07:00`);
  if (Number.isNaN(dt.getTime())) return null;
  return dt.toISOString();
}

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
      timeZone: VIETNAM_TZ,
      day: "2-digit",
      month: "2-digit",
      year: "numeric",
      hour: "2-digit",
      minute: "2-digit",
      hourCycle: "h23",
    }).format(new Date(iso));
  } catch {
    return iso;
  }
}

export function formatShortAxisDateVn(iso: string): string {
  try {
    return new Intl.DateTimeFormat("vi-VN", {
      timeZone: VIETNAM_TZ,
      day: "2-digit",
      month: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      hourCycle: "h23",
    }).format(new Date(iso));
  } catch {
    return iso.slice(5, 16);
  }
}

export function formatCompactDayVn(iso: string): string {
  try {
    return new Intl.DateTimeFormat("vi-VN", {
      timeZone: VIETNAM_TZ,
      day: "2-digit",
      month: "2-digit",
    }).format(new Date(iso));
  } catch {
    return iso.slice(5, 10);
  }
}

export function formatNumCompact(val: number | null | undefined, decimals = 2): string {
  if (val === null || val === undefined || !Number.isFinite(val)) return "—";
  return val.toFixed(decimals);
}

export function formatZScore(z: number | null | undefined): string {
  if (z === null || z === undefined || !Number.isFinite(z)) return "—";
  const sign = z > 0 ? "+" : "";
  return `${sign}${z.toFixed(2)} SD`;
}

export function formatTeaCompact(teaPercent: number | null | undefined): string {
  if (teaPercent === null || teaPercent === undefined || !Number.isFinite(teaPercent)) {
    return "—";
  }
  const formatted = Number.isInteger(teaPercent)
    ? teaPercent.toFixed(0)
    : teaPercent.toFixed(2).replace(/\.?0+$/, "");
  return `${formatted}%`;
}

export function parseClinicalDecimal(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed || /\s/.test(trimmed)) return null;
  const normalized = trimmed.replace(",", ".");
  if (!/^[+-]?(\d+(\.\d*)?|\.\d+)(?:e[+-]?\d+)?$/i.test(normalized)) return null;
  const parsed = Number(normalized);
  if (!Number.isFinite(parsed) || Math.abs(parsed) > 1e12) return null;
  return parsed;
}

export function formatRuleBadgeLabel(ruleCode: string, scope: string): string {
  const base = IQC_RULE_META[ruleCode]?.label ?? ruleCode;
  if (scope === "ACROSS_LEVEL") {
    return `${base} · Liên mức`;
  }
  return base;
}

export interface IqcChainGroup {
  key: string;
  equipment_id: string;
  equipment_name: string;
  test_id: string;
  test_code: string;
  test_name: string;
  data_type: IqcOperationalChainDto["data_type"];
  unit: string | null;
  method_name: string | null;
  levels: {
    level_no: 1 | 2 | 3;
    chains: IqcOperationalChainDto[];
  }[];
  allChains: IqcOperationalChainDto[];
}

export function chainGroupKey(
  equipmentId: string,
  testId: string,
  methodName: string | null,
): string {
  return `${equipmentId}::${testId}::${methodName ?? ""}`;
}

export function groupOperationalChains(
  chains: IqcOperationalChainDto[],
): IqcChainGroup[] {
  const map = new Map<string, IqcChainGroup>();
  for (const chain of chains) {
    const key = chainGroupKey(chain.equipment_id, chain.test_id, chain.method_name);
    let group = map.get(key);
    if (!group) {
      group = {
        key,
        equipment_id: chain.equipment_id,
        equipment_name: chain.equipment_name,
        test_id: chain.test_id,
        test_code: chain.test_code,
        test_name: chain.test_name,
        data_type: chain.data_type,
        unit: chain.unit,
        method_name: chain.method_name,
        levels: [],
        allChains: [],
      };
      map.set(key, group);
    }
    group.allChains.push(chain);
    let lvl = group.levels.find((l) => l.level_no === chain.level_no);
    if (!lvl) {
      lvl = { level_no: chain.level_no, chains: [] };
      group.levels.push(lvl);
    }
    lvl.chains.push(chain);
  }

  const groups = Array.from(map.values());
  for (const g of groups) {
    g.levels.sort((a, b) => a.level_no - b.level_no);
  }
  groups.sort((a, b) => {
    const eq = a.equipment_name.localeCompare(b.equipment_name, "vi");
    if (eq !== 0) return eq;
    const t = a.test_code.localeCompare(b.test_code, "vi");
    if (t !== 0) return t;
    return (a.method_name ?? "").localeCompare(b.method_name ?? "", "vi");
  });
  return groups;
}

export interface LinkedCapaInfo {
  id: string;
  ticket_code: string | null;
}

export function findLinkedCapa(
  violations: IqcChartViolationDto[],
): LinkedCapaInfo | null {
  for (const v of violations) {
    if (v.capa_ticket_id) {
      return {
        id: v.capa_ticket_id,
        ticket_code: v.capa_ticket_code ?? null,
      };
    }
  }
  return null;
}

export function findBatchCapaFromPoints(
  points: Pick<IqcChartPointDto, "batch_id" | "violations">[],
): Map<string, LinkedCapaInfo> {
  const map = new Map<string, LinkedCapaInfo>();
  for (const pt of points) {
    const linked = findLinkedCapa(pt.violations);
    if (linked && !map.has(pt.batch_id)) {
      map.set(pt.batch_id, linked);
    }
  }
  return map;
}
