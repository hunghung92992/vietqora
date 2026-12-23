export { ISO2429_CHAPTERS, type ChapterMeta } from "../../lib/iso2429-chapters.ts";

export const PERSONNEL_DOSSIER_KINDS: readonly { kind: string; label: string; scope: "MULTI_YEAR" | "ANNUAL" }[] = [
  { kind: "DEGREE", label: "Bằng cấp", scope: "MULTI_YEAR" },
  { kind: "LICENSE", label: "CCHN", scope: "MULTI_YEAR" },
  { kind: "APPOINTMENT", label: "Bổ nhiệm", scope: "MULTI_YEAR" },
  { kind: "JOB_DESCRIPTION", label: "Mô tả CV", scope: "MULTI_YEAR" },
  { kind: "PROBATION_ORIENTATION", label: "Đào tạo mới", scope: "MULTI_YEAR" },
  { kind: "SIGN_AUTHORIZATION", label: "Ủy quyền ký", scope: "MULTI_YEAR" },
  { kind: "SIGNATURE_SPECIMEN", label: "Mẫu chữ ký", scope: "MULTI_YEAR" },
  { kind: "FOUNDATION_TRAINING", label: "Đào tạo ATSH", scope: "MULTI_YEAR" },
  { kind: "HEALTH_CHECK", label: "Khám SK năm", scope: "ANNUAL" },
  { kind: "COMPETENCE_ASSESSMENT", label: "Đánh giá NL", scope: "ANNUAL" },
  { kind: "CME", label: "CME năm", scope: "ANNUAL" },
  { kind: "VACCINATION_EXPOSURE", label: "Tiêm phòng", scope: "ANNUAL" },
];

export const QUALITY_LEVEL_LABELS: Record<string, string> = {
  ChuaXepMuc: "Chưa xếp mức",
  CHUA_XEP_MUC: "Chưa xếp mức",
  Muc1: "Mức 1",
  MUC_1: "Mức 1",
  Muc2: "Mức 2",
  MUC_2: "Mức 2",
  Muc3: "Mức 3",
  MUC_3: "Mức 3",
  Muc4: "Mức 4",
  MUC_4: "Mức 4",
  Muc5: "Mức 5",
  MUC_5: "Mức 5",
};

export const CRITERION_STATUS_LABELS: Record<string, string> = {
  D: "Đạt (Đ)",
  MP: "Một phần (MP)",
  K: "Không đạt (K)",
  KAD: "Không áp dụng (KAD)",
};

export const EVIDENCE_STATUS_LABELS: Record<string, string> = {
  ACTIVE: "Đang hiệu lực",
  SUPERSEDED: "Đã thay thế",
  ARCHIVED: "Đã lưu trữ",
  MISSING: "Còn thiếu",
};

export const FISCAL_YEAR_OPTIONS = [2024, 2025, 2026, 2027, 2028, 2029, 2030] as const;

export function compareCriterionCode(a: string, b: string): number {
  const pa = a.split(".").map((seg) => Number.parseInt(seg, 10));
  const pb = b.split(".").map((seg) => Number.parseInt(seg, 10));
  const len = Math.max(pa.length, pb.length);
  for (let i = 0; i < len; i++) {
    const na = pa[i] ?? 0;
    const nb = pb[i] ?? 0;
    if (Number.isNaN(na) || Number.isNaN(nb)) {
      return a.localeCompare(b, "vi");
    }
    if (na !== nb) return na - nb;
  }
  return a.localeCompare(b, "vi");
}

export function formatCriterionText(code: string, rawTitle: string | undefined): string {
  const cleaned = (rawTitle ?? "").trim();
  if (!cleaned) return code;
  const prefixRe = new RegExp(`^${code.replace(".", "\\.")}[.\\s]+`);
  const body = cleaned.replace(prefixRe, "").replace(/^\.+\s*/, "").trim();
  return body ? `${code}. ${body}` : code;
}

export function formatQualityLevel(raw: string | null | undefined): string {
  if (!raw) return "Chưa xếp mức";
  return QUALITY_LEVEL_LABELS[raw] ?? raw;
}

export function formatPct(value: number | null | undefined): string {
  if (typeof value !== "number" || !Number.isFinite(value)) return "0.0%";
  return `${value.toFixed(1)}%`;
}

export function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export function isImageEvidence(mimeType: string | null | undefined, fileName: string): boolean {
  if (mimeType && mimeType.toLowerCase().startsWith("image/")) return true;
  return /\.(png|jpe?g|webp|gif)$/i.test(fileName.trim());
}

export function isPdfEvidence(mimeType: string | null | undefined, fileName: string): boolean {
  if (mimeType && mimeType.toLowerCase() === "application/pdf") return true;
  return /\.pdf$/i.test(fileName.trim());
}

export function isAudioEvidence(mimeType: string | null | undefined, fileName: string): boolean {
  if (mimeType && mimeType.toLowerCase().startsWith("audio/")) return true;
  return /\.(mp3|wav|ogg|m4a|weba)$/i.test(fileName.trim());
}

export function isVideoEvidence(mimeType: string | null | undefined, fileName: string): boolean {
  if (mimeType && mimeType.toLowerCase().startsWith("video/")) return true;
  return /\.(mp4|webm)$/i.test(fileName.trim());
}

export function isEvidenceExpired(
  item: { status: string; valid_until_year: number | null },
  fiscalYear: number,
): boolean {
  return item.status === "ACTIVE" && item.valid_until_year !== null && item.valid_until_year < fiscalYear;
}

export function formatValidityRange(validFrom: number, validUntil: number | null): string {
  if (validUntil === null) return `${validFrom}+`;
  if (validUntil === validFrom) return `Năm ${validFrom}`;
  return `${validFrom}–${validUntil}`;
}

export function formatSubItemLabel(code: string, title: string | undefined): string {
  const letter = code.split(".").pop() ?? code;
  const cleaned = (title ?? "").trim();
  if (!cleaned) return `${letter})`;
  if (/^[a-z]\)\s*/i.test(cleaned)) return cleaned;
  return `${letter}) ${cleaned}`;
}

export function getSafeExternalUrl(raw: unknown): string | null {
  if (typeof raw !== "string") return null;
  const trimmed = raw.trim();
  if (!trimmed || trimmed.length > 2048 || /[\s\u0000-\u001F]/.test(trimmed)) return null;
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

export function getEmbeddableLinkUrl(safeUrl: string): string | null {
  try {
    const u = new URL(safeUrl);
    const host = u.hostname.toLowerCase();
    if (host === "youtu.be") {
      const id = u.pathname.replace(/^\/+/, "").split("/")[0];
      return id ? `https://www.youtube.com/embed/${encodeURIComponent(id)}` : null;
    }
    if (host === "www.youtube.com" || host === "youtube.com") {
      const v = u.searchParams.get("v");
      if (v) return `https://www.youtube.com/embed/${encodeURIComponent(v)}`;
      if (u.pathname.startsWith("/embed/")) return safeUrl;
    }
    if (host === "vimeo.com" || host === "www.vimeo.com") {
      const id = u.pathname.replace(/^\/+/, "").split("/")[0];
      return /^\d+$/.test(id) ? `https://player.vimeo.com/video/${id}` : null;
    }
    if (host === "drive.google.com" && u.pathname.includes("/file/d/")) {
      const id = u.pathname.split("/file/d/")[1]?.split("/")[0];
      return id ? `https://drive.google.com/file/d/${encodeURIComponent(id)}/preview` : null;
    }
    return null;
  } catch {
    return null;
  }
}
