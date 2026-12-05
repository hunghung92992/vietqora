import type { MeTenantDetail } from "@/lib/types";

export interface EquipmentDocxTemplateConfig {
  organizationName: string;
  departmentName: string;
  bm03Code: string;
  bm04Code: string;
  bm06Code: string;
  bm07Code: string;
  bm08Code: string;
  bm09Code: string;
  bm10Code: string;
  bm11Code: string;
  version: string;
  effectiveDate: string;
  locationName: string;
}

export const DEFAULT_EQUIPMENT_DOCX_CONFIG: EquipmentDocxTemplateConfig = {
  organizationName: "",
  departmentName: "",
  bm03Code: "XN.QTQL.014-BM.03",
  bm04Code: "XN.QTQL.014-BM.04",
  bm06Code: "XN.QTQL.014-BM.06",
  bm07Code: "XN.QTQL.014-BM.07",
  bm08Code: "XN.QTQL.014-BM.08",
  bm09Code: "XN.QTQL.014-BM.09",
  bm10Code: "XN.QTQL.014-BM.10",
  bm11Code: "XN.QTQL.014-BM.11",
  version: "2.0",
  effectiveDate: "27/11/2019",
  locationName: "",
};

const STORAGE_KEY_PREFIX = "vietqora:mod014:eq-docx-config:";

// eslint-disable-next-line no-control-regex
const INVALID_XML_CONTROL_RE = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\uD800-\uDFFF\uFFFE\uFFFF]/gu;

export function sanitizeXmlText(raw: string | null | undefined): string {
  if (typeof raw !== "string") return "";
  return raw.replace(INVALID_XML_CONTROL_RE, "");
}

function cleanConfigText(raw: unknown, fallback: string, maxLen = 48): string {
  if (typeof raw !== "string") return fallback;
  const trimmed = sanitizeXmlText(raw).trim().slice(0, maxLen);
  return trimmed.length > 0 ? trimmed : fallback;
}

function storageKeyForTenant(tenantId: string | undefined): string | null {
  const clean = tenantId?.trim();
  return clean ? `${STORAGE_KEY_PREFIX}${clean}` : null;
}

export function loadEquipmentDocxConfig(
  tenantId: string | undefined,
): EquipmentDocxTemplateConfig {
  const key = storageKeyForTenant(tenantId);
  if (typeof window === "undefined" || !key) {
    return { ...DEFAULT_EQUIPMENT_DOCX_CONFIG };
  }
  try {
    const raw = window.localStorage.getItem(key);
    if (!raw) return { ...DEFAULT_EQUIPMENT_DOCX_CONFIG };
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      return { ...DEFAULT_EQUIPMENT_DOCX_CONFIG };
    }
    const rec = parsed as Partial<EquipmentDocxTemplateConfig>;
    return {
      organizationName:
        typeof rec.organizationName === "string"
          ? sanitizeXmlText(rec.organizationName).trim().slice(0, 120)
          : "",
      departmentName:
        typeof rec.departmentName === "string"
          ? sanitizeXmlText(rec.departmentName).trim().slice(0, 120)
          : "",
      bm03Code: cleanConfigText(rec.bm03Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm03Code),
      bm04Code: cleanConfigText(rec.bm04Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm04Code),
      bm06Code: cleanConfigText(rec.bm06Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm06Code),
      bm07Code: cleanConfigText(rec.bm07Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm07Code),
      bm08Code: cleanConfigText(rec.bm08Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm08Code),
      bm09Code: cleanConfigText(rec.bm09Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm09Code),
      bm10Code: cleanConfigText(rec.bm10Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm10Code),
      bm11Code: cleanConfigText(rec.bm11Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm11Code),
      version: cleanConfigText(rec.version, DEFAULT_EQUIPMENT_DOCX_CONFIG.version, 24),
      effectiveDate: cleanConfigText(
        rec.effectiveDate,
        DEFAULT_EQUIPMENT_DOCX_CONFIG.effectiveDate,
        24,
      ),
      locationName:
        typeof rec.locationName === "string"
          ? sanitizeXmlText(rec.locationName).trim().slice(0, 64)
          : "",
    };
  } catch {
    return { ...DEFAULT_EQUIPMENT_DOCX_CONFIG };
  }
}

