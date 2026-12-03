import type {
  CalibrationStatus,
  DeviceStatus,
  EquipmentConnectionConfig,
  EquipmentGroupType,
  ExpiryStatus,
  InventoryCategory,
  LisProtocol,
  LotQcStatus,
  MaintenanceLogType,
  MeResponse,
  StockTxType,
} from "@/lib/types";

export const EQUIPMENT_GROUP_META: Record<
  EquipmentGroupType,
  { label: string; shortLabel: string; description: string }
> = {
  MAIN_ANALYZER: {
    label: "Máy phân tích chính",
    shortLabel: "Máy phân tích",
    description: "Sinh hóa, huyết học, miễn dịch, đông máu, khí máu, PCR…",
  },
  SUPPORT_EQUIPMENT: {
    label: "Thiết bị hỗ trợ",
    shortLabel: "Hỗ trợ",
    description: "Máy ly tâm, tủ lạnh bảo quản, tủ ấm, máy lọc nước RO/DI…",
  },
  MEASURING_TOOL: {
    label: "Dụng cụ đo (1 mã = 1 dòng)",
    shortLabel: "Dụng cụ đo",
    description: "Micropipette, nhiệt kế chuẩn, cân phân tích (bắt buộc Số Serial riêng).",
  },
  IT_INFRA: {
    label: "Hạ tầng CNTT / LIS",
    shortLabel: "CNTT / LIS",
    description: "Máy chủ Edge Bridge, máy trạm kết nối, máy đọc mã vạch, UPS…",
  },
};

export const DEVICE_STATUS_META: Record<
  DeviceStatus,
  {
    label: string;
    variant: "success" | "warning" | "destructive" | "secondary";
  }
> = {
  ACTIVE: { label: "Đang hoạt động", variant: "success" },
  MAINTENANCE: { label: "Đang bảo trì / HC", variant: "warning" },
  BROKEN: { label: "Đang sự cố", variant: "destructive" },
  RETIRED: { label: "Ngừng sử dụng", variant: "secondary" },
};

export const CALIBRATION_STATUS_META: Record<
  CalibrationStatus,
  {
    label: string;
    variant: "success" | "warning" | "destructive" | "secondary";
  }
> = {
  OK: { label: "Còn hạn HC", variant: "success" },
  DUE_SOON: { label: "Sắp đến hạn HC", variant: "warning" },
  OVERDUE: { label: "Quá hạn HC", variant: "destructive" },
  NONE: { label: "Chưa lịch HC", variant: "secondary" },
};

export const LIS_PROTOCOL_LABELS: Record<LisProtocol, string> = {
  ASTM_1394: "ASTM E1394",
  HL7_V2: "HL7 v2.x",
  RAW_ASCII: "Raw ASCII",
  NONE: "Thủ công (Không kết nối)",
};

export const MAINTENANCE_LOG_TYPE_META: Record<
  MaintenanceLogType,
  { label: string; variant: "default" | "success" | "destructive" | "warning" }
> = {
  MAINTENANCE: { label: "Bảo trì định kỳ", variant: "default" },
  CALIBRATION: { label: "Hiệu chuẩn / Kiểm định", variant: "success" },
  REPAIR: { label: "Sự cố / Sửa chữa", variant: "destructive" },
};

export const INVENTORY_CATEGORY_LABELS: Record<InventoryCategory, string> = {
  REAGENT: "Hóa chất / Thuốc thử",
  CALIBRATOR: "Chất chuẩn (Calibrator)",
  IQC_MATERIAL: "Vật liệu nội kiểm (IQC)",
  CONSUMABLE: "Vật tư tiêu hao",
  CHEMICAL: "Hóa chất phụ trợ / Rửa",
  OTHER: "Vật tư khác",
};

export const LOT_QC_STATUS_META: Record<
  LotQcStatus,
  {
    label: string;
    variant: "warning" | "success" | "destructive";
  }
