import type { AlertSource } from "./types";

export const SOURCE_META: Record<
  AlertSource,
  { label: string; shortLabel: string; className: string }
> = {
  EQUIPMENT: {
    label: "Thiết bị",
    shortLabel: "TB",
    className: "text-blue-700 bg-blue-50 border-blue-200",
  },
  INVENTORY: {
    label: "Kho FEFO & QC",
    shortLabel: "Kho",
    className: "text-amber-800 bg-amber-50 border-amber-200",
  },
  IQC: {
    label: "Nội kiểm IQC",
    shortLabel: "IQC",
    className: "text-red-700 bg-red-50 border-red-200",
  },
  LIS: {
    label: "Cầu nối LIS",
    shortLabel: "LIS",
    className: "text-cyan-800 bg-cyan-50 border-cyan-200",
  },
  EQA: {
    label: "Ngoại kiểm EQA",
    shortLabel: "EQA",
    className: "text-violet-700 bg-violet-50 border-violet-200",
  },
  CAPA_VALIDATION: {
    label: "CAPA & XNGTSD",
    shortLabel: "CAPA",
    className: "text-orange-800 bg-orange-50 border-orange-200",
  },
};

export function severityLabel(severity: string): string {
  switch (severity.toUpperCase()) {
    case "CRITICAL":
      return "Nghiêm trọng";
    case "WARNING":
    case "HIGH":
      return "Cảnh báo";
    default:
      return "Thông tin";
  }
}

export function eventTypeLabel(eventType: string): string {
  switch (eventType.toUpperCase()) {
    case "QUALITY":
      return "Chất lượng";
    case "MAINTENANCE":
      return "Bảo trì";
    case "SHIFT":
      return "Ca trực";
    default:
      return "Khác";
  }
}

export function eventStatusLabel(status: string): string {
  switch (status.toUpperCase()) {
    case "OPEN":
      return "Đang mở";
    case "DONE":
    case "COMPLETED":
      return "Hoàn thành";
    case "CANCELLED":
      return "Đã hủy";
    default:
      return status;
  }
}

export function minutesToTime(value: number): string {
  const safe = Math.min(1439, Math.max(0, Math.trunc(value)));
  return `${String(Math.floor(safe / 60)).padStart(2, "0")}:${String(safe % 60).padStart(2, "0")}`;
}

export function timeToMinutes(value: string): number {
  const match = /^(\d{1,2}):(\d{2})$/.exec(value.trim());
  if (!match) return 0;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return 0;
  return hour * 60 + minute;
}

export function escalationLabel(level: number): string {
  if (level >= 3) return "Tầng 3 · Admin";
  if (level === 2) return "Tầng 2 · QA / Trưởng khoa";
  return "Tầng 1 · Kỹ thuật viên";
}

export function formatDateTime(value: string | null): string {
  if (!value) return "—";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "—";
  return new Intl.DateTimeFormat("vi-VN", {
    dateStyle: "short",
    timeStyle: "short",
    timeZone: "Asia/Ho_Chi_Minh",
  }).format(date);
}

/** Chuyển chuỗi RFC 3339 (UTC) sang giá trị `YYYY-MM-DDTHH:mm` theo múi giờ cục bộ cho `<input type="datetime-local">`. */
export function utcIsoToLocalInput(value: string | null | undefined): string {
  if (!value) return "";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** Chuyển giá trị `<input type="datetime-local">` sang RFC 3339 UTC ISO hợp lệ cho backend Rust `DateTime<Utc>`. */
export function localInputToUtcIso(value: string | null | undefined): string | null {
  const trimmed = value?.trim() ?? "";
  if (!trimmed) return null;
  const date = new Date(trimmed);
  if (Number.isNaN(date.getTime())) return null;
  return date.toISOString();
}

export function parseJsonArrayText(raw: string): { value: unknown[] | null; error: string | null } {
  const trimmed = raw.trim();
  if (!trimmed) return { value: [], error: null };
  try {
    const parsed: unknown = JSON.parse(trimmed);
    if (!Array.isArray(parsed)) {
      return { value: null, error: "Dữ liệu phải là một mảng JSON hợp lệ (bắt đầu bằng [ và kết thúc bằng ])." };
    }
    return { value: parsed, error: null };
  } catch {
    return { value: null, error: "Cú pháp JSON chưa hợp lệ. Vui lòng kiểm tra dấu ngoặc và dấu phẩy." };
  }
}

export function countJsonItems(value: unknown): number {
  return Array.isArray(value) ? value.length : 0;
}
