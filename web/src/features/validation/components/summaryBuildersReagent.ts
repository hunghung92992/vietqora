import type { SummaryTableSpec } from "./summaryBuilders";
import { fmtNum, fmtPct, isRecord } from "../utils";

const headers: SummaryTableSpec["headers"] = ["Chỉ số", "Kết quả chính", "Khoảng / ngưỡng", "Thông tin bổ sung", "Kết luận"];
const row = (label: string, metricA: string, metricB: string, metricC: string, status = "—") => ({ label, metricA, metricB, metricC, status });
const table = (rows: SummaryTableSpec["rows"]): SummaryTableSpec => ({ headers, rows });
const list = (raw: unknown): unknown[] => Array.isArray(raw) ? raw : [];

export function buildReagentSummary(code: string, m: Record<string, unknown>, input: Record<string, unknown> = {}): SummaryTableSpec | null {
  if (code === "EP35_EP25_SAMPLE") {
    if ("slope" in m) return table([row("Ổn định mẫu", m.is_unbounded === true ? "Không giới hạn" : `${fmtNum(m.estimated_stability_hours, 2)} giờ`, `Mục tiêu ${fmtNum(m.target_hours, 2)} giờ`, `Độ trôi ${fmtNum(m.slope, 5)}/giờ`)]);
    if ("max_abs_diff" in m || "mean_diff" in m) return table([row("Tương đương ống mẫu", `Bias ${fmtNum(m.mean_diff, 4)}`, Array.isArray(m.ci95) ? `95% CI [${fmtNum(m.ci95[0], 3)}, ${fmtNum(m.ci95[1], 3)}]` : "—", `Bias tương đối ${fmtPct(m.mean_diff_pct)}`)]);
    return table([]);
  }
  if (code === "REAGENT_EP26_LOT") return table(list(m.levels).filter(isRecord).flatMap((x, i) => [row(`Mức ${i + 1}`, `TB lô cũ ${fmtNum(x.mean_current, 3)}`, `TB lô mới ${fmtNum(x.mean_new, 3)}`, `Δ ${fmtNum(x.mean_diff, 3)} · SD ${fmtNum(x.sd_diff, 3)}`, x.passes === true ? "Đạt CD/RL" : "Vượt giới hạn"), row(`Tỷ lệ trong CD — mức ${i + 1}`, fmtPct(x.within_cd_rate_pct), `CD ${fmtNum(x.critical_difference, 3)}`, `RL ${fmtNum(x.rejection_limit, 3)}`)]));
  if (code === "REAGENT_EP12_RAPID") { const ci = list(m.wilson_ci_pct); const interval = (index: number) => Array.isArray(ci[index]) ? ci[index] as number[] : []; return table([row("PPA", fmtPct(m.ppa_pct), `Wilson 95% [${fmtPct(interval(0)[0])}, ${fmtPct(interval(0)[1])}]`, "TP / (TP + FN)"), row("NPA", fmtPct(m.npa_pct), `Wilson 95% [${fmtPct(interval(1)[0])}, ${fmtPct(interval(1)[1])}]`, "TN / (TN + FP)"), row("OPA & Invalid", fmtPct(m.opa_pct), `Wilson 95% [${fmtPct(interval(2)[0])}, ${fmtPct(interval(2)[1])}]`, `Kappa ${fmtNum(m.kappa, 3)} · Invalid ${fmtPct(m.invalid_rate_pct)}`)]); }
  if (code === "REAGENT_EP25_STABILITY") {
    if (!("slope" in m)) return table([]);
    return table([row("Ổn định hóa chất", m.is_unbounded === true ? "Không giới hạn" : `${fmtNum(m.estimated_stability_days, 2)} ngày`, `Công bố ${fmtNum(m.claimed_days, 2)} ngày`, `Hệ số dốc ${fmtNum(m.slope, 5)}/ngày`), row("Hồi quy", `Intercept ${fmtNum(m.intercept, 3)}`, `SE dốc ${fmtNum(m.se_slope, 5)}`, `p ${fmtNum(m.p_value, 4)} · df ${fmtNum(m.degrees_of_freedom, 0)}`)]);
  }
  if (code === "REAGENT_ISO11133_MEDIA") return table(list(m.productivity_tests).filter(isRecord).map((x, i) => row(`Phép thử ${i + 1}`, `PR ${fmtNum(x.productivity_ratio, 3)}`, `Tối thiểu ${fmtNum(x.minimum_pr, 3)}`, `SF ${fmtNum(x.selectivity_factor, 3)} · ${x.selective === true ? "chọn lọc" : "không chọn lọc"}`, x.passes === true ? "Đạt" : "Không đạt")).concat([row("Vô khuẩn", String(m.sterility_colonies ?? 0), "Yêu cầu 0 khuẩn lạc", "Đặc hiệu", m.sterility_passed === true ? "Đạt" : "Không đạt")]));
  if (code === "REAGENT_M100_AST") return table([row(String(m.mode ?? input.mode ?? "AST"), `${String(m.within_range_count ?? 0)} trong dải`, `Dải ${fmtNum(input.qc_min, 2)}–${fmtNum(input.qc_max, 2)}`, `Ngoài dải ${String(m.outside_range_count ?? 0)} (${fmtPct(m.within_range_pct)})`, `Cho phép ${String(m.allowed_outside_count ?? 0)} ngoài dải`)]);
  if (code === "REAGENT_MM03_PCR") { const efficiency = typeof m.efficiency_pct === "number" ? m.efficiency_pct : null; const ntcPositive = Number(m.ntc_positive_count ?? 0); const passes = efficiency !== null && efficiency >= 90 && efficiency <= 110 && typeof m.r_squared === "number" && m.r_squared >= 0.98 && m.repeatability_pass === true && ntcPositive === 0 && typeof m.lod_hit_rate_pct === "number" && m.lod_hit_rate_pct >= 95; const lodState = typeof m.lod_hit_rate_pct === "number" ? `${fmtPct(m.lod_hit_rate_pct)} tại LoD` : "Chưa tính LoD"; const ntcState = ntcPositive === 0 ? "NTC âm tính" : `NTC dương tính ${ntcPositive}`; return table([row("Hiệu suất PCR", fmtPct(m.efficiency_pct), `R² ${fmtNum(m.r_squared, 4)}`, `Độ dốc ${fmtNum(m.slope, 4)}`, efficiency !== null && efficiency >= 90 && efficiency <= 110 && Number(m.r_squared) >= 0.98 ? "Đạt" : "Không đạt"), row("Độ lặp Ct", `TB ${fmtNum(m.mean_ct, 3)}`, `SD ${fmtNum(m.sd_ct, 4)}`, `CV ${fmtPct(m.cv_ct_pct)}`, m.repeatability_pass === true ? "Đạt" : "Không đạt"), row("LoD & NTC", lodState, `${String(input.lod_hits ?? "—")}/${String(m.lod_total ?? "—")} phát hiện`, ntcState, passes ? "Đạt" : "Cần rà soát")]); }
  return null;
}