> = {
  PENDING_ACCEPTANCE: { label: "CHỜ NGHIỆM THU", variant: "warning" },
  ACCEPTED: { label: "ĐÃ NGHIỆM THU", variant: "success" },
  QUARANTINED: { label: "Ngừng Sử Dụng", variant: "destructive" },
};

export const EXPIRY_STATUS_META: Record<
  ExpiryStatus,
  {
    label: string;
    variant: "success" | "warning" | "destructive";
  }
> = {
  OK: { label: "Còn hạn", variant: "success" },
  EXPIRING_SOON: { label: "Cận HSD", variant: "warning" },
  EXPIRED: { label: "Hết hạn", variant: "destructive" },
};

export const STOCK_TX_TYPE_META: Record<
  StockTxType,
  {
    label: string;
    variant: "success" | "default" | "super" | "destructive" | "warning";
  }
> = {
  IMPORT: { label: "Nhập kho", variant: "success" },
  EXPORT: { label: "Xuất kho FEFO", variant: "default" },
  OPEN_VIAL: { label: "Mở nắp lọ", variant: "super" },
  DISCARD: { label: "Hủy / Loại bỏ", variant: "destructive" },
  ADJUST: { label: "Điều chỉnh KK", variant: "warning" },
};

export const LAB_DEPARTMENTS: { code: string; label: string }[] = [
  { code: "GENERAL", label: "Chung toàn khoa" },
  { code: "BIOCHEMISTRY", label: "Sinh hóa" },
  { code: "HEMATOLOGY", label: "Huyết học" },
  { code: "IMMUNOLOGY", label: "Miễn dịch" },
  { code: "COAGULATION", label: "Đông máu" },
  { code: "MICROBIOLOGY", label: "Vi sinh" },
  { code: "MOLECULAR", label: "Sinh học phân tử" },
  { code: "URINALYSIS", label: "Nước tiểu & Dịch" },
];

export function canViewFinancial(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER") return false;
  if (me.role === "SUPER_ADMIN" || me.role === "LAB_ADMIN") return true;
  return me.permission_flags.includes("VIEW_INVENTORY_FINANCIAL");
}

export function getDepartmentLabel(code: string): string {
  return LAB_DEPARTMENTS.find((d) => d.code === code)?.label ?? code;
}

export function parseOptionalNonNegativeNumber(
  raw: string,
  label: string,
): number | undefined {
  const trimmed = raw.trim();
  if (trimmed === "") return undefined;
  const val = Number(trimmed);
  if (!Number.isFinite(val) || val < 0) {
    throw new Error(`${label} phải là số không âm hợp lệ.`);
  }
  return val;
}

export function isSafeHttpUrl(url: string): boolean {
  return /^https?:\/\//i.test(url);
}

export function canApproveLotAcceptance(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER") return false;
  if (
    me.role === "SUPER_ADMIN" ||
    me.role === "LAB_ADMIN" ||
    me.role === "TRUONG_KHOA" ||
    me.role === "QA"
  ) {
    return true;
  }
  return me.permission_flags.includes("APPROVE_VALIDATION_DOSSIER");
}

export function formatConnectionSummary(cfg: EquipmentConnectionConfig): string {
  switch (cfg.type) {
    case "TCP_IP":
      return `TCP ${cfg.ip}:${cfg.port}`;
    case "SERIAL":
      return `${cfg.port_name} · ${cfg.baud_rate} ${cfg.data_bits}${cfg.parity}`;
    case "FILE":
      return `File: ${cfg.path}`;
    case "NONE":
    default:
      return "Nhập tay";
  }
}

const numberFmt = new Intl.NumberFormat("vi-VN", {
  maximumFractionDigits: 2,
});

const currencyFmt = new Intl.NumberFormat("vi-VN", {
  style: "currency",
  currency: "VND",
  maximumFractionDigits: 0,
});

export function formatQty(val: number): string {
  return numberFmt.format(val);
}

export function formatVnd(val: number | undefined | null): string {
  if (val === undefined || val === null) return "—";
  return currencyFmt.format(val);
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

export function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
