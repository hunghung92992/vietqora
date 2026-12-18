import { fmtNum, fmtPct, isRecord } from "../utils";
import { baseFrame, numList, type BuiltChartSpec } from "./chartTypes";

export function buildDetectionCompareCharts(
  code: string,
  inputPayload: Record<string, unknown>,
  metrics: Record<string, unknown>,
): BuiltChartSpec[] | null {
  if (code === "EP17_A2") {
    const detIn = isRecord(inputPayload.detection) ? inputPayload.detection : {};
    const det = isRecord(metrics.detection) ? metrics.detection : {};
    const loq = isRecord(metrics.loq) ? metrics.loq : null;
    const blanks = numList(detIn.blank_values);
    const lowsRaw = Array.isArray(detIn.low_samples) ? detIn.low_samples.filter(isRecord) : [];
    const lows = lowsRaw.flatMap((s) => numList(s.values));
    if (blanks.length === 0 && lows.length === 0) return [];
    const lob = typeof det.lob === "number" ? det.lob : undefined;
    const lod = typeof det.lod === "number" ? det.lod : undefined;
    const loqVal = loq && typeof loq.verified_loq === "number" ? loq.verified_loq : undefined;
    const lines: Array<{ yAxis: number; name: string; lineStyle: { color: string; type: "dashed" } }> = [];
    if (lob !== undefined) lines.push({ yAxis: lob, name: "LoB", lineStyle: { color: "#d97706", type: "dashed" } });
    if (lod !== undefined) lines.push({ yAxis: lod, name: "LoD", lineStyle: { color: "#dc2626", type: "dashed" } });
    if (loqVal !== undefined) lines.push({ yAxis: loqVal, name: "LoQ", lineStyle: { color: "#6d28d9", type: "dashed" } });

    return [
      {
        id: "ep17-dist",
        title: "Phân bố Mẫu trắng vs Mẫu nồng độ thấp (LoB / LoD / LoQ)",
        ariaLabel: "Biểu đồ phân bố mẫu trắng và mẫu nồng độ thấp so với LoB, LoD, LoQ",
        tableHeaders: ["Nhóm", "Số điểm", "Giá trị TB", "Ngưỡng chuẩn"],
        tableRows: [
          {
            label: "Mẫu trắng (Blank)",
            colA: String(blanks.length),
            colB: fmtNum(blanks.reduce((a, b) => a + b, 0) / Math.max(1, blanks.length), 4),
            colC: `LoB = ${fmtNum(lob, 4)}`,
          },
          {
            label: "Mẫu thấp (Low)",
            colA: String(lows.length),
            colB: fmtNum(lows.reduce((a, b) => a + b, 0) / Math.max(1, lows.length), 4),
            colC: `LoD = ${fmtNum(lod, 4)}${loqVal !== undefined ? ` · LoQ = ${fmtNum(loqVal, 4)}` : ""}`,
          },
        ],
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          tooltip: { trigger: "item", confine: true },
          legend: { top: 4, data: ["Mẫu trắng", "Mẫu thấp"] },
          xAxis: { type: "value", name: "Lần đo" },
          yAxis: { type: "value", scale: true, splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } },
          series: [
            {
              name: "Mẫu trắng",
              type: "scatter",
              symbolSize: 7,
              data: blanks.map((v, i) => [i + 1, v]),
              itemStyle: { color: "#64748b" },
              markLine: lines.length > 0 ? { silent: true, symbol: ["none", "none"], data: lines } : undefined,
            },
            { name: "Mẫu thấp", type: "scatter", symbolSize: 8, data: lows.map((v, i) => [i + 1, v]), itemStyle: { color: "#0f4c81" } },
          ],
        }),
      },
    ];
  }

  if (code === "EP12_ED3") {
    const posCi = numList(metrics.pos_ci_pct);
    const negCi = numList(metrics.neg_ci_pct);
    const ovCi = numList(metrics.overall_ci_pct);
    const labels = [
      String(metrics.pos_label ?? "PPA"),
      String(metrics.neg_label ?? "NPA"),
      String(metrics.overall_label ?? "OPA"),
    ];
    const pts = [
      typeof metrics.pos_pct === "number" ? metrics.pos_pct : 0,
      typeof metrics.neg_pct === "number" ? metrics.neg_pct : 0,
      typeof metrics.overall_pct === "number" ? metrics.overall_pct : 0,
    ];
    const lowers = [posCi[0] ?? pts[0], negCi[0] ?? pts[1], ovCi[0] ?? pts[2]];
    const uppers = [posCi[1] ?? pts[0], negCi[1] ?? pts[1], ovCi[1] ?? pts[2]];

    return [
      {
        id: "ep12-wilson",
        title: "Ước lượng & Khoảng tin cậy 95% Wilson Score CI",
        ariaLabel: "Biểu đồ ước lượng và cận khoảng tin cậy 95% Wilson cho xét nghiệm định tính",
        tableHeaders: ["Chỉ số", "Ước lượng (%)", "Cận dưới 95% CI", "Cận trên 95% CI"],
        tableRows: labels.map((lbl, i) => ({
          label: lbl,
          colA: fmtPct(pts[i]),
          colB: fmtPct(lowers[i]),
          colC: fmtPct(uppers[i]),
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          legend: { top: 4, data: ["Ước lượng (%)", "Cận dưới CI", "Cận trên CI"] },
          xAxis: { type: "category", data: labels },
          yAxis: { type: "value", min: 0, max: 100, name: "%", splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } },
          series: [
            { name: "Ước lượng (%)", type: "bar", barMaxWidth: 42, data: pts.map((v) => Number(v.toFixed(2))), itemStyle: { color: "#0f4c81" } },
            { name: "Cận dưới CI", type: "scatter", symbolSize: 9, data: lowers.map((v) => Number(v.toFixed(2))), itemStyle: { color: "#d97706" } },
            { name: "Cận trên CI", type: "scatter", symbolSize: 9, data: uppers.map((v) => Number(v.toFixed(2))), itemStyle: { color: "#16a34a" } },
          ],
        }),
      },
    ];
  }

  if (code === "EP09C") {
    const ba = isRecord(metrics.bland_altman) ? metrics.bland_altman : {};
    const reg = isRecord(metrics.regression) ? metrics.regression : {};
    const points = Array.isArray(ba.points) ? ba.points.filter(isRecord) : [];
    if (points.length === 0) return [];
    const slope = typeof reg.slope === "number" ? reg.slope : 1;
    const intercept = typeof reg.intercept === "number" ? reg.intercept : 0;
    const xs = points.map((p) => Number(p.x ?? 0));
    const minX = Math.min(...xs);
    const maxX = Math.max(...xs);
    const meanDiff = typeof ba.mean_diff === "number" ? ba.mean_diff : 0;
    const loaLow = typeof ba.loa_lower === "number" ? ba.loa_lower : 0;
    const loaHigh = typeof ba.loa_upper === "number" ? ba.loa_upper : 0;

    const regLabel =
      reg.method === "DEMING"
        ? "Deming"
        : reg.method === "WEIGHTED_DEMING"
          ? "Weighted Deming"
          : "Passing-Bablok";

    return [
      {
        id: "ep09-regression",
        title: `Hồi quy ${regLabel} (y = ${fmtNum(slope, 3)}x + ${fmtNum(intercept, 3)})`,
        ariaLabel: "Biểu đồ hồi quy so sánh phương pháp X và Y",
        tableHeaders: ["Cặp", "X (Tham chiếu)", "Y (Đánh giá)", "Chênh lệch"],
        tableRows: points.slice(0, 40).map((p, i) => ({
          label: `#${i + 1}`,
          colA: fmtNum(p.x, 3),
          colB: fmtNum(p.y, 3),
          colC: fmtNum(p.diff, 3),
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          tooltip: { trigger: "item", confine: true },
          legend: { top: 4, data: ["Cặp mẫu (X, Y)", "Đường hồi quy", "Đường y = x"] },
          xAxis: { type: "value", name: "X", scale: true },
          yAxis: { type: "value", name: "Y", scale: true, splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } },
          series: [
            { name: "Cặp mẫu (X, Y)", type: "scatter", symbolSize: 8, data: points.map((p) => [Number(p.x ?? 0), Number(p.y ?? 0)]), itemStyle: { color: "#0f4c81" } },
            { name: "Đường hồi quy", type: "line", showSymbol: false, data: [[minX, slope * minX + intercept], [maxX, slope * maxX + intercept]], lineStyle: { color: "#16a34a", width: 2 } },
            { name: "Đường y = x", type: "line", showSymbol: false, data: [[minX, minX], [maxX, maxX]], lineStyle: { color: "#94a3b8", type: "dashed" } },
          ],
        }),
      },
      {
        id: "ep09-bland-altman",
        title: "Biểu đồ Bland-Altman (Bias ± 1.96 SD)",
        ariaLabel: "Biểu đồ Bland-Altman thể hiện sai khác theo giá trị trung bình",
        tableHeaders: ["Cặp", "TB (X, Y)", "Sai khác (Y−X)", "LoA 95%"],
        tableRows: points.slice(0, 40).map((p, i) => ({
          label: `#${i + 1}`,
          colA: fmtNum(p.mean_xy, 3),
          colB: fmtNum(p.diff, 3),
          colC: `[${fmtNum(loaLow, 3)}, ${fmtNum(loaHigh, 3)}]`,
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          tooltip: { trigger: "item", confine: true },
          legend: { top: 4, data: ["Sai khác (Y − X)"] },
          xAxis: { type: "value", name: "Mean(X,Y)", scale: true },
          yAxis: { type: "value", name: "Y − X", scale: true, splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } },
          series: [
            {
              name: "Sai khác (Y − X)",
              type: "scatter",
              symbolSize: 8,
              data: points.map((p) => [Number(p.mean_xy ?? 0), Number(p.diff ?? 0)]),
              itemStyle: { color: "#6d28d9" },
              markLine: {
                silent: true,
                symbol: ["none", "none"],
                data: [
                  { yAxis: meanDiff, name: "Mean Bias", lineStyle: { color: "#0f4c81" } },
                  { yAxis: loaHigh, name: "+1.96SD", lineStyle: { color: "#dc2626", type: "dashed" } },
                  { yAxis: loaLow, name: "-1.96SD", lineStyle: { color: "#dc2626", type: "dashed" } },
                ],
              },
            },
          ],
        }),
      },
    ];
  }

  if (code === "EP26_ED2") {
    const diffs = numList(metrics.diffs);
    if (diffs.length === 0) return [];
    const cd = typeof metrics.cd === "number" ? metrics.cd : 0;
    const rl = typeof metrics.rl === "number" ? metrics.rl : 0;
    const meanDiff = typeof metrics.mean_diff === "number" ? metrics.mean_diff : 0;
    const priorDrifts = numList(inputPayload.prior_lot_drifts);
    const labels = diffs.map((_, i) => `M${i + 1}`);

    const lotDrifts = [...priorDrifts, meanDiff];
    let running = 0;
    const cumulativeSeries = lotDrifts.map((d) => {
      running += d;
      return Number(running.toFixed(4));
    });
    const lotLabels = lotDrifts.map((_, i) =>
      i === lotDrifts.length - 1 ? "Lô hiện tại" : `Lô trước ${i + 1}`,
    );

    return [
      {
        id: "ep26-lot-diff",
        title: "Chênh lệch Lô mới vs Lô cũ so với RL & CD",
        ariaLabel: "Biểu đồ chênh lệch lô thuốc thử mới so với giới hạn RL và CD",
        tableHeaders: ["Mẫu", "Chênh lệch", "Giới hạn ±RL", "Ngưỡng ±CD"],
        tableRows: diffs.map((d, i) => ({
          label: labels[i],
          colA: fmtNum(d, 4),
          colB: `±${fmtNum(rl, 3)}`,
          colC: `±${fmtNum(cd, 3)}`,
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          legend: { top: 4, type: "scroll", data: ["Chênh lệch Lô mới − Lô cũ"] },
          xAxis: { type: "category", data: labels },
          yAxis: { type: "value", splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } },
          series: [
            {
              name: "Chênh lệch Lô mới − Lô cũ",
              type: "bar",
              barMaxWidth: 36,
              data: diffs.map((d) => ({
                value: Number(d.toFixed(4)),
                itemStyle: { color: Math.abs(d) > cd ? "#dc2626" : "#0f4c81" },
              })),
              markLine: {
                silent: true,
                symbol: ["none", "none"],
                data: [
                  { yAxis: rl, name: "+RL", lineStyle: { color: "#d97706", type: "dashed" } },
                  { yAxis: -rl, name: "-RL", lineStyle: { color: "#d97706", type: "dashed" } },
                  { yAxis: cd, name: "+CD", lineStyle: { color: "#dc2626", type: "dashed" } },
                  { yAxis: -cd, name: "-CD", lineStyle: { color: "#dc2626", type: "dashed" } },
                ],
              },
            },
          ],
        }),
      },
      {
        id: "ep26-cumulative-drift",
        title: "Độ trôi tích lũy đa lô so với ngưỡng ±CD",
        ariaLabel: "Biểu đồ đường độ trôi tích lũy qua các lần đổi lô so với ngưỡng CD",
        tableHeaders: ["Lần đổi lô", "Độ trôi lô", "Tích lũy", "Ngưỡng ±CD"],
        tableRows: lotLabels.map((lbl, i) => ({
          label: lbl,
          colA: fmtNum(lotDrifts[i], 4),
          colB: fmtNum(cumulativeSeries[i], 4),
          colC: `±${fmtNum(cd, 3)}`,
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          legend: { top: 4, type: "scroll", data: ["Độ trôi tích lũy"] },
          xAxis: { type: "category", data: lotLabels },
          yAxis: { type: "value", splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } },
          series: [
            {
              name: "Độ trôi tích lũy",
              type: "line",
              symbolSize: 8,
              data: cumulativeSeries,
              lineStyle: { color: "#6d28d9", width: 2 },
              itemStyle: { color: "#6d28d9" },
              markLine: {
                silent: true,
                symbol: ["none", "none"],
                data: [
                  { yAxis: cd, name: "+CD", lineStyle: { color: "#dc2626", type: "dashed" } },
                  { yAxis: -cd, name: "-CD", lineStyle: { color: "#dc2626", type: "dashed" } },
                ],
              },
            },
          ],
        }),
      },
    ];
  }

  return null;
}
