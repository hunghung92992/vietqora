import { apiRequest } from "@/lib/api";
import type { MeTenantDetail, WarehouseGroup } from "@/lib/types";

export type WarehouseRecordKind = "receipt" | "comparison" | "preparation" | "incident" | "return";
export type WarehouseForm = "01D" | "04D" | "05D" | "14D" | "BM.01" | "BM.02" | "BM.03" | "BM.04" | "BM.05" | "BM.06";
export type WarehouseValues = Record<string, unknown>;

export interface WarehouseRecord {
  id: string;
  kind: WarehouseRecordKind;
  record_date: string;
  source_id: string | null;
  payload: WarehouseValues;
  created_at: string;
  approved_by: string | null;
  approved_at: string | null;
}

export const warehouseGroups: Record<WarehouseGroup, string> = {
  HOA_CHAT_XN: "Hóa chất xét nghiệm",
  SINH_PHAM: "Sinh phẩm chẩn đoán",
  VTTH: "Vật tư y tế tiêu hao",
};

export const returnReasons = {
  FAILED_RECEIPT: "Không đạt chất lượng khi nhận",
  EXPIRED: "Hết hạn sử dụng",
  DAMAGED: "Hỏng / Vỡ",
  OTHER: "Lý do khác",
};

export const incidentTypes = {
  LOST: "Mất",
  DAMAGED: "Hỏng",
  BROKEN: "Vỡ",
  EXPIRED: "Hết hạn",
};

export const warehouseFormCodes: Record<WarehouseForm, string> = {
  "01D": "01D/BV-01", "04D": "04D/BV-01", "05D": "05D/BV-01", "14D": "14D/BV-01",
  "BM.01": "XN.QTQL.020-BM.01", "BM.02": "XN.QTQL.020-BM.02", "BM.03": "XN.QTQL.020-BM.03",
  "BM.04": "XN.QTQL.020-BM.04", "BM.05": "XN.QTQL.020-BM.05", "BM.06": "XN.QTQL.020-BM.06",
};

export interface WarehouseTemplateConfig {
  organization: string;
  department: string;
  location: string;
  returnRecipient: string;
  version: string;
  effectiveDate: string;
  signerTitle: string;
  signerName: string;
  codes: Record<WarehouseForm, string>;
}

const storageKey = (id: string) => `vietqora:mod014:warehouse-docx:${id}`;

export function warehouseTemplateConfig(tenant: MeTenantDetail | undefined): WarehouseTemplateConfig {
  const defaults: WarehouseTemplateConfig = {
    organization: tenant?.organization_name || tenant?.settings_json.hospital_name || tenant?.name || "",
    department: tenant?.settings_json.department_name || "",
    location: typeof tenant?.settings_json.location_name === "string" ? tenant.settings_json.location_name : "",
    returnRecipient: typeof tenant?.settings_json.warehouse_return_recipient === "string"
      ? tenant.settings_json.warehouse_return_recipient : "",
    version: "2.0", effectiveDate: "", signerTitle: "", signerName: "", codes: { ...warehouseFormCodes },
  };
  if (!tenant) return defaults;
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey(tenant.id)) ?? "null") as Partial<WarehouseTemplateConfig> | null;
    if (!saved) return defaults;
    for (const key of ["organization", "department", "location", "returnRecipient", "version", "effectiveDate", "signerTitle", "signerName"] as const) {
      if (typeof saved[key] === "string") defaults[key] = saved[key].trim().slice(0, 150) || defaults[key];
    }
    for (const form of Object.keys(defaults.codes) as WarehouseForm[]) {
      const code = saved.codes?.[form];
      if (typeof code === "string" && code.trim()) defaults.codes[form] = code.trim().slice(0, 64);
    }
  } catch {
    return defaults;
  }
  return defaults;
}

export function saveWarehouseTemplateConfig(tenantId: string, config: WarehouseTemplateConfig) {
  localStorage.setItem(storageKey(tenantId), JSON.stringify(config));
}

export function warehouseToday() {
  return new Intl.DateTimeFormat("sv-SE", { timeZone: "Asia/Ho_Chi_Minh" }).format(new Date());
}

export function valuesList(value: unknown): WarehouseValues[] {
  return Array.isArray(value) ? value.filter((row) => row && typeof row === "object" && !Array.isArray(row)) : [];
}

export function warehouseText(value: unknown): string {
  return typeof value === "string" || typeof value === "number" ? String(value) : "";
}

export function warehouseRecords(kind: WarehouseRecordKind, filters: Record<string, string> = {}) {
  return apiRequest<WarehouseRecord[]>(`/inventory/workflow/${kind}?${new URLSearchParams(filters)}`);
}

export const warehouseRecordPageSize = 250;

export function warehouseRecordCursor(record: WarehouseRecord | undefined): Record<string, string> {
  return record ? { before: record.created_at, before_id: record.id } : {};
}

export async function warehousePreparationRegister(from: string, to: string) {
  const all: WarehouseRecord[] = [];
  while (true) {
    const page = await warehouseRecords("preparation", { from, to, ...warehouseRecordCursor(all.at(-1)) });
    all.push(...page);
    if (page.length < warehouseRecordPageSize) return all.sort((a, b) =>
      a.record_date.localeCompare(b.record_date) || a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id));
  }
}

export function createWarehouseRecord(kind: WarehouseRecordKind, date: string, payload: WarehouseValues, sourceId?: string) {
  return apiRequest<WarehouseRecord>(`/inventory/workflow/${kind}`, {
    method: "POST", body: { record_date: date, payload, source_id: sourceId },
  });
}

export function approveWarehouseRecord(id: string, reduceStock: boolean) {
  return apiRequest<WarehouseRecord>(`/inventory/workflow/records/${encodeURIComponent(id)}/approve`, {
    method: "POST", body: { reduce_stock: reduceStock },
  });
}

export function warehouseLedger(filters: Record<string, string>) {
  return apiRequest<WarehouseValues[]>(`/inventory/warehouse-ledger?${new URLSearchParams(filters)}`);
}

export function warehouseMonthlyReport(year: string, month: string) {
  return apiRequest<WarehouseValues[]>(`/inventory/monthly-report?${new URLSearchParams({ year, month })}`);
}
