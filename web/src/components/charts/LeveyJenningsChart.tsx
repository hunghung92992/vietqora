import * as React from "react";
import * as echarts from "echarts";

export type QcEvalStatus = "PASS" | "WARNING" | "REJECTION";

export interface LeveyJenningsPoint {
  id: string;
  runLabel: string;
  runDate: string;
  value: number;
  sdi: number;
  status: QcEvalStatus;
  rules: string[];
  lotCode: string;
}

export interface LeveyJenningsChartProps {
  title: string;
  unit: string;
  mean: number;
  sd: number;
  points: LeveyJenningsPoint[];
  height?: number;
}

function roundHalfUp(value: number, decimals: number): string {
  const factor = 10 ** decimals;
  const rounded = Math.round((value + Number.EPSILON) * factor) / factor;
  return rounded.toFixed(decimals);
}

function pointColor(status: QcEvalStatus): string {
  switch (status) {
    case "REJECTION":
      return "#dc2626";
    case "WARNING":
      return "#d97706";
    default:
      return "#0284c7";
  }
}

export function LeveyJenningsChart({
  title,
  unit,
  mean,
  sd,
  points,
  height = 420,
}: LeveyJenningsChartProps) {
  const containerRef = React.useRef<HTMLDivElement | null>(null);
  const chartRef = React.useRef<echarts.ECharts | null>(null);

  React.useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const chart = echarts.init(el, undefined, { renderer: "canvas" });
    chartRef.current = chart;

    const resizeObserver = new ResizeObserver(() => {
      chart.resize();
    });
    resizeObserver.observe(el);

    return () => {
      resizeObserver.disconnect();
      chart.dispose();
      chartRef.current = null;
    };
  }, []);

  React.useEffect(() => {
    const chart = chartRef.current;
    if (!chart) return;

    const yMin = mean - 4 * sd;
    const yMax = mean + 4 * sd;

    const categories = points.map((p) => p.runLabel);
    const seriesData = points.map((p) => ({
      value: p.value,
      point: p,
      symbol:
        p.status === "REJECTION"
          ? "diamond"
          : p.status === "WARNING"
            ? "triangle"
            : "circle",
      symbolSize: p.status === "PASS" ? 9 : 13,
      itemStyle: {
        color: pointColor(p.status),
        borderColor: "#ffffff",
        borderWidth: 2,
      },
      label:
        p.rules.length > 0
          ? {
              show: true,
              position: p.sdi >= 0 ? ("top" as const) : ("bottom" as const),
              formatter: p.rules.join(", "),
              fontSize: 11,
              fontWeight: 600,
              color: pointColor(p.status),
              backgroundColor: "rgba(255,255,255,0.92)",
              borderColor: pointColor(p.status),
              borderWidth: 1,
              borderRadius: 4,
              padding: [2, 5],
            }
          : { show: false },
    }));

    const option: echarts.EChartsOption = {
      animationDuration: 400,
      grid: {
        top: 32,
        right: 90,
        bottom: 48,
        left: 72,
      },
      tooltip: {
        trigger: "axis",
        backgroundColor: "#0f172a",
        borderColor: "#1e293b",
        textStyle: {
          color: "#f8fafc",
          fontSize: 12,
        },
        formatter: (params: unknown) => {
          const items = Array.isArray(params) ? params : [params];
          const first = items[0] as
            | { data?: { point?: LeveyJenningsPoint } }
            | undefined;
          const p = first?.data?.point;
          if (!p) return "";

          const statusBadge =
            p.status === "REJECTION"
              ? '<span style="color:#f87171;font-weight:700">LOẠI BỎ (REJECTION)</span>'
              : p.status === "WARNING"
                ? '<span style="color:#fbbf24;font-weight:700">CẢNH BÁO (WARNING)</span>'
                : '<span style="color:#34d399;font-weight:700">ĐẠT (PASS)</span>';

          const rulesLine =
            p.rules.length > 0
              ? `<div style="margin-top:4px">Quy tắc Westgard: <strong style="color:#fca5a5">${p.rules.join(", ")}</strong></div>`
              : `<div style="margin-top:4px;color:#94a3b8">Không vi phạm Westgard</div>`;

          const sdiSign = p.sdi >= 0 ? "+" : "";
          return `
            <div style="min-width:210px;line-height:1.55">
              <div style="font-weight:700;margin-bottom:4px;border-bottom:1px solid #334155;padding-bottom:4px">
                ${p.runLabel} • ${p.runDate}
              </div>
              <div>Giá trị đo: <strong>${roundHalfUp(p.value, 2)} ${unit}</strong></div>
              <div>SDI (Z-score): <strong>${sdiSign}${roundHalfUp(p.sdi, 2)} SD</strong></div>
              <div>Lô QC: <span style="font-family:monospace">${p.lotCode}</span></div>
              <div style="margin-top:4px">Đánh giá: ${statusBadge}</div>
              ${rulesLine}
            </div>
          `;
        },
      },
      xAxis: {
        type: "category",
        data: categories,
        boundaryGap: true,
        axisLine: { lineStyle: { color: "#cbd5e1" } },
        axisLabel: {
          color: "#475569",
          fontSize: 11,
        },
        name: "Lượt chạy IQC",
        nameLocation: "middle",
        nameGap: 30,
        nameTextStyle: {
          color: "#475569",
          fontSize: 12,
          fontWeight: 500,
        },
      },
      yAxis: {
        type: "value",
        min: Number(yMin.toFixed(4)),
        max: Number(yMax.toFixed(4)),
        interval: sd,
        name: `${title} (${unit})`,
        nameTextStyle: {
          color: "#475569",
          fontSize: 12,
          fontWeight: 500,
          align: "left",
        },
        axisLine: { show: true, lineStyle: { color: "#cbd5e1" } },
        axisLabel: {
          color: "#475569",
          fontSize: 11,
          formatter: (val: number) => roundHalfUp(val, 2),
        },
        splitLine: { show: false },
      },
      series: [
        {
          name: title,
          type: "line",
          data: seriesData,
          smooth: false,
          lineStyle: {
            color: "#0f4c81",
            width: 2,
          },
          markArea: {
            silent: true,
            data: [
              [
                {
                  yAxis: mean - sd,
                  itemStyle: { color: "rgba(16, 185, 129, 0.06)" },
                },
                { yAxis: mean + sd },
              ],
              [
                {
                  yAxis: mean + 2 * sd,
                  itemStyle: { color: "rgba(245, 158, 11, 0.08)" },
                },
                { yAxis: mean + 3 * sd },
              ],
              [
                {
                  yAxis: mean - 3 * sd,
                  itemStyle: { color: "rgba(245, 158, 11, 0.08)" },
                },
                { yAxis: mean - 2 * sd },
              ],
              [
                {
                  yAxis: mean + 3 * sd,
                  itemStyle: { color: "rgba(220, 38, 38, 0.08)" },
                },
                { yAxis: yMax },
              ],
              [
                {
                  yAxis: yMin,
                  itemStyle: { color: "rgba(220, 38, 38, 0.08)" },
                },
                { yAxis: mean - 3 * sd },
              ],
            ],
          },
          markLine: {
            silent: true,
            symbol: ["none", "none"],
            animation: false,
            data: [
              {
                yAxis: mean + 3 * sd,
                lineStyle: { color: "#dc2626", width: 1.5, type: "solid" },
                label: {
                  formatter: `+3SD (${roundHalfUp(mean + 3 * sd, 2)})`,
                  color: "#dc2626",
                  fontSize: 11,
                  fontWeight: 600,
                },
              },
              {
                yAxis: mean + 2 * sd,
                lineStyle: { color: "#d97706", width: 1.3, type: "dashed" },
                label: {
                  formatter: `+2SD (${roundHalfUp(mean + 2 * sd, 2)})`,
                  color: "#b45309",
                  fontSize: 11,
                  fontWeight: 600,
                },
              },
              {
                yAxis: mean + sd,
                lineStyle: { color: "#64748b", width: 1, type: "dotted" },
                label: {
                  formatter: `+1SD (${roundHalfUp(mean + sd, 2)})`,
                  color: "#475569",
                  fontSize: 11,
                },
              },
              {
                yAxis: mean,
                lineStyle: { color: "#059669", width: 2, type: "solid" },
                label: {
                  formatter: `Mean (${roundHalfUp(mean, 2)})`,
                  color: "#047857",
                  fontSize: 11,
                  fontWeight: 700,
                },
              },
              {
                yAxis: mean - sd,
                lineStyle: { color: "#64748b", width: 1, type: "dotted" },
                label: {
                  formatter: `-1SD (${roundHalfUp(mean - sd, 2)})`,
                  color: "#475569",
                  fontSize: 11,
                },
              },
              {
                yAxis: mean - 2 * sd,
                lineStyle: { color: "#d97706", width: 1.3, type: "dashed" },
                label: {
                  formatter: `-2SD (${roundHalfUp(mean - 2 * sd, 2)})`,
                  color: "#b45309",
                  fontSize: 11,
                  fontWeight: 600,
                },
              },
              {
                yAxis: mean - 3 * sd,
                lineStyle: { color: "#dc2626", width: 1.5, type: "solid" },
                label: {
                  formatter: `-3SD (${roundHalfUp(mean - 3 * sd, 2)})`,
                  color: "#dc2626",
                  fontSize: 11,
                  fontWeight: 600,
                },
              },
            ],
          },
        },
      ],
    };

    chart.setOption(option, true);
  }, [title, unit, mean, sd, points]);

  return (
    <div
      ref={containerRef}
      style={{ height }}
      className="w-full"
      role="img"
      aria-label={`Biểu đồ Levey-Jennings cho ${title} với các đường Mean, ±1SD, ±2SD, ±3SD`}
    />
  );
}
