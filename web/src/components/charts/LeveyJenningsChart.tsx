import * as React from "react";
import * as echarts from "echarts/core";
import { LineChart, type LineSeriesOption } from "echarts/charts";
import {
  DataZoomComponent,
  GridComponent,
  MarkAreaComponent,
  MarkLineComponent,
  TooltipComponent,
  type DataZoomComponentOption,
  type GridComponentOption,
  type MarkAreaComponentOption,
  type MarkLineComponentOption,
  type TooltipComponentOption,
} from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";

import { escapeHtml, roundHalfUp } from "@/components/iqc/iqc-helpers";

echarts.use([
  LineChart,
  GridComponent,
  TooltipComponent,
  MarkLineComponent,
  MarkAreaComponent,
  DataZoomComponent,
  CanvasRenderer,
]);

type LeveyJenningsOption = echarts.ComposeOption<
  | LineSeriesOption
  | GridComponentOption
  | TooltipComponentOption
  | MarkLineComponentOption
  | MarkAreaComponentOption
  | DataZoomComponentOption
>;

export type QcEvalStatus = "PASS" | "WARNING" | "REJECTION" | "PENDING";

export interface LeveyJenningsPoint {
  id: string;
  runLabel: string;
  runDate: string;
  runIndex: number;
  levelNo: number;
  value: number;
  sdi: number;
  plotSdi: number;
  status: QcEvalStatus;
  rules: string[];
  lotCode: string;
  isExcluded?: boolean;
  correctiveNote?: string | null;
}

export interface LeveyJenningsChartProps {
  title: string;
  unit: string;
  mode: "value" | "sdi";
  mean?: number;
  sd?: number;
  points: LeveyJenningsPoint[];
  height?: number;
}

function normalizeStatus(status: string): QcEvalStatus {
  if (status === "REJECTION" || status === "WARNING" || status === "PASS") {
    return status;
  }
  return "PENDING";
}

function pointColor(status: QcEvalStatus): string {
  switch (status) {
    case "REJECTION":
      return "#dc2626";
    case "WARNING":
      return "#d97706";
    case "PENDING":
      return "#64748b";
    default:
      return "#0284c7";
  }
}

