import type { HivEvalStatus, HivEvidenceDto, HivEvidenceStatus, HivLogType, HivStorageSlot } from "./types";

export const HIV_EVAL_LABELS: Record<HivEvalStatus, string> = {
  D: "Đạt",
  K: "Chưa đạt",
  KAD: "Không áp dụng",
};

export const HIV_EVIDENCE_STATUS_LABELS: Record<HivEvidenceStatus, string> = {
  ACTIVE: "Đang hiệu lực",
  SUPERSEDED: "Đã thay thế",
  ARCHIVED: "Đã ẩn",
};

export const HIV_LOG_TYPE_LABELS: Record<HivLogType, string> = {
  SEND_RECEIVE: "Gửi / Nhận mẫu (HIVBM003/007)",
  REJECT: "Từ chối mẫu (HIVBM006)",
  DISCARD: "Hủy mẫu lưu (HIVBM008)",
  IQC_CT: "Nội kiểm Vạch C/T",
};

export const STRATEGY3_RULES = [
  { pattern: "SP1 (−)", result: "Âm tính", action: "Trả kết quả Âm tính, không cần chạy SP2 & SP3." },
  { pattern: "SP1 (+) → SP2 (+) → SP3 (+)", result: "Dương tính HIV", action: "Kết luận Dương tính khẳng định; lưu mẫu -20°C và hồ sơ tối thiểu 5 năm." },
  { pattern: "SP1 (+) → SP2 (−) → SP3 (−)", result: "Âm tính", action: "Kết luận Âm tính theo QĐ 2674/QĐ-BYT (cả 2 sinh phẩm khẳng định đều âm)." },
  { pattern: "SP1 (+) → SP2/SP3 bất đồng", result: "Không xác định (KXĐ)", action: "Hẹn lấy mẫu lại sau 14 ngày và tư vấn sau XN." },
] as const;

export const STORAGE_BOX_PRESETS = [
  { key: "7x10", label: "7×10 (70 ô — HIVBM005)", rows: 7, cols: 10 },
  { key: "9x9", label: "9×9 (81 ô — Cryobox chuẩn)", rows: 9, cols: 9 },
  { key: "10x10", label: "10×10 (100 ô — Cryobox lớn)", rows: 10, cols: 10 },
  { key: "8x12", label: "8×12 (96 ô — Khay 96 vị trí)", rows: 8, cols: 12 },
  { key: "5x10", label: "5×10 (50 ô — Hộp vừa)", rows: 5, cols: 10 },
  { key: "5x5", label: "5×5 (25 ô — Hộp nhỏ)", rows: 5, cols: 5 },
] as const;

export function clampBoxDimension(raw: number, fallback: number): number {
  if (!Number.isFinite(raw)) return fallback;
  return Math.max(1, Math.min(12, Math.trunc(raw)));
}

export function formatValidityRange(fromYear: number, toYear: number | null): string {
  return toYear ? `${fromYear}–${toYear}` : `${fromYear}+`;
}

export function isEvidenceExpiredForYear(item: Pick<HivEvidenceDto, "valid_to_year">, year: number): boolean {
  return item.valid_to_year !== null && item.valid_to_year < year;
}

export function detectClientPii(text: string): string | null {
  const trimmed = text.trim();
  if (!trimmed) return null;
  if (/\d{10,}/.test(trimmed)) {
    return "Phát hiện chuỗi từ 10 chữ số liên tiếp (nghi ngờ CCCD/SĐT). Vui lòng dùng mã mẫu ẩn danh.";
  }
  const upper = trimmed.toUpperCase();
  if (upper.includes("PID|") || upper.startsWith("P|")) {
    return "Không được nhập phân đoạn định danh người bệnh HL7/ASTM (PID/P).";
  }
  return null;
}

export function compareItemCode(a: string, b: string): number {
  const pa = a.split(".").map((n) => Number.parseInt(n, 10) || 0);
  const pb = b.split(".").map((n) => Number.parseInt(n, 10) || 0);
  const len = Math.max(pa.length, pb.length);
  for (let i = 0; i < len; i += 1) {
    const diff = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return a.localeCompare(b);
}

export function getSafeExternalUrl(raw: unknown): string | null {
  if (typeof raw !== "string") return null;
  const trimmed = raw.trim();
  if (!trimmed) return null;
  try {
    const parsed = new URL(trimmed);
    if (parsed.username || parsed.password) return null;
    if (parsed.protocol === "https:") return parsed.toString();
    if (parsed.protocol === "http:" && (parsed.hostname === "localhost" || parsed.hostname === "127.0.0.1")) {
      return parsed.toString();
    }
    return null;
  } catch {
    return null;
  }
}

export function getEmbeddableUrl(safeUrl: string): string | null {
  try {
    const u = new URL(safeUrl);
    if (u.hostname.includes("youtube.com") && u.searchParams.get("v")) {
      return `https://www.youtube.com/embed/${u.searchParams.get("v")}`;
    }
    if (u.hostname === "youtu.be" && u.pathname.length > 1) {
      return `https://www.youtube.com/embed/${u.pathname.slice(1)}`;
    }
    if (u.hostname.includes("vimeo.com") && /^\/\d+$/.test(u.pathname)) {
      return `https://player.vimeo.com/video${u.pathname}`;
    }
    if (u.hostname === "drive.google.com") {
      const m = /\/file\/d\/([^/]+)/.exec(u.pathname);
      if (m?.[1]) return `https://drive.google.com/file/d/${m[1]}/preview`;
    }
    return null;
  } catch {
    return null;
  }
}

export function getMediaKind(fileName: string): "image" | "pdf" | "audio" | "video" | "other" {
  const lower = fileName.toLowerCase();
  if (/\.(png|jpe?g|webp|gif)$/.test(lower)) return "image";
  if (/\.pdf$/.test(lower)) return "pdf";
  if (/\.(mp3|wav|ogg|m4a|weba)$/.test(lower)) return "audio";
  if (/\.(mp4|webm)$/.test(lower)) return "video";
  return "other";
}

export function upsertStorageSlot(
  slots: HivStorageSlot[],
  next: HivStorageSlot | null,
  slotNo: number,
): HivStorageSlot[] {
  const filtered = slots.filter((s) => s.slot !== slotNo);
  if (!next || !next.code.trim()) {
    return filtered.sort((a, b) => a.slot - b.slot);
  }
  return [...filtered, { ...next, slot: slotNo, code: next.code.trim() }].sort((a, b) => a.slot - b.slot);
}
