import { apiRequest, type RequestOptions } from "@/lib/api";
import type { MeTenantDetail, WarehouseGroup } from "@/lib/types";

export const criteriaLabels = [
  "Quy cách phù hợp yêu cầu", "Thời gian giao hàng", "Bảo quản, vận chuyển hàng hóa (chuỗi cung ứng lạnh)",
  "Cung cấp đủ số lượng yêu cầu", "Cung ứng không gián đoạn dịch vụ",
  "Khắc phục khi có sự cố", "Chất lượng và hạn dùng",
];

export const recommendations = {
  CONTINUE: "Tiếp tục hợp đồng", REMIND: "Nhắc nhở khắc phục", STOP: "Đề xuất dừng hợp đồng",
};

export const formTitles = {
  "BM.01": "Bảng dự trù HCSP & VTTH",
  "BM.02": "Danh sách nhà cung cấp",
  "BM.03": "Danh mục hàng hóa",
  "BM.04": "Phiếu phản hồi nhà cung cấp",
  "BM.05": "Phiếu đánh giá nhà cung cấp",
  "KH.01": "Kế hoạch dự trù mua sắm năm",
};

export type ProcurementForm = keyof typeof formTitles;
export const recordForms = { estimate: "BM.01", annual: "KH.01", feedback: "BM.04", evaluation: "BM.05" } as const;
export type RecordKind = keyof typeof recordForms;

export interface SupplierInput {
  name: string;
  address: string;
  phone: string;
  supplied_categories: string;
  support_engineer_name: string;
  support_engineer_phone: string;
  is_active: boolean;
}

export interface Supplier extends SupplierInput {
  id: string;
  updated_at: string;
}

export const supplierFields = {
  name: "Tên nhà cung cấp", address: "Địa chỉ", phone: "Số điện thoại liên hệ",
  supplied_categories: "Loại mặt hàng / dịch vụ", support_engineer_name: "Kỹ sư hỗ trợ",
  support_engineer_phone: "Số điện thoại kỹ sư",
} satisfies Record<Exclude<keyof SupplierInput, "is_active">, string>;

export type SupplierField = keyof typeof supplierFields;
export interface BidFields {
  updated_at: string;
  trade_name: string | null;
  bid_decision: string | null;
  supplier_id: string | null;
  lead_time_months: number | null;
  avg_monthly_usage: number | null;
  warehouse_group: WarehouseGroup | null;
}

export interface CatalogItem extends BidFields {
  id: string;
  sku_code: string;
  name: string;
  unit: string;
  manufacturer: string | null;
  equipment_name: string | null;
  supplier_name: string | null;
  stock: number;
  minimum_stock: number;
  suggested_qty: number;
}

export interface Catalog {
  items: CatalogItem[];
  equipment: { id: string; name: string; model: string | null }[];
}

export interface FailedSource {
  id: string;
  kind: "receipt" | "comparison";
  record_date: string;
  code: string | null;
  lot_number: string | null;
  expiry_date: string | null;
  lines?: { lot_number: string; expiry_date: string; item_name: string }[];
}

export interface Feedback {
  item_category: string;
  lot_and_expiry: string;
  criteria: string[];
  remediation_request: string;
  remediation_deadline: string | null;
}

export interface Evaluation {
  evaluation_year: number;
  supplied_categories: string;
  criteria: { passed: boolean; note: string }[];
  overall_passed: boolean;
  recommendation: keyof typeof recommendations;
  specific_comments: string;
}

export interface EstimateLine {
  item_id: string;
  monthly_needed: number;
  qty: number;
  unit_price?: number | null;
}
export interface Estimate {
  plan_type: "MONTHLY" | "SUPPLEMENTAL";
  period_month: number;
  period_year: number;
  reason: string;
  lines: EstimateLine[];
}
export type SavedEstimateLine = Omit<EstimateLine, "item_id"> & CatalogItem & { total_amount?: string };
export interface SavedEstimate extends Omit<Estimate, "lines"> {
  lines: SavedEstimateLine[];
  total_amount?: string | null;
}

export interface AppendixRow {
  name: string;
  packaging: string;
  model: string;
  manufacturer: string;
  equipment: string;
  specifications: string;
  qty: number;
  note: string;
}