export function LeveyJenningsChart({
  title,
  unit,
  mode,
  mean,
  sd,
  points,
  height = 420,
}: LeveyJenningsChartProps) {
  const containerRef = React.useRef<HTMLDivElement | null>(null);
  const chartRef = React.useRef<echarts.ECharts | null>(null);

  const canPlotValue =
    mode === "value" &&
    typeof mean === "number" &&
    typeof sd === "number" &&
    Number.isFinite(mean) &&
    Number.isFinite(sd) &&
    sd > 0;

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

    const center = canPlotValue ? mean : 0;
    const step = canPlotValue ? sd : 1;
    const yMin = center - 4 * step;
    const yMax = center + 4 * step;

    const categories = points.map((p) => p.runLabel);
    const seriesData = points.map((p) => {
      const status = normalizeStatus(p.status);
      const rawY = canPlotValue ? p.value : p.plotSdi;
      const clampedY = Math.max(yMin, Math.min(yMax, rawY));
      const color = pointColor(status);

      return {
        value: clampedY,
        point: p,
        symbol:
          status === "REJECTION"
            ? "diamond"
            : status === "WARNING"
              ? "triangle"
              : status === "PENDING"
                ? "rect"
                : "circle",
        symbolSize: status === "REJECTION" ? 14 : status === "WARNING" ? 13 : 9,
        itemStyle: {
          color: p.isExcluded ? "#ffffff" : color,
          borderColor: p.isExcluded ? color : "#ffffff",
          borderWidth: 2,
          borderType: p.isExcluded ? ("dashed" as const) : ("solid" as const),
        },
        label:
          p.rules.length > 0
            ? {
                show: true,
                position: p.sdi >= 0 ? ("top" as const) : ("bottom" as const),
                formatter: p.rules.join(", "),
                fontSize: 11,
                fontWeight: 600,
                color,
                backgroundColor: "rgba(255,255,255,0.94)",
                borderColor: color,
                borderWidth: 1,
                borderRadius: 4,
                padding: [2, 5],
              }
            : { show: false },
      };
    });

    const formatRefLabel = (k: number): string => {
      const prefix = k === 0 ? "Mean" : `${k > 0 ? "+" : ""}${k}SD`;
      if (!canPlotValue) return k === 0 ? "Mean (0 SD)" : prefix;
      return `${prefix} (${roundHalfUp(center + k * step, 2)})`;
    };

    const showZoom = points.length > 24;

    const option: LeveyJenningsOption = {
      animationDuration: 320,
      grid: {
        top: 32,
        right: 118,
        bottom: showZoom ? 76 : 48,
        left: 72,
      },
      dataZoom: showZoom
        ? [
            {
              type: "inside",
              start: Math.max(0, Math.round(((points.length - 24) / points.length) * 100)),
              end: 100,
            },
            {
              type: "slider",
              height: 20,
              bottom: 10,
              borderColor: "#cbd5e1",
              fillerColor: "rgba(2, 132, 199, 0.12)",
            },
          ]
        : [],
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

          const status = normalizeStatus(p.status);
          const statusBadge =
            status === "REJECTION"
              ? '<span style="color:#f87171;font-weight:700">LOẠI BỎ (REJECTION)</span>'
              : status === "WARNING"
                ? '<span style="color:#fbbf24;font-weight:700">CẢNH BÁO (WARNING)</span>'
                : status === "PENDING"
                  ? '<span style="color:#94a3b8;font-weight:700">CHỜ ĐÁNH GIÁ (PENDING)</span>'
                  : '<span style="color:#34d399;font-weight:700">ĐẠT (PASS)</span>';

          const rulesLine =
            p.rules.length > 0
              ? `<div style="margin-top:4px">Quy tắc Westgard: <strong style="color:#fca5a5">${escapeHtml(p.rules.join(", "))}</strong></div>`
              : `<div style="margin-top:4px;color:#94a3b8">Không vi phạm Westgard</div>`;

          const excludedLine = p.isExcluded
            ? `<div style="margin-top:4px;color:#fcd34d">Điểm đã loại khỏi thống kê</div>`
            : "";

          const noteLine = p.correctiveNote
            ? `<div style="margin-top:4px;color:#cbd5e1;max-width:260px;white-space:normal">Khắc phục: ${escapeHtml(p.correctiveNote)}</div>`
            : "";

          const sdiSign = p.sdi >= 0 ? "+" : "";
          const unitDisplay = unit ? ` ${escapeHtml(unit)}` : "";

          return `
            <div style="min-width:220px;line-height:1.55">
              <div style="font-weight:700;margin-bottom:4px;border-bottom:1px solid #334155;padding-bottom:4px">
                ${escapeHtml(p.runDate)} • Lượt #${p.runIndex} • Mức ${p.levelNo}
              </div>
              <div>Giá trị đo: <strong>${roundHalfUp(p.value, 2)}${unitDisplay}</strong></div>
              <div>SDI (Z-score): <strong>${sdiSign}${roundHalfUp(p.sdi, 2)} SD</strong></div>
              <div>Lô QC: <span style="font-family:monospace">${escapeHtml(p.lotCode)}</span></div>
              <div style="margin-top:4px">Đánh giá: ${statusBadge}</div>
              ${rulesLine}
              ${excludedLine}
              ${noteLine}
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
        name: "Ngày / Lượt chạy IQC",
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
        interval: step,
        name: canPlotValue
          ? `${title}${unit ? ` (${unit})` : ""}`
          : `${title} (SDI)`,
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
          formatter: (val: number) =>
            canPlotValue
              ? roundHalfUp(val, 2)
              : `${val > 0 ? "+" : ""}${roundHalfUp(val, 0)}SD`,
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
                  yAxis: center - step,
                  itemStyle: { color: "rgba(16, 185, 129, 0.06)" },
                },
                { yAxis: center + step },
              ],
              [
                {
                  yAxis: center + 2 * step,
                  itemStyle: { color: "rgba(245, 158, 11, 0.08)" },
                },
                { yAxis: center + 3 * step },
              ],
              [
                {
                  yAxis: center - 3 * step,
                  itemStyle: { color: "rgba(245, 158, 11, 0.08)" },
                },
                { yAxis: center - 2 * step },
              ],
              [
                {
                  yAxis: center + 3 * step,
                  itemStyle: { color: "rgba(220, 38, 38, 0.08)" },
                },
                { yAxis: yMax },
              ],
              [
                {
                  yAxis: yMin,
                  itemStyle: { color: "rgba(220, 38, 38, 0.08)" },
                },
                { yAxis: center - 3 * step },
              ],
            ],
          },
          markLine: {
            silent: true,
            symbol: ["none", "none"],
            animation: false,
            data: [
              {
                yAxis: center + 3 * step,
                lineStyle: { color: "#dc2626", width: 1.5, type: "solid" },
                label: {
                  formatter: formatRefLabel(3),
                  color: "#dc2626",
                  fontSize: 11,
                  fontWeight: 600,
                },
              },
              {
                yAxis: center + 2 * step,
                lineStyle: { color: "#d97706", width: 1.3, type: "dashed" },
                label: {
                  formatter: formatRefLabel(2),
                  color: "#b45309",
                  fontSize: 11,
                  fontWeight: 600,
                },
              },
              {
                yAxis: center + step,
                lineStyle: { color: "#64748b", width: 1, type: "dotted" },
                label: {
                  formatter: formatRefLabel(1),
                  color: "#475569",
                  fontSize: 11,
                },
              },
              {
                yAxis: center,
                lineStyle: { color: "#059669", width: 2, type: "solid" },
                label: {
                  formatter: formatRefLabel(0),
                  color: "#047857",
                  fontSize: 11,
                  fontWeight: 700,
                },
              },
              {
                yAxis: center - step,
                lineStyle: { color: "#64748b", width: 1, type: "dotted" },
                label: {
                  formatter: formatRefLabel(-1),
                  color: "#475569",
                  fontSize: 11,
                },
              },
              {
                yAxis: center - 2 * step,
                lineStyle: { color: "#d97706", width: 1.3, type: "dashed" },
                label: {
                  formatter: formatRefLabel(-2),
                  color: "#b45309",
                  fontSize: 11,
                  fontWeight: 600,
                },
              },
              {
                yAxis: center - 3 * step,
                lineStyle: { color: "#dc2626", width: 1.5, type: "solid" },
                label: {
                  formatter: formatRefLabel(-3),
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
  }, [title, unit, canPlotValue, mean, sd, points]);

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
