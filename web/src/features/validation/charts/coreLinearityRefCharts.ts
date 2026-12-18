import { fmtNum, fmtPct, isRecord } from "../utils";
import { baseFrame, numList, type BuiltChartSpec } from "./chartTypes";

export function buildLinearityRefCharts(
  code: string,
  inputPayload: Record<string, unknown>,
  metrics: Record<string, unknown>,
): BuiltChartSpec[] | null {
  if (code === "EP06_ED2") {
    const rows = Array.isArray(metrics.level_results) ? metrics.level_results.filter(isRecord) : [];
    if (rows.length === 0) return [];
    const labels = rows.map((r) => fmtNum(r.x, 2));
    const xyObs = rows.map((r) => [
      typeof r.x === "number" ? r.x : 0,
      typeof r.mean_y === "number" ? r.mean_y : 0,
    ]);
    const xyPred = rows.map((r) => [
      typeof r.x === "number" ? r.x : 0,
      typeof r.pred_y === "number" ? r.pred_y : 0,
    ]);
    const dlPct = rows.map((r) => (typeof r.dl_pct === "number" ? r.dl_pct : 0));
    const adl =
      isRecord(inputPayload.adl) && typeof inputPayload.adl.adl_pct === "number"
        ? inputPayload.adl.adl_pct
        : 5;

    return [
      {
        id: "ep06-linearity",
        title: "Đường tuyến tính Quan sát vs Dự đoán WLS",
        ariaLabel: "Biểu đồ tuyến tính giá trị quan sát so với dự đoán WLS",
        tableHeaders: ["Mức X", "Quan sát TB", "Dự đoán WLS", "%DL"],
        tableRows: rows.map((r, i) => ({
          label: labels[i],
          colA: fmtNum(r.mean_y, 3),
          colB: fmtNum(r.pred_y, 3),
          colC: fmtPct(r.dl_pct),
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          tooltip: { trigger: "item", confine: true },
          legend: { top: 4, type: "scroll", data: ["TB Quan sát", "Dự đoán WLS"] },
          xAxis: { type: "value", name: "X", scale: true },
          yAxis: {
            type: "value",
            scale: true,
            splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } },
          },
          series: [
            {
              name: "TB Quan sát",
              type: "scatter",
              symbolSize: 9,
              data: xyObs,
              itemStyle: { color: "#0f4c81" },
            },
            {
              name: "Dự đoán WLS",
              type: "line",
              showSymbol: false,
              data: xyPred,
              lineStyle: { color: "#16a34a", width: 2 },
              itemStyle: { color: "#16a34a" },
            },
          ],
        }),
      },
      {
        id: "ep06-dl",
        title: `Sai lệch tuyến tính (%DL) so với ±ADL (${adl}%)`,
        ariaLabel: "Biểu đồ phần trăm sai lệch tuyến tính so với giới hạn ADL",
        tableHeaders: ["Mức X", "%DL", "Ngưỡng ADL", "Trạng thái"],
        tableRows: rows.map((r, i) => ({
          label: labels[i],
          colA: fmtPct(r.dl_pct),
          colB: `±${adl}%`,
          colC: r.pass === true ? "Đạt" : "Vượt ADL",
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          legend: { top: 4, type: "scroll", data: ["%DL"] },
          xAxis: { type: "category", data: labels },
          yAxis: {
            type: "value",
            name: "%",
            splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } },
          },
          series: [
            {
              name: "%DL",
              type: "bar",
              barMaxWidth: 36,
              data: dlPct.map((val, idx) => ({
                value: Number(val.toFixed(3)),
                itemStyle: { color: rows[idx]?.pass === false ? "#dc2626" : "#0f4c81" },
              })),
              markLine: {
                silent: true,
                symbol: ["none", "none"],
                data: [
                  { yAxis: adl, lineStyle: { color: "#dc2626", type: "dashed" } },
                  { yAxis: -adl, lineStyle: { color: "#dc2626", type: "dashed" } },
                ],
              },
            },
          ],
        }),
      },
    ];
  }

  if (code === "EP28_A3C") {
    const vals = numList(inputPayload.values);
    if (vals.length === 0) return [];
    const sorted = [...vals].sort((a, b) => a - b);
    const lower =
      typeof metrics.lower_limit === "number"
        ? metrics.lower_limit
        : typeof inputPayload.claimed_lower === "number"
          ? inputPayload.claimed_lower
          : undefined;
    const upper =
      typeof metrics.upper_limit === "number"
        ? metrics.upper_limit
        : typeof inputPayload.claimed_upper === "number"
          ? inputPayload.claimed_upper
          : undefined;
    const markData: Array<{
      yAxis: number;
      name: string;
      lineStyle: { color: string; type: "dashed" };
    }> = [];
    if (lower !== undefined) {
      markData.push({ yAxis: lower, name: "Cận dưới L", lineStyle: { color: "#dc2626", type: "dashed" } });
    }
    if (upper !== undefined) {
      markData.push({ yAxis: upper, name: "Cận trên U", lineStyle: { color: "#dc2626", type: "dashed" } });
    }

    const isOutside = (v: number) =>
      (lower !== undefined && v < lower) || (upper !== undefined && v > upper);

    return [
      {
        id: "ep28-dot",
        title: "Dot Plot phân bố giá trị tham chiếu so với khoảng [L, U]",
        ariaLabel: "Biểu đồ phân bố điểm giá trị tham chiếu so với cận dưới và cận trên",
        tableHeaders: ["Thứ tự", "Giá trị", "Cận dưới L", "Cận trên U"],
        tableRows: sorted.slice(0, 40).map((v, i) => ({
          label: `Mẫu #${i + 1}`,
          colA: fmtNum(v, 3),
          colB: fmtNum(lower, 3),
          colC: fmtNum(upper, 3),
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          tooltip: { trigger: "item", confine: true },
          legend: { top: 4, type: "scroll", data: ["Trong khoảng", "Ngoài khoảng"] },
          xAxis: { type: "value", name: "Hạng", min: 1, max: sorted.length },
          yAxis: {
            type: "value",
            scale: true,
            splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } },
          },
          series: [
            {
              name: "Trong khoảng",
              type: "scatter",
              symbolSize: 8,
              data: sorted
                .map((v, i) => (!isOutside(v) ? [i + 1, v] : null))
                .filter((p): p is [number, number] => p !== null),
              itemStyle: { color: "#0f4c81" },
              markLine:
                markData.length > 0
                  ? { silent: true, symbol: ["none", "none"], data: markData }
                  : undefined,
            },
            {
              name: "Ngoài khoảng",
              type: "scatter",
              symbolSize: 9,
              data: sorted
                .map((v, i) => (isOutside(v) ? [i + 1, v] : null))
                .filter((p): p is [number, number] => p !== null),
              itemStyle: { color: "#dc2626" },
            },
          ],
        }),
      },
    ];
  }

  return null;
}