export const appendixLabels = {
  appendix_1: "Phụ lục 1 · Máy / trang thiết bị y tế",
  appendix_2: "Phụ lục 2 · Hóa chất, sinh phẩm",
  appendix_3: "Phụ lục 3 · Vật tư tiêu hao",
};
export type Appendix = keyof typeof appendixLabels;
export interface AnnualPlan extends Record<Appendix, AppendixRow[]> {
  plan_year: number;
  notes: string;
}

type Payloads = { estimate: SavedEstimate; annual: AnnualPlan; feedback: Feedback; evaluation: Evaluation };

export type ProcurementRecord = {
  [K in RecordKind]: {
    id: string;
    kind: K;
    version: number;
    code: string;
    record_date: string;
    supplier_id: string | null;
    source_id: string | null;
    payload: Payloads[K];
  }
}[RecordKind];

export interface TemplateConfig {
  organization: string;
  department: string;
  location: string;
  version: string;
  preparer: string;
  departmentHead: string;
  planningHead: string;
  director: string;
}

export const templateFields: Record<keyof TemplateConfig, string> = {
  organization: "Đơn vị", department: "Khoa / phòng xét nghiệm", location: "Địa danh",
  version: "Phiên bản biểu mẫu", preparer: "Người lập / phản hồi / đánh giá",
  departmentHead: "Trưởng khoa", planningHead: "Phòng kế hoạch nghiệp vụ", director: "Giám đốc",
};

const configKey = (tenantId: string) => "vietqora:mod014:procurement-docx:" + tenantId;

export function getTemplateConfig(tenant: MeTenantDetail): TemplateConfig {
  const defaults: TemplateConfig = {
    organization: tenant.organization_name || tenant.settings_json.hospital_name || tenant.name,
    department: tenant.settings_json.department_name || "",
    location: typeof tenant.settings_json.location_name === "string" ? tenant.settings_json.location_name : "",
    version: "2.0", preparer: "", departmentHead: "", planningHead: "", director: "",
  };
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(configKey(tenant.id)) ?? "{}");
    if (stored && typeof stored === "object") {
      for (const key of Object.keys(defaults) as (keyof TemplateConfig)[]) {
        const value = (stored as Partial<TemplateConfig>)[key];
        if (typeof value === "string") defaults[key] = value;
      }
    }
  } catch {
    // Browser storage can be unavailable. The tenant defaults still apply.
  }
  return defaults;
}

export function saveTemplateConfig(tenantId: string, config: TemplateConfig) {
  localStorage.setItem(configKey(tenantId), JSON.stringify(config));
}

export function procurementRequest<T>(path: string, options?: RequestOptions) {
  return apiRequest<T>("/inventory/procurement/" + path, options);
}

export const todayVn = () => new Intl.DateTimeFormat("sv-SE", {
  timeZone: "Asia/Ho_Chi_Minh", year: "numeric", month: "2-digit", day: "2-digit",
}).format(new Date());

export const quantity = new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 4 });
export const money = new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 2 });

// Monetary amounts from PostgreSQL are exact decimal strings.
export function formatAmount(value: string | null | undefined) {
  if (!value || !/^\d+(?:\.\d{1,2})?$/.test(value)) return "";
  const [whole, fraction] = value.split(".");
  const decimals = fraction?.replace(/0+$/, "");
  return money.format(BigInt(whole)) + (decimals ? "," + decimals : "");
}

export function lineAmountCents(qty: number, price: number) {
  const qtyHundredths = Math.round(qty * 100);
  const priceCents = Math.round(price * 100);
  if (!Number.isSafeInteger(qtyHundredths) || qty < 0 || qty > 9_999_999_999.99
    || !Number.isSafeInteger(priceCents) || price < 0 || price > 999_999_999_999.99) return null;
  return (BigInt(qtyHundredths) * BigInt(priceCents) + 50n) / 100n;
}

export function formatCents(cents: bigint | null) {
  return cents === null ? "" : formatAmount(String(cents / 100n) + "." + String(cents % 100n).padStart(2, "0"));
}