export function saveEquipmentDocxConfig(
  tenantId: string | undefined,
  config: EquipmentDocxTemplateConfig,
): EquipmentDocxTemplateConfig {
  const sanitized: EquipmentDocxTemplateConfig = {
    organizationName: sanitizeXmlText(config.organizationName).trim().slice(0, 120),
    departmentName: sanitizeXmlText(config.departmentName).trim().slice(0, 120),
    bm03Code: cleanConfigText(config.bm03Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm03Code),
    bm04Code: cleanConfigText(config.bm04Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm04Code),
    bm06Code: cleanConfigText(config.bm06Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm06Code),
    bm07Code: cleanConfigText(config.bm07Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm07Code),
    bm08Code: cleanConfigText(config.bm08Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm08Code),
    bm09Code: cleanConfigText(config.bm09Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm09Code),
    bm10Code: cleanConfigText(config.bm10Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm10Code),
    bm11Code: cleanConfigText(config.bm11Code, DEFAULT_EQUIPMENT_DOCX_CONFIG.bm11Code),
    version: cleanConfigText(config.version, DEFAULT_EQUIPMENT_DOCX_CONFIG.version, 24),
    effectiveDate: cleanConfigText(
      config.effectiveDate,
      DEFAULT_EQUIPMENT_DOCX_CONFIG.effectiveDate,
      24,
    ),
    locationName: sanitizeXmlText(config.locationName).trim().slice(0, 64),
  };
  const key = storageKeyForTenant(tenantId);
  if (typeof window !== "undefined" && key) {
    try {
      window.localStorage.setItem(key, JSON.stringify(sanitized));
    } catch {
      // Bỏ qua khi trình duyệt chặn localStorage
    }
  }
  return sanitized;
}

export function resolveTenantUnitNames(
  tenant: MeTenantDetail | undefined,
  config?: Partial<EquipmentDocxTemplateConfig>,
): {
  orgName: string;
  deptName: string;
} {
  const settings = tenant?.settings_json;
  const org = sanitizeXmlText(
    config?.organizationName?.trim() ||
      settings?.hospital_name?.trim() ||
      tenant?.organization_name?.trim() ||
      "ĐƠN VỊ Y TẾ",
  ).toUpperCase();
  const dept = sanitizeXmlText(
    config?.departmentName?.trim() ||
      settings?.department_name?.trim() ||
      tenant?.name?.trim() ||
      "KHOA XÉT NGHIỆM",
  ).toUpperCase();
  return { orgName: org, deptName: dept };
}

export function formatVnDateShort(iso: string | null | undefined): string {
  if (!iso) return "……/……/…………";
  const trimmed = iso.trim();
  if (/^\d{4}-\d{2}-\d{2}$/.test(trimmed)) {
    const [y, m, d] = trimmed.split("-");
    return `${d}/${m}/${y}`;
  }
  const dt = new Date(trimmed);
  if (Number.isNaN(dt.getTime())) return trimmed;
  return new Intl.DateTimeFormat("vi-VN", {
    timeZone: "Asia/Ho_Chi_Minh",
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  }).format(dt);
}

export function formatVnDateTimeShort(iso: string | null | undefined): string {
  if (!iso) return "";
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return iso;
  return new Intl.DateTimeFormat("vi-VN", {
    timeZone: "Asia/Ho_Chi_Minh",
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(dt);
}

export function formatVnDateParts(now = new Date()): {
  day: string;
  month: string;
  year: string;
  stamp: string;
} {
  const parts = new Intl.DateTimeFormat("en-CA", {
    timeZone: "Asia/Ho_Chi_Minh",
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  })
    .format(now)
    .split("-");
  const [year = "2026", month = "01", day = "01"] = parts;
  return { day, month, year, stamp: `${year}${month}${day}` };
}

export function sanitizeFileSegment(raw: string, fallback = "TTB"): string {
  const cleaned = raw
    .trim()
    .replace(/[^a-zA-Z0-9_-]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return cleaned || fallback;
}

export function triggerBlobDownload(blob: Blob, fileName: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.style.display = "none";
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  window.setTimeout(() => URL.revokeObjectURL(url), 5000);
}
