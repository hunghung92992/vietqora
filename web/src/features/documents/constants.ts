import type { DocumentCategory, DocumentStatus } from "./types";

export const DOC_CATEGORY_LABELS: Record<DocumentCategory, string> = {
  SOP: "Quy trình chuẩn (SOP)",
  FORM: "Biểu mẫu (BM)",
  POLICY: "Chính sách & Sổ tay",
  EXTERNAL: "Tài liệu bên ngoài",
};

export const DOC_STATUS_LABELS: Record<DocumentStatus, string> = {
  DRAFT: "Bản nháp",
  PENDING: "Chờ phê duyệt",
  ACTIVE: "Đang hiệu lực",
  OBSOLETE: "Đã thu hồi",
};

export const DOC_CATEGORIES: readonly DocumentCategory[] = [
  "SOP",
  "FORM",
  "POLICY",
  "EXTERNAL",
];

export const DOC_STATUSES: readonly DocumentStatus[] = [
  "DRAFT",
  "PENDING",
  "ACTIVE",
  "OBSOLETE",
];

export function bumpDocumentVersion(raw: string): string {
  const trimmed = raw.trim();
  const match = /^([vV]?)(\d+)(?:\.(\d+))?$/.exec(trimmed);
  if (!match) return `${trimmed || "1.0"}.1`.slice(0, 16);
  const prefix = match[1] ?? "";
  const major = Number.parseInt(match[2] ?? "1", 10);
  const hasMinor = match[3] !== undefined;
  return hasMinor ? `${prefix}${major + 1}.0` : `${prefix}${major + 1}`;
}

export function parseCriteriaCsv(raw: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const part of raw.split(/[\s,;]+/)) {
    const code = part.trim();
    if (!code || seen.has(code)) continue;
    seen.add(code);
    out.push(code);
  }
  return out;
}

export function formatIsoDateVi(raw: string | null | undefined): string {
  if (!raw) return "—";
  const parts = raw.slice(0, 10).split("-");
  if (parts.length !== 3) return raw;
  return `${parts[2]}/${parts[1]}/${parts[0]}`;
}

export function formatDateTimeVi(raw: string | null | undefined): string {
  if (!raw) return "—";
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleString("vi-VN", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}
