import { fmtNum, isRecord } from "../utils";
import { baseFrame, numList, type BuiltChartSpec } from "./chartTypes";

type Point = { time: number; value: number };

function makeStabilityChart(code: string, metrics: Record<string, unknown>, points: Point[], limit: number): BuiltChartSpec | null {
  const validPoints = points.filter((point) => Number.isFinite(point.time) && Number.isFinite(point.value));
  if (validPoints.length === 0) return null;
  const minTime = Math.min(...validPoints.map((point) => point.time));
  const maxTime = Math.max(...validPoints.map((point) => point.time));
  const slope = metrics.slope; const intercept = metrics.intercept;
  if (typeof slope !== "number" || !Number.isFinite(slope) || typeof intercept !== "number" || !Number.isFinite(intercept) || !Number.isFinite(limit)) return null;
  const line = [{ time: minTime, value: intercept + slope * minTime }, { time: maxTime, value: intercept + slope * maxTime }];
  const upper = [{ time: minTime, value: intercept + limit }, { time: maxTime, value: intercept + limit }];
  const lower = [{ time: minTime, value: intercept - limit }, { time: maxTime, value: intercept - limit }];
  if (![...line, ...upper, ...lower].every((point) => Number.isFinite(point.value))) return null;
  const stabilitySeries = metrics.is_unbounded === true ? [] : [
    { type: "line" as const, name: "Giới hạn trôi +", data: upper.map((point) => [point.time, point.value]), showSymbol: false, lineStyle: { color: "#d97706", type: "dashed" as const } },
    { type: "line" as const, name: "Giới hạn trôi −", data: lower.map((point) => [point.time, point.value]), showSymbol: false, lineStyle: { color: "#d97706", type: "dashed" as const } },
  ];
  return {
    id: `${code.toLowerCase()}-stability`, title: "Hồi quy ổn định theo thời gian", ariaLabel: "Đường hồi quy kết quả theo thời gian",
    tableHeaders: ["Thời gian", "Kết quả", "Hồi quy", "Giới hạn trôi"],
    tableRows: validPoints.map((point) => ({ label: fmtNum(point.time, 2), colA: fmtNum(point.value, 3), colB: fmtNum(intercept + slope * point.time, 3), colC: metrics.is_unbounded === true ? "Không giới hạn" : `±${fmtNum(limit, 3)}` })),
    buildOption: (compact, reduced) => ({ ...baseFrame(compact, reduced), xAxis: { type: "value", name: code === "EP35_EP25_SAMPLE" ? "Thời gian (giờ)" : "Thời gian (ngày)" }, yAxis: { type: "value", name: "Kết quả" }, series: [{ type: "scatter", name: "Số đo", data: validPoints.map((point) => [point.time, point.value]), itemStyle: { color: "#0f4c81" } }, { type: "line", name: "Hồi quy", data: line.map((point) => [point.time, point.value]), showSymbol: false, lineStyle: { color: "#16a34a", width: 2 } }, ...stabilitySeries] }),
  };
}

function stabilityPoints(input: Record<string, unknown>, timeKey: string): Point[] {
  return (Array.isArray(input.timepoints) ? input.timepoints.filter(isRecord) : []).flatMap((point) => numList(point.values).map((value) => ({ time: Number(point[timeKey]), value })));
}

function pcrChart(input: Record<string, unknown>, metrics: Record<string, unknown>): BuiltChartSpec {
  const standards = (Array.isArray(input.standard_curve) ? input.standard_curve.filter(isRecord) : []).flatMap((level) => numList(level.ct_values).map((ct) => [Number(level.log10_copies), ct] as [number, number])).filter((point) => point.every(Number.isFinite));
  const slope = metrics.slope; const intercept = metrics.intercept;
  const line = typeof slope === "number" && Number.isFinite(slope) && typeof intercept === "number" && Number.isFinite(intercept) && standards.length > 0
    ? [[Math.min(...standards.map((point) => point[0])), intercept + slope * Math.min(...standards.map((point) => point[0]))], [Math.max(...standards.map((point) => point[0])), intercept + slope * Math.max(...standards.map((point) => point[0]))]].filter((point) => point.every(Number.isFinite))
    : [];
  return {
    id: "mm03-standard-curve", title: "Đường chuẩn PCR", ariaLabel: "Đường chuẩn PCR biểu diễn Ct theo log10 số bản sao",
    tableHeaders: ["log₁₀ bản sao", "Ct", "Độ dốc", "R²"],
    tableRows: standards.map((point) => ({ label: fmtNum(point[0], 2), colA: fmtNum(point[1], 3), colB: fmtNum(metrics.slope, 4), colC: fmtNum(metrics.r_squared, 4) })),
    buildOption: (compact, reduced) => ({ ...baseFrame(compact, reduced), xAxis: { type: "value", name: "log₁₀ bản sao" }, yAxis: { type: "value", name: "Ct", inverse: true }, series: [{ type: "scatter", name: "Ct quan sát", data: standards, itemStyle: { color: "#0f4c81" } }, { type: "line", name: "Hồi quy", data: line, showSymbol: false, lineStyle: { color: "#16a34a", width: 2 } }] }),
  };
}

function m100Chart(input: Record<string, unknown>): BuiltChartSpec {
  const values = numList(input.observed_values); const lower = Number(input.qc_min); const upper = Number(input.qc_max);
  const lines = Number.isFinite(lower) && Number.isFinite(upper) ? [{ yAxis: lower, name: "QC min", lineStyle: { color: "#d97706", type: "dashed" as const } }, { yAxis: upper, name: "QC max", lineStyle: { color: "#d97706", type: "dashed" as const } }] : [];
  return {
    id: "m100-atcc-qc", title: "Kiểm soát chất lượng chủng ATCC", ariaLabel: "Các điểm đo ATCC và cận dưới cận trên dải QC",
    tableHeaders: ["Lần đo", "Giá trị", "Cận dưới", "Cận trên"],
    tableRows: values.map((value, index) => ({ label: `Lần ${index + 1}`, colA: fmtNum(value, 3), colB: fmtNum(lower, 3), colC: fmtNum(upper, 3) })),
    buildOption: (compact, reduced) => ({ ...baseFrame(compact, reduced), xAxis: { type: "value", min: 0, max: Math.max(values.length, 1) + 1, name: "Lần đo" }, yAxis: { type: "value", name: input.mode === "MIC" ? "MIC" : "Đường kính (mm)" }, series: [{ type: "scatter", name: "Giá trị ATCC", data: values.map((value, index) => [index + 1, value]), itemStyle: { color: "#0f4c81" }, markLine: lines.length ? { symbol: ["none", "none"], data: lines } : undefined }] }),
  };
}

export function buildExtendedGroupCChart(code: string, input: Record<string, unknown>, metrics: Record<string, unknown>): BuiltChartSpec | null {
  if (code === "EP35_EP25_SAMPLE" && "slope" in metrics) return makeStabilityChart(code, metrics, stabilityPoints(input, "time_hours"), Number(input.max_drift));
  if (code === "EP35_EP25_SAMPLE" && "max_abs_diff" in metrics) return null;
  if (code === "REAGENT_EP25_STABILITY" && "slope" in metrics) return makeStabilityChart(code, metrics, stabilityPoints(input, "elapsed_days"), Number(input.drift_limit));
  if (code === "REAGENT_MM03_PCR") return pcrChart(input, metrics);
  if (code === "REAGENT_M100_AST") return m100Chart(input);
  return null;
}
