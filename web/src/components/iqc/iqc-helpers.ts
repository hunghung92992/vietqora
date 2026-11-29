import type {
  IqcAnalyteDto,
  IqcChainDto,
  IqcControlLimitDto,
  IqcInstrumentDto,
  IqcLotDto,
  IqcMaterialDto,
  IqcMethodDto,
  MeasurementPointDto,
} from "@/lib/api";

export function roundHalfUp(value: number, decimals = 2): string {
  if (!Number.isFinite(value)) return "—";
  const factor = 10 ** decimals;
  const sign = value < 0 ? -1 : 1;
  const rounded = (Math.floor(Math.abs(value) * factor + 0.5 + 1e-12) / factor) * sign;
  const normalized = Object.is(rounded, -0) ? 0 : rounded;
  return normalized.toFixed(decimals);
}

export function escapeHtml(input: string): string {
  return input
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

export function todayIsoDate(): string {
  const now = new Date();
  const yyyy = now.getFullYear();
  const mm = String(now.getMonth() + 1).padStart(2, "0");
  const dd = String(now.getDate()).padStart(2, "0");
  return `${yyyy}-${mm}-${dd}`;
}

export function daysAgoIsoDate(days: number): string {
  const d = new Date();
  d.setDate(d.getDate() - days);
  const yyyy = d.getFullYear();
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  return `${yyyy}-${mm}-${dd}`;
}

export interface LotExpiryInfo {
  variant: "success" | "warning" | "destructive";
  daysRemaining: number;
  effectiveDate: string;
  label: string;
  isOpenExpiry: boolean;
}

/**
 * Cảnh báo hạn sử dụng 3 màu theo WEB_SPEC MOD-003:
 * > 30 ngày: Xanh (success) | 1–30 ngày: Vàng (warning) | <= 0 ngày: Đỏ (destructive).
 */
export function getLotExpiryInfo(lot: IqcLotDto): LotExpiryInfo {
  const isOpenExpiry = Boolean(lot.open_expiry_date);
  const effectiveDate = lot.open_expiry_date ?? lot.closed_expiry_date;

  const today = new Date(`${todayIsoDate()}T00:00:00`);
  const expiry = new Date(`${effectiveDate}T00:00:00`);
  const daysRemaining = Math.floor((expiry.getTime() - today.getTime()) / 86_400_000);

  if (daysRemaining <= 0) {
    return {
      variant: "destructive",
      daysRemaining,
      effectiveDate,
      label: `Hết hạn (${effectiveDate})`,
      isOpenExpiry,
    };
  }
  if (daysRemaining <= 30) {
    return {
      variant: "warning",
      daysRemaining,
      effectiveDate,
      label: `Còn ${daysRemaining} ngày (${effectiveDate})`,
      isOpenExpiry,
    };
  }
  return {
    variant: "success",
    daysRemaining,
    effectiveDate,
    label: `Còn ${daysRemaining} ngày (${effectiveDate})`,
    isOpenExpiry,
  };
}

export function formatChainLabel(
  chain: IqcChainDto,
  analyteMap: Map<string, IqcAnalyteDto>,
  instrumentMap: Map<string, IqcInstrumentDto>,
  methodMap: Map<string, IqcMethodDto>,
  materialMap: Map<string, IqcMaterialDto>,
): string {
  const analyte = analyteMap.get(chain.analyte_id);
  const instrument = instrumentMap.get(chain.instrument_id);
  const method = methodMap.get(chain.method_id);
  const material = materialMap.get(chain.qc_material_id);

  const parts = [
    analyte ? `${analyte.code} (${analyte.name})` : chain.analyte_id.slice(0, 8),
    instrument ? instrument.name : chain.instrument_id.slice(0, 8),
    method ? method.name : null,
    material ? material.name : null,
  ].filter(Boolean);

  return parts.join(" · ");
}

export function findActiveControlLimit(
  limits: IqcControlLimitDto[],
  lotId: string | undefined,
  levelNo: number | undefined,
): IqcControlLimitDto | null {
  if (limits.length === 0) return null;
  const filtered = limits.filter((lim) => {
    if (lotId && lim.lot_id !== lotId) return false;
    if (levelNo !== undefined && lim.level_no !== levelNo) return false;
    return true;
  });
  if (filtered.length === 0) return null;
  return (
    filtered.find((lim) => lim.status === "EFFECTIVE") ??
    filtered[0]
  );
}

export const DEMO_CHAIN_INFO = {
  analyteName: "Glucose (Mô phỏng CLSI C24)",
  unit: "mmol/L",
  instrumentName: "Cobas c503 #01",
  methodName: "Hexokinase (UV)",
  lotCode: "QC-GLU-26A",
  mean: 5.5,
  sd: 0.11,
};

export const DEMO_MEASUREMENTS: MeasurementPointDto[] = [
  { id: "demo-01", run_id: "r1", run_date: "2026-11-10", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.48, sdi: -0.18, plot_sdi: -0.18, is_excluded_from_stats: false, eval_status: "PASS", rules: [], corrective_note: null },
  { id: "demo-02", run_id: "r2", run_date: "2026-11-11", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.54, sdi: 0.36, plot_sdi: 0.36, is_excluded_from_stats: false, eval_status: "PASS", rules: [], corrective_note: null },
  { id: "demo-03", run_id: "r3", run_date: "2026-11-12", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.42, sdi: -0.73, plot_sdi: -0.73, is_excluded_from_stats: false, eval_status: "PASS", rules: [], corrective_note: null },
  { id: "demo-04", run_id: "r4", run_date: "2026-11-13", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.61, sdi: 1.0, plot_sdi: 1.0, is_excluded_from_stats: false, eval_status: "PASS", rules: [], corrective_note: null },
  { id: "demo-05", run_id: "r5", run_date: "2026-11-14", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.39, sdi: -1.0, plot_sdi: -1.0, is_excluded_from_stats: false, eval_status: "PASS", rules: [], corrective_note: null },
  { id: "demo-06", run_id: "r6", run_date: "2026-11-15", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.75, sdi: 2.27, plot_sdi: 2.27, is_excluded_from_stats: false, eval_status: "WARNING", rules: ["1_2s"], corrective_note: "Theo dõi lượt kế tiếp." },
  { id: "demo-07", run_id: "r7", run_date: "2026-11-16", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.77, sdi: 2.45, plot_sdi: 2.45, is_excluded_from_stats: false, eval_status: "REJECTION", rules: ["2_2s"], corrective_note: "Đã hiệu chuẩn lại máy và thay lọ hóa chất mới." },
  { id: "demo-08", run_id: "r8", run_date: "2026-11-17", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.49, sdi: -0.09, plot_sdi: -0.09, is_excluded_from_stats: false, eval_status: "PASS", rules: [], corrective_note: null },
  { id: "demo-09", run_id: "r9", run_date: "2026-11-18", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.87, sdi: 3.36, plot_sdi: 3.36, is_excluded_from_stats: false, eval_status: "REJECTION", rules: ["1_3s"], corrective_note: null },
  { id: "demo-10", run_id: "r10", run_date: "2026-11-19", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.51, sdi: 0.09, plot_sdi: 0.09, is_excluded_from_stats: false, eval_status: "PASS", rules: [], corrective_note: null },
  { id: "demo-11", run_id: "r11", run_date: "2026-11-20", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.46, sdi: -0.36, plot_sdi: -0.36, is_excluded_from_stats: false, eval_status: "PASS", rules: [], corrective_note: null },
  { id: "demo-12", run_id: "r12", run_date: "2026-11-21", run_index: 1, lot_id: "l1", lot_code: "QC-GLU-26A", level_no: 1, measured_value: 5.55, sdi: 0.45, plot_sdi: 0.45, is_excluded_from_stats: false, eval_status: "PASS", rules: [], corrective_note: null },
];
