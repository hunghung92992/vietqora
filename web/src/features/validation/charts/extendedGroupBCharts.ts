import { fmtNum, fmtPct, isRecord } from "../utils";
import { baseFrame, numList, type BuiltChartSpec } from "./chartTypes";

function ciLabel(raw: unknown): string {
  if (!Array.isArray(raw) || raw.length < 2 || typeof raw[0] !== "number" || typeof raw[1] !== "number") return "—";
  return `[${fmtNum(raw[0], 4)}, ${fmtNum(raw[1], 4)}]`;
}

function ep05Chart(m: Record<string, unknown>): BuiltChartSpec {
  const names = ["s_r", "s_run", "s_day", "s_wl"];
  const values = names.map((name) => typeof m[name] === "number" ? m[name] as number : 0);
  const variances = values.map((value) => value * value);
  return {
    id: "ep05-variance", title: "Thành phần phương sai độ chụm",
    ariaLabel: "Biểu đồ cột phương sai độ chụm",
    tableHeaders: ["Thành phần", "Độ lệch chuẩn", "Phương sai", "95% CI"],
    tableRows: names.map((name, index) => ({ label: name, colA: fmtNum(values[index], 4), colB: fmtNum(variances[index], 6), colC: name === "s_r" ? ciLabel(m.ci95_s_r) : name === "s_wl" ? ciLabel(m.ci95_s_wl) : "—" })),
    buildOption: (compact, reduced) => ({ ...baseFrame(compact, reduced), xAxis: { type: "category", data: names }, yAxis: { type: "value", min: 0, name: "Phương sai" }, series: [{ type: "bar", name: "Thành phần phương sai", data: variances, itemStyle: { color: "#0f4c81" }, barMaxWidth: 44 }] }),
  };
}

function rocChart(m: Record<string, unknown>): BuiltChartSpec {
  const rawPoints = Array.isArray(m.points) ? m.points.filter(isRecord) : [];
  const points = rawPoints.map((point) => [Number(point.fpr), Number(point.sensitivity)] as [number, number]).filter((point) => point.every(Number.isFinite));
  const threshold = typeof m.optimal_threshold === "number" ? m.optimal_threshold : null;
  const optimal = rawPoints.find((point) => point.threshold === threshold && Number.isFinite(Number(point.fpr)) && Number.isFinite(Number(point.sensitivity)));
  return {
    id: "ep24-roc", title: "Đường cong ROC", ariaLabel: "Đường cong ROC với điểm Youden tối ưu",
    tableHeaders: ["Điểm", "FPR", "Độ nhạy", "Ngưỡng"],
    tableRows: rawPoints.slice(0, 50).map((point, index) => ({ label: index === 0 ? "ROC" : `Điểm ${index + 1}`, colA: fmtNum(point.fpr, 3), colB: fmtPct(Number(point.sensitivity) * 100), colC: fmtNum(point.threshold, 3) })),
    buildOption: (compact, reduced) => ({ ...baseFrame(compact, reduced), xAxis: { type: "value", min: 0, max: 1, name: "FPR" }, yAxis: { type: "value", min: 0, max: 1, name: "Độ nhạy" }, series: [{ type: "line", name: "ROC", data: points, showSymbol: false, lineStyle: { color: "#0f4c81", width: 2 }, markPoint: optimal ? { data: [{ coord: [Number(optimal.fpr), Number(optimal.sensitivity)], name: `Youden ${fmtNum(threshold, 2)}` }], itemStyle: { color: "#d97706" } } : undefined }, { type: "line", name: "Tham chiếu y = x", data: [[0, 0], [1, 1]], symbol: "none", lineStyle: { color: "#64748b", type: "dashed" } }] }),
  };
}

