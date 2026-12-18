import { fmtNum, fmtPct, isRecord } from "../utils";
import { baseFrame, numList, type BuiltChartSpec } from "./chartTypes";

export function buildPrecisionMuCharts(
  code: string,
  inputPayload: Record<string, unknown>,
  metrics: Record<string, unknown>,
): BuiltChartSpec[] | null {
  if (code === "EP15_A3") {
    const levels = Array.isArray(metrics.levels) ? metrics.levels.filter(isRecord) : [];
    const specs: BuiltChartSpec[] = [];

    levels.slice(0, 4).forEach((lvl, levelIdx) => {
      const anova = isRecord(lvl.anova) ? lvl.anova : {};
      const uvl = isRecord(lvl.uvl) ? lvl.uvl : {};
      const dayMeans = numList(anova.day_means);
      if (dayMeans.length === 0) return;

      const grandMean = typeof anova.grand_mean === "number" ? anova.grand_mean : dayMeans[0];
      const uvlWl = typeof uvl.uvl_wl_sd === "number" ? uvl.uvl_wl_sd : 0;
      const labels = dayMeans.map((_, i) => `Ngày ${i + 1}`);
      const levelName = String(lvl.level_name ?? `Mức ${levelIdx + 1}`);

      specs.push({
        id: `ep15-day-means-${levelIdx}`,
        title: `Trung bình theo ngày & Giới hạn UVL (${levelName})`,
        ariaLabel: `Biểu đồ trung bình theo ngày và giới hạn UVL cho ${levelName}`,
        tableHeaders: ["Ngày", "TB ngày", "TB chung", "± UVL_WL"],
        tableRows: dayMeans.map((m, i) => ({
          label: labels[i],
          colA: fmtNum(m, 4),
          colB: fmtNum(grandMean, 4),
          colC: `[${fmtNum(grandMean - uvlWl, 4)}, ${fmtNum(grandMean + uvlWl, 4)}]`,
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          legend: { top: 4, type: "scroll", data: ["TB theo ngày"] },
          xAxis: { type: "category", data: labels },
          yAxis: {
            type: "value",
            scale: true,
            splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } },
          },
          series: [
            {
              name: "TB theo ngày",
              type: "line",
              data: dayMeans,
              symbolSize: 8,
              lineStyle: { color: "#0f4c81", width: 2 },
              itemStyle: { color: "#0f4c81" },
              markLine: {
                silent: true,
                symbol: ["none", "none"],
                data: [
                  { yAxis: grandMean, name: "TB chung", lineStyle: { color: "#16a34a" } },
                  {
                    yAxis: grandMean + uvlWl,
                    name: "+UVL_WL",
                    lineStyle: { color: "#d97706", type: "dashed" },
                  },
                  {
                    yAxis: grandMean - uvlWl,
                    name: "-UVL_WL",
                    lineStyle: { color: "#d97706", type: "dashed" },
                  },
                ],
              },
            },
          ],
        }),
      });
    });

    return specs;
  }

  if (code === "ISO_20914_MU") {
    const shareRw = typeof metrics.share_rw_pct === "number" ? metrics.share_rw_pct : 0;
    const shareCal = typeof metrics.share_cal_pct === "number" ? metrics.share_cal_pct : 0;
    const shareBias = typeof metrics.share_bias_pct === "number" ? metrics.share_bias_pct : 0;
    const cats = ["u_Rw (IQC)", "u_cal (Chuẩn)", "u_bias (EQA)"];
    const shares = [shareRw, shareCal, shareBias];
    const vals = [metrics.u_rw, metrics.u_cal, metrics.u_bias];

    const specs: BuiltChartSpec[] = [
      {
        id: "mu-budget",
        title: "Tỷ trọng phương sai ngân sách MU (%)",
        ariaLabel: "Biểu đồ tỷ trọng phương sai các thành phần độ không đảm bảo đo",
        tableHeaders: ["Thành phần", "Giá trị u", "Tỷ trọng (%)", "U mở rộng"],
        tableRows: cats.map((c, i) => ({
          label: c,
          colA: fmtNum(vals[i], 4),
          colB: fmtPct(shares[i]),
          colC: fmtNum(metrics.expanded_u, 4),
        })),
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          legend: { top: 4, type: "scroll", data: ["Tỷ trọng phương sai (%)"] },
          xAxis: { type: "category", data: cats },
          yAxis: {
            type: "value",
            min: 0,
            max: 100,
            name: "%",
            splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } },
          },
          series: [
            {
              name: "Tỷ trọng phương sai (%)",
              type: "bar",
              barMaxWidth: 52,
              data: [
                { value: Number(shareRw.toFixed(2)), itemStyle: { color: "#0f4c81" } },
                { value: Number(shareCal.toFixed(2)), itemStyle: { color: "#6d28d9" } },
                { value: Number(shareBias.toFixed(2)), itemStyle: { color: "#d97706" } },
              ],
            },
          ],
        }),
      },
    ];

    const expandedU = typeof metrics.expanded_u === "number" ? metrics.expanded_u : null;
    const uMax = typeof inputPayload.u_max === "number" ? inputPayload.u_max : null;
    if (expandedU !== null && uMax !== null && uMax > 0) {
      const meets = metrics.meets_target === true;
      specs.push({
        id: "mu-target-compare",
        title: "Đối chiếu Độ KĐBĐ mở rộng U với Mục tiêu u_max",
        ariaLabel: "Biểu đồ so sánh độ không đảm bảo đo mở rộng U với mục tiêu u_max",
        tableHeaders: ["Chỉ số", "Giá trị", "Mục tiêu u_max", "Trạng thái"],
        tableRows: [
          {
            label: "U mở rộng",
            colA: fmtNum(expandedU, 4),
            colB: fmtNum(uMax, 4),
            colC: meets ? "Đạt mục tiêu" : "Vượt u_max",
          },
        ],
        buildOption: (compact, reducedMotion) => ({
          ...baseFrame(compact, reducedMotion),
          legend: { top: 4, type: "scroll", data: ["Giá trị đo"] },
          xAxis: { type: "category", data: ["U mở rộng", "Mục tiêu u_max"] },
          yAxis: {
            type: "value",
            min: 0,
            splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } },
          },
          series: [
            {
              name: "Giá trị đo",
              type: "bar",
              barMaxWidth: 56,
              data: [
                {
                  value: Number(expandedU.toFixed(4)),
                  itemStyle: { color: meets ? "#16a34a" : "#dc2626" },
                },
                { value: Number(uMax.toFixed(4)), itemStyle: { color: "#64748b" } },
              ],
            },
          ],
        }),
      });
    }

    return specs;
  }

  return null;
}
