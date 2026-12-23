import type {
  CapaActionType,
  CapaEffectivenessStatus,
  CapaRiskLevel,
  CapaSourceType,
  CapaStatus,
  CapaSubSource,
  MeResponse,
} from "@/lib/types";

export const CAPA_STATUS_ORDER: readonly CapaStatus[] = [
  "NEW",
  "ANALYZING",
  "IN_PROGRESS",
  "VERIFYING",
  "CLOSED",
];

export const CAPA_STATUS_META: Record<
  CapaStatus,
  {
    label: string;
    shortLabel: string;
    step: number;
    variant: "secondary" | "outline" | "default" | "warning" | "success" | "super";
  }
> = {
  NEW: {
    label: "1. Mới phát hiện",
    shortLabel: "Mới phát hiện",
    step: 1,
    variant: "warning",
  },
  ANALYZING: {
    label: "2. Phân tích & Lập KH",
    shortLabel: "Phân tích RCA",
    step: 2,
    variant: "outline",
  },
  IN_PROGRESS: {
    label: "3. Đang thực hiện",
    shortLabel: "Đang thực hiện",
    step: 3,
    variant: "default",
  },
  VERIFYING: {
    label: "4. Chờ đánh giá hiệu quả",
    shortLabel: "Chờ đánh giá HQ",
    step: 4,
    variant: "super",
  },
  CLOSED: {
    label: "5. Đã đóng",
    shortLabel: "Đã đóng",
    step: 5,
    variant: "success",
  },
};

export const CAPA_RISK_META: Record<
  CapaRiskLevel,
  {
    label: string;
    variant: "secondary" | "outline" | "warning" | "destructive";
  }
> = {
  LOW: { label: "Thấp", variant: "secondary" },
  MEDIUM: { label: "Trung bình", variant: "outline" },
  HIGH: { label: "Cao", variant: "warning" },
  CRITICAL: { label: "Nghiêm trọng", variant: "destructive" },
};

export const CAPA_SOURCE_LABELS: Record<CapaSourceType, string> = {
  ANALYTICAL: "Tiền – Trong – Sau XN",
  IQC: "Nội kiểm IQC",
  EQA: "Ngoại kiểm EQA",
  EQUIPMENT: "Thiết bị / Máy XN",
  INVENTORY: "Kho vật tư / Hóa chất",
  CLINICAL_2429: "Phản ánh Lâm sàng / 2429",
  BIOSAFETY_OTHER: "An toàn sinh học / Khác",
};

export const CAPA_SUB_SOURCE_LABELS: Record<CapaSubSource, string> = {
  PRE_ANALYTICAL: "Tiền phân tích (Mẫu / Tiếp nhận)",
  ANALYTICAL: "Trong phân tích (Chạy mẫu)",
  POST_ANALYTICAL: "Sau phân tích (Trả kết quả)",
};

export const CAPA_ACTION_TYPE_META: Record<
  CapaActionType,
  { label: string; shortLabel: string; variant: "warning" | "default" | "super" }
> = {
  CORRECTION: {
    label: "Khắc phục tức thời",
    shortLabel: "Tức thời",
    variant: "warning",
  },
  CORRECTIVE: {
    label: "Hành động khắc phục (CA)",
    shortLabel: "Khắc phục",
    variant: "default",
  },
  PREVENTIVE: {
    label: "Hành động phòng ngừa (PA)",
    shortLabel: "Phòng ngừa",
    variant: "super",
  },
};

export const CAPA_EFFECTIVENESS_META: Record<
  CapaEffectivenessStatus,
  { label: string; variant: "secondary" | "success" | "destructive" }
> = {
  PENDING: { label: "Chờ đánh giá", variant: "secondary" },
  EFFECTIVE: { label: "Đạt hiệu quả", variant: "success" },
  INEFFECTIVE: { label: "Chưa đạt — Cần nối tiếp", variant: "destructive" },
};

export const CAPA_EVIDENCE_SLOTS: { code: string; label: string }[] = [
  { code: "PART_A_INCIDENT", label: "1. Phần A — Bằng chứng sự cố" },
  { code: "PART_B_RCA", label: "2. Phần B.1 — Phân tích nguyên nhân" },
  { code: "ACTION_EVIDENCE", label: "3. Minh chứng hành động KP / PN" },
  { code: "PART_B_EFFECTIVENESS", label: "4. Phần B.4–B.5 — Đánh giá hiệu quả" },
  { code: "SIGNED_SCAN", label: "5. Bản scan phiếu ký tươi" },
];

export function getCapaSlotLabel(slotCode: string | null): string {
  if (!slotCode) return "Minh chứng chung";
  return (
    CAPA_EVIDENCE_SLOTS.find((s) => s.code === slotCode)?.label ?? slotCode
  );
}

export function canApproveCapa(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER") return false;
  return (
    me.role === "SUPER_ADMIN" ||
    me.role === "LAB_ADMIN" ||
    me.role === "TRUONG_KHOA" ||
    me.role === "QA"
  );
}

export function canReopenCapa(me: MeResponse | null): boolean {
  if (!canApproveCapa(me) || !me) return false;
  if (me.role === "SUPER_ADMIN" || me.role === "LAB_ADMIN") return true;
  return me.permission_flags.includes("REOPEN_LOCKED_PERIOD");
}

export function formatDateVn(isoDate: string | null | undefined): string {
  if (!isoDate) return "—";
  const parts = isoDate.slice(0, 10).split("-");
  if (parts.length !== 3) return isoDate;
  return `${parts[2]}/${parts[1]}/${parts[0]}`;
}

export function formatDateTimeVn(iso: string | null | undefined): string {
  if (!iso) return "—";
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return iso;
  return new Intl.DateTimeFormat("vi-VN", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(dt);
}