function relativeErrorChart(input: Record<string, unknown>): BuiltChartSpec {
  const reference = numList(input.reference); const candidate = numList(input.candidate);
  const diffs = reference.slice(0, Math.min(reference.length, candidate.length)).map((value, index) => value === 0 ? 0 : (candidate[index] - value) / value * 100).filter(Number.isFinite);
  const tea = typeof input.tea_pct === "number" && Number.isFinite(input.tea_pct) ? input.tea_pct : 0;
  const sorted = [...diffs].sort((a, b) => a - b);
  const median = sorted.length ? (sorted[Math.floor((sorted.length - 1) / 2)] + sorted[Math.ceil((sorted.length - 1) / 2)]) / 2 : 0;
  return {
    id: "ep21-relative-error", title: "Phân bố sai khác tương đối & dải TEa", ariaLabel: "Phân bố sai khác phần trăm và giới hạn TEa",
    tableHeaders: ["Phân vị", "Sai khác (%)", "+TEa (%)", "−TEa (%)"],
    tableRows: sorted.slice(0, 80).map((value, index) => ({ label: `P${Math.round((index + 1) / Math.max(sorted.length, 1) * 100)}`, colA: fmtPct(value), colB: fmtPct(tea), colC: fmtPct(-tea) })),
    buildOption: (compact, reduced) => ({ ...baseFrame(compact, reduced), xAxis: { type: "category", data: sorted.map((_, index) => String(index + 1)), axisLabel: { show: !compact, interval: "auto" } }, yAxis: { type: "value", name: "Sai khác (%)" }, series: [{ type: "line", name: "Phân bố sai khác", data: sorted, showSymbol: false, lineStyle: { color: "#0f4c81", width: 2 }, markLine: { symbol: ["none", "none"], data: [{ yAxis: median, name: "Trung vị", lineStyle: { color: "#16a34a", type: "dotted" } }, { yAxis: tea, name: "+TEa", lineStyle: { color: "#dc2626", type: "dashed" } }, { yAxis: -tea, name: "−TEa", lineStyle: { color: "#dc2626", type: "dashed" } }] } }] }),
  };
}

function dilutionChart(input: Record<string, unknown>, m: Record<string, unknown>): BuiltChartSpec {
  const levels = Array.isArray(m.levels) ? m.levels.filter(isRecord) : [];
  const bias = typeof input.allowable_bias_pct === "number" ? input.allowable_bias_pct : 0;
  const recovery = levels.map((level) => typeof level.recovery_pct === "number" ? level.recovery_pct : Number.NaN);
  return {
    id: "ep34-recovery", title: "Độ thu hồi theo hệ số pha loãng", ariaLabel: "Biểu đồ phần trăm thu hồi theo hệ số pha loãng",
    tableHeaders: ["Hệ số pha loãng", "Recovery (%)", "Giới hạn dưới", "Giới hạn trên"],
    tableRows: levels.map((level) => ({ label: `${fmtNum(level.factor, 2)}×`, colA: fmtPct(level.recovery_pct), colB: fmtPct(100 - bias), colC: fmtPct(100 + bias) })),
    buildOption: (compact, reduced) => ({ ...baseFrame(compact, reduced), xAxis: { type: "category", data: levels.map((level) => `${fmtNum(level.factor, 2)}×`) }, yAxis: { type: "value", name: "Recovery (%)" }, series: [{ type: "bar", name: "Recovery", data: recovery, itemStyle: { color: "#0f4c81" }, markLine: { symbol: ["none", "none"], data: [{ yAxis: 100 - bias, name: "−Bias", lineStyle: { color: "#d97706", type: "dashed" } }, { yAxis: 100 + bias, name: "+Bias", lineStyle: { color: "#d97706", type: "dashed" } }] } }] }),
  };
}

export function buildExtendedGroupBChart(code: string, input: Record<string, unknown>, metrics: Record<string, unknown>): BuiltChartSpec | null {
  if (code === "EP05_A3") return ep05Chart(metrics);
  if (code === "EP24_A2") return rocChart(metrics);
  if (code === "EP21_ED2") return relativeErrorChart(input);
  if (code === "EP34_DILUTION") return dilutionChart(input, metrics);
  return null;
}
