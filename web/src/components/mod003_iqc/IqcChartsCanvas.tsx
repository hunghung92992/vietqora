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
import {
  IQC_STATUS_META,
  formatCompactDayVn,
  formatDateTimeVn,
  formatDateVn,
  formatRuleBadgeLabel,
  formatShortAxisDateVn,
  formatTeaCompact,
  formatZScore,
  normalizeRunStatus,
} from "@/components/mod003_iqc/constants";
import type {
  IqcChartPointDto,
  IqcTargetDto,
} from "@/lib/types";

echarts.use([
  LineChart,
  GridComponent,
  TooltipComponent,
  MarkLineComponent,
  MarkAreaComponent,
  DataZoomComponent,
  CanvasRenderer,
]);

type IqcChartOption = echarts.ComposeOption<
  | LineSeriesOption
  | GridComponentOption
  | TooltipComponentOption
  | MarkLineComponentOption
  | MarkAreaComponentOption
  | DataZoomComponentOption
>;

// Biểu tượng tam giác rỗng có gạch chéo (/!\) cho điểm đã loại trừ khỏi thống kê (ISO 15189)
const EXCLUDED_TRIANGLE_SYMBOL =
  "path://M12,2 L22,20 L2,20 Z M12,8.5 L12,13.5 M12,15.8 L12,17.2 M4,18.5 L20,4.5";

export interface PlottedIqcPoint {
  point: IqcChartPointDto;
  target: IqcTargetDto | null;
  lotNumber: string;
  chainId: string;
  resetOnLotChange: boolean;
  breakLineBefore?: boolean;
  dividerLabel?: string;
  dividerKind?: "lot" | "target";
}

export interface IqcChartsCanvasProps {
  chartMode: "lj" | "step";
  ljScale: "value" | "sdi";
  title: string;
  unit: string | null;
  points: PlottedIqcPoint[];
  fallbackTarget: IqcTargetDto | null;
  height?: number;
  onSelectPoint?: (item: PlottedIqcPoint) => void;
}

function pointStatusColor(status: string): string {
  switch (normalizeRunStatus(status)) {
    case "REJECT":
      return "#dc2626";
    case "WARNING":
      return "#d97706";
    case "PENDING":
      return "#64748b";
    default:
      return "#16a34a";
  }
}

function pointSymbolFor(status: string, isExcluded: boolean): string {
  if (isExcluded) return EXCLUDED_TRIANGLE_SYMBOL;
  switch (normalizeRunStatus(status)) {
    case "REJECT":
      return "diamond";
    case "WARNING":
      return "triangle";
    case "PENDING":
      return "rect";
    default:
      return "circle";
  }
}

function buildTooltipHtml(
  item: PlottedIqcPoint,
  chartMode: "lj" | "step",
  unit: string | null,
): string {
  const { point, target, lotNumber } = item;
  const statusKey = normalizeRunStatus(point.status);
  const statusMeta = IQC_STATUS_META[statusKey];
  const statusColor =
    statusKey === "REJECT"
      ? "#f87171"
      : statusKey === "WARNING"
        ? "#fbbf24"
        : statusKey === "PASS"
          ? "#4ade80"
          : "#94a3b8";

  const unitSuffix = unit ? ` ${escapeHtml(unit)}` : "";
  const measuredDisplay =
    chartMode === "lj"
      ? point.value !== null
        ? `${roundHalfUp(point.value, 2)}${unitSuffix}`
        : "—"
      : escapeHtml(point.qual_value ?? "—");

  const zLine =
    chartMode === "lj"
      ? `<div>Z-score (SDI): <strong>${escapeHtml(formatZScore(point.z_score))}</strong></div>`
      : "";

  let targetLine = "";
  if (chartMode === "lj" && target?.target_mean != null && target?.target_sd != null) {
    targetLine = `<div style="color:#cbd5e1">Mục tiêu: Mean ${roundHalfUp(target.target_mean, 2)} · SD ${roundHalfUp(target.target_sd, 3)} · TEa ${escapeHtml(formatTeaCompact(target.tea_percent))}</div>`;
  } else if (chartMode === "step" && target?.step_target) {
    targetLine = `<div style="color:#cbd5e1">Đích bậc: <strong>${escapeHtml(target.step_target.expected)}</strong> (±${target.step_target.tolerance_steps} bậc)</div>`;
  }

  const violationsHtml =
    point.violations.length > 0
      ? `<div style="margin-top:4px">Luật vi phạm: <strong style="color:#fca5a5">${point.violations
          .map((v) => escapeHtml(formatRuleBadgeLabel(v.rule_code, v.scope)))
          .join(", ")}</strong></div>`
      : `<div style="margin-top:4px;color:#94a3b8">Không vi phạm quy tắc</div>`;

  const excludedHtml = point.is_excluded
    ? `<div style="margin-top:4px;color:#fcd34d;font-weight:600">/!\\ Điểm đã loại trừ khỏi thống kê${
        point.exclude_reason ? `: ${escapeHtml(point.exclude_reason)}` : ""
      }</div>`
    : "";

  const lockedHtml = point.is_locked
    ? `<div style="margin-top:3px;color:#c4b5fd">Kỳ nội kiểm đã chốt sổ</div>`
    : "";

  const noteHtml = point.corrective_note
    ? `<div style="margin-top:4px;color:#cbd5e1;white-space:normal">Ghi chú: ${escapeHtml(point.corrective_note)}</div>`
    : "";

  const actorDisplay = escapeHtml(point.actor_name?.trim() || "—");

  return `
    <div style="min-width:200px;max-width:290px;line-height:1.5;white-space:normal">
      <div style="font-weight:700;margin-bottom:4px;border-bottom:1px solid #334155;padding-bottom:4px">
        ${escapeHtml(formatDateTimeVn(point.measured_at))} · Mức ${point.level_no}
      </div>
      <div>Lô QC: <span style="font-family:monospace">${escapeHtml(lotNumber)}</span></div>
      <div>Giá trị: <strong>${measuredDisplay}</strong></div>
      ${zLine}
      ${targetLine}
      <div style="margin-top:3px">Đánh giá: <span style="color:${statusColor};font-weight:700">${escapeHtml(statusMeta.label)} (${escapeHtml(statusKey)})</span></div>
      ${violationsHtml}
      <div style="margin-top:3px">Người thực hiện: <strong>${actorDisplay}</strong></div>
      ${excludedHtml}
      ${lockedHtml}
      ${noteHtml}
      <div style="margin-top:5px;font-size:10px;color:#94a3b8">Nhấn vào điểm để mở chi tiết</div>
    </div>
  `;
}

export function IqcChartsCanvas({
  chartMode,
  ljScale,
  title,
  unit,
  points,
  fallbackTarget,
  height = 410,
  onSelectPoint,
}: IqcChartsCanvasProps) {
  const containerRef = React.useRef<HTMLDivElement | null>(null);
  const chartRef = React.useRef<echarts.ECharts | null>(null);
  const onSelectRef = React.useRef(onSelectPoint);
  onSelectRef.current = onSelectPoint;

  const [containerWidth, setContainerWidth] = React.useState<number>(900);
  const isCompact = containerWidth < 560;

  // Khởi tạo instance ECharts 1 lần + ResizeObserver
  React.useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    setContainerWidth(el.clientWidth || 900);
    const chart = echarts.init(el, undefined, { renderer: "canvas" });
    chartRef.current = chart;

    chart.on("click", (params) => {
      const dataObj = params.data as { plottedItem?: PlottedIqcPoint } | undefined;
      if (dataObj?.plottedItem) {
        onSelectRef.current?.(dataObj.plottedItem);
      }
    });

    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width ?? el.clientWidth;
      if (w > 0) {
        setContainerWidth(Math.round(w));
      }
      chart.resize();
    });
    ro.observe(el);

    return () => {
      ro.disconnect();
      chart.dispose();
      chartRef.current = null;
    };
  }, []);

  // Cập nhật option mỗi khi dữ liệu / chế độ / kích thước thay đổi
  React.useEffect(() => {
    const chart = chartRef.current;
    if (!chart) return;

    const showZoom = points.length > (isCompact ? 12 : 24);

    if (chartMode === "step") {
      // =======================================================================
      // STEP CHART (SEMI_QUANT / QUAL)
      // =======================================================================
      const activeStepTarget =
        fallbackTarget?.step_target ??
        points[points.length - 1]?.target?.step_target ??
        null;

      // Neo thứ tự thang bậc theo mục tiêu hiệu lực mới nhất trước để giữ đúng thứ tự tăng dần
      const orderedLevels: string[] = [];
      const appendLevels = (lvls?: string[]) => {
        if (!lvls) return;
        for (const l of lvls) {
          if (!orderedLevels.includes(l)) orderedLevels.push(l);
        }
      };
      appendLevels(activeStepTarget?.levels);
      for (const item of points) {
        appendLevels(item.target?.step_target?.levels);
      }
      for (const item of points) {
        if (item.point.qual_value && !orderedLevels.includes(item.point.qual_value)) {
          orderedLevels.push(item.point.qual_value);
        }
      }
      if (orderedLevels.length === 0) {
        orderedLevels.push("Âm tính", "Dương tính");
      }

      const categories: string[] = [];
      const seriesData: Array<
        | null
        | {
            value: number;
            plottedItem: PlottedIqcPoint;
            symbol: string;
            symbolSize: number;
            itemStyle: Record<string, unknown>;
            label: Record<string, unknown>;
          }
      > = [];
      const verticalMarkLines: NonNullable<MarkLineComponentOption["data"]> = [];

      points.forEach((item, idx) => {
        if (idx > 0 && item.breakLineBefore) {
          const gapIdx = categories.length;
          categories.push("");
          seriesData.push(null);
          if (item.dividerLabel) {
            const labelText = item.dividerLabel;
            verticalMarkLines.push({
              xAxis: gapIdx,
              lineStyle: {
                color: item.dividerKind === "lot" ? "#0f4c81" : "#6d28d9",
                width: 1.5,
                type: "dashed",
              },
              label: {
                show: true,
                formatter: () => labelText,
                position: "insideEndTop",
                color: item.dividerKind === "lot" ? "#0f4c81" : "#6d28d9",
                fontSize: 10,
                fontWeight: 600,
                backgroundColor: "rgba(255,255,255,0.92)",
                padding: [2, 4],
                borderRadius: 3,
              },
            });
          }
        } else if (idx > 0 && item.dividerLabel) {
          const labelText = item.dividerLabel;
          verticalMarkLines.push({
            xAxis: categories.length,
            lineStyle: {
              color: item.dividerKind === "lot" ? "#0f4c81" : "#6d28d9",
              width: 1.5,
              type: "dashed",
            },
            label: {
              show: true,
              formatter: () => labelText,
              position: "insideEndTop",
              color: item.dividerKind === "lot" ? "#0f4c81" : "#6d28d9",
              fontSize: 10,
              fontWeight: 600,
              backgroundColor: "rgba(255,255,255,0.92)",
              padding: [2, 4],
              borderRadius: 3,
            },
          });
        }

        const catLabel = isCompact
          ? formatCompactDayVn(item.point.measured_at)
          : formatShortAxisDateVn(item.point.measured_at);
        categories.push(catLabel);

        const levelIdx =
          item.point.qual_value != null &&
          orderedLevels.includes(item.point.qual_value)
            ? orderedLevels.indexOf(item.point.qual_value)
            : typeof item.point.value === "number" && Number.isFinite(item.point.value)
              ? Math.max(0, Math.min(orderedLevels.length - 1, Math.round(item.point.value)))
              : 0;

        const color = pointStatusColor(item.point.status);
        const isExcl = item.point.is_excluded;

        seriesData.push({
          value: levelIdx,
          plottedItem: item,
          symbol: pointSymbolFor(item.point.status, isExcl),
          symbolSize: isExcl ? 16 : normalizeRunStatus(item.point.status) === "REJECT" ? 13 : 10,
          itemStyle: {
            color: isExcl ? "#ffffff" : color,
            borderColor: isExcl ? color : "#ffffff",
            borderWidth: 2,
          },
          label: isExcl
            ? {
                show: !isCompact,
                position: "top",
                formatter: "/!\\",
                fontSize: 10,
                fontWeight: 700,
                color,
              }
            : item.point.violations.length > 0 && !isCompact
              ? {
                  show: true,
                  position: "top",
                  formatter: "Lệch bậc",
                  fontSize: 10,
                  fontWeight: 600,
                  color,
                  backgroundColor: "rgba(255,255,255,0.92)",
                  borderColor: color,
                  borderWidth: 1,
                  borderRadius: 3,
                  padding: [1, 4],
                }
              : { show: false },
        });
      });

      const expectedIdx =
        activeStepTarget && orderedLevels.includes(activeStepTarget.expected)
          ? orderedLevels.indexOf(activeStepTarget.expected)
          : -1;
      const tolerance = activeStepTarget?.tolerance_steps ?? 0;

      const horizontalMarkLines: NonNullable<MarkLineComponentOption["data"]> = [];
      const markAreas: NonNullable<MarkAreaComponentOption["data"]> = [];

      if (expectedIdx >= 0) {
        const expectedLabel = isCompact
          ? "Đích"
          : `Đích: ${activeStepTarget?.expected ?? ""}`;
        horizontalMarkLines.push({
          yAxis: expectedIdx,
          lineStyle: { color: "#16a34a", width: 2, type: "solid" },
          label: {
            formatter: () => expectedLabel,
            color: "#15803d",
            fontSize: 11,
            fontWeight: 700,
          },
        });

        const bandLow = Math.max(0, expectedIdx - tolerance);
        const bandHigh = Math.min(orderedLevels.length - 1, expectedIdx + tolerance);
        markAreas.push([
          {
            yAxis: orderedLevels[bandLow],
            itemStyle: { color: "rgba(22, 163, 74, 0.10)" },
          },
          { yAxis: orderedLevels[bandHigh] },
        ]);

        if (tolerance > 0) {
          if (expectedIdx + tolerance <= orderedLevels.length - 1) {
            horizontalMarkLines.push({
              yAxis: expectedIdx + tolerance,
              lineStyle: { color: "#d97706", width: 1.2, type: "dashed" },
              label: {
                formatter: isCompact ? "+1" : `+${tolerance} bậc`,
                color: "#b45309",
                fontSize: 10,
              },
            });
          }
          if (expectedIdx - tolerance >= 0) {
            horizontalMarkLines.push({
              yAxis: expectedIdx - tolerance,
              lineStyle: { color: "#d97706", width: 1.2, type: "dashed" },
              label: {
                formatter: isCompact ? "-1" : `-${tolerance} bậc`,
                color: "#b45309",
                fontSize: 10,
              },
            });
          }
        }
      }

      const maxLabelLen = orderedLevels.reduce((m, s) => Math.max(m, s.length), 4);
      const yLeftPad = isCompact
        ? Math.min(72, Math.max(46, maxLabelLen * 6 + 14))
        : Math.min(116, Math.max(66, maxLabelLen * 7 + 18));

      const option: IqcChartOption = {
        animationDuration: 260,
        grid: {
          top: 32,
          right: isCompact ? 46 : 92,
          bottom: showZoom ? 72 : 44,
          left: yLeftPad,
        },
        dataZoom: showZoom
          ? [
              {
                type: "inside",
                start: Math.max(
                  0,
                  Math.round(
                    ((categories.length - (isCompact ? 12 : 24)) /
                      Math.max(1, categories.length)) *
                      100,
                  ),
                ),
                end: 100,
              },
              {
                type: "slider",
                height: 18,
                bottom: 8,
                borderColor: "#cbd5e1",
                fillerColor: "rgba(15, 76, 129, 0.12)",
              },
            ]
          : [],
        tooltip: {
          trigger: "item",
          confine: true,
          backgroundColor: "#0f172a",
          borderColor: "#1e293b",
          textStyle: { color: "#f8fafc", fontSize: 12 },
          extraCssText:
            "max-width: min(300px, calc(100vw - 24px)); white-space: normal;",
          formatter: (params: unknown) => {
            const p = params as { data?: { plottedItem?: PlottedIqcPoint } } | undefined;
            if (!p?.data?.plottedItem) return "";
            return buildTooltipHtml(p.data.plottedItem, "step", unit);
          },
        },
        xAxis: {
          type: "category",
          data: categories,
          boundaryGap: true,
          axisLine: { lineStyle: { color: "#cbd5e1" } },
          axisLabel: {
            color: "#475569",
            fontSize: isCompact ? 10 : 11,
            hideOverlap: true,
          },
        },
        yAxis: {
          type: "category",
          data: orderedLevels,
          boundaryGap: true,
          axisLine: { show: true, lineStyle: { color: "#cbd5e1" } },
          axisTick: { show: true, lineStyle: { color: "#cbd5e1" } },
          splitLine: { show: true, lineStyle: { color: "#e2e8f0", type: "dotted" } },
          axisLabel: {
            color: "#334155",
            fontSize: isCompact ? 11 : 12,
            fontWeight: 600,
          },
        },
        series: [
          {
            name: title,
            type: "line",
            step: "middle",
            connectNulls: false,
            data: seriesData,
            lineStyle: { color: "#0f4c81", width: 2 },
            markArea:
              markAreas.length > 0 ? { silent: true, data: markAreas } : undefined,
            markLine: {
              silent: true,
              symbol: ["none", "none"],
              animation: false,
              data: [...horizontalMarkLines, ...verticalMarkLines],
            },
          },
        ],
      };

      chart.setOption(option, true);
      return;
    }

    // =========================================================================
    // LEVEY-JENNINGS CHART (QUANT)
    // =========================================================================
    const primaryTarget =
      points[points.length - 1]?.target ?? fallbackTarget ?? null;

    // Kiểm tra có thể vẽ theo giá trị thực không (cần mốc có Mean & SD > 0)
    const distinctTargetShapes = new Set<string>();
    for (const item of points) {
      if (item.target?.target_mean != null && item.target?.target_sd != null) {
        distinctTargetShapes.add(
          `${item.target.target_mean}:${item.target.target_sd}`,
        );
      }
    }
    const hasMultipleQuantTargets = distinctTargetShapes.size > 1;

    const canPlotValue =
      ljScale === "value" &&
      primaryTarget?.target_mean != null &&
      primaryTarget?.target_sd != null &&
      Number.isFinite(primaryTarget.target_mean) &&
      Number.isFinite(primaryTarget.target_sd) &&
      primaryTarget.target_sd > 0;

    // Tính dải trục Y (nếu chế độ Giá trị thực có nhiều mốc khác nhau, mở rộng bao trùm mọi mốc ±4SD)
    let center = 0;
    let step = 1;
    let yMin = -4;
    let yMax = 4;

    if (canPlotValue && primaryTarget?.target_mean != null && primaryTarget?.target_sd != null) {
      center = primaryTarget.target_mean;
      step = primaryTarget.target_sd;
      yMin = center - 4 * step;
      yMax = center + 4 * step;

      if (hasMultipleQuantTargets) {
        for (const item of points) {
          const m = item.target?.target_mean;
          const s = item.target?.target_sd;
          if (m != null && s != null && s > 0) {
            yMin = Math.min(yMin, m - 4 * s);
            yMax = Math.max(yMax, m + 4 * s);
          }
          if (item.point.value != null && Number.isFinite(item.point.value)) {
            yMin = Math.min(yMin, item.point.value);
            yMax = Math.max(yMax, item.point.value);
          }
        }
        const pad = Math.max((yMax - yMin) * 0.05, step * 0.5);
        yMin -= pad;
        yMax += pad;
      }
    }

    const categories: string[] = [];
    const seriesData: Array<
      | null
      | {
          value: number;
          plottedItem: PlottedIqcPoint;
          symbol: string;
          symbolSize: number;
          itemStyle: Record<string, unknown>;
          label: Record<string, unknown>;
        }
    > = [];
    const verticalMarkLines: NonNullable<MarkLineComponentOption["data"]> = [];

    // Lưu các phân đoạn theo control_limit_id để vẽ đường Mean/±SD theo từng mốc CLSI C24
    interface LimitSegment {
      startIdx: number;
      endIdx: number;
      mean: number;
      sd: number;
      effectiveFrom: string;
    }
    const segments: LimitSegment[] = [];

    points.forEach((item, idx) => {
      if (idx > 0 && item.breakLineBefore) {
        const gapIdx = categories.length;
        categories.push("");
        seriesData.push(null);
        if (item.dividerLabel) {
          const labelText = item.dividerLabel;
          verticalMarkLines.push({
            xAxis: gapIdx,
            lineStyle: {
              color: item.dividerKind === "lot" ? "#0f4c81" : "#6d28d9",
              width: 1.5,
              type: "dashed",
            },
            label: {
              show: true,
              formatter: () => labelText,
              position: "insideEndTop",
              color: item.dividerKind === "lot" ? "#0f4c81" : "#6d28d9",
              fontSize: 10,
              fontWeight: 600,
              backgroundColor: "rgba(255,255,255,0.92)",
              padding: [2, 4],
              borderRadius: 3,
            },
          });
        }
      } else if (idx > 0 && item.dividerLabel) {
        const labelText = item.dividerLabel;
        verticalMarkLines.push({
          xAxis: categories.length,
          lineStyle: {
            color: item.dividerKind === "lot" ? "#0f4c81" : "#6d28d9",
            width: 1.5,
            type: "dashed",
          },
          label: {
            show: true,
            formatter: () => labelText,
            position: "insideEndTop",
            color: item.dividerKind === "lot" ? "#0f4c81" : "#6d28d9",
            fontSize: 10,
            fontWeight: 600,
            backgroundColor: "rgba(255,255,255,0.92)",
            padding: [2, 4],
            borderRadius: 3,
          },
        });
      }

      const catIdx = categories.length;
      const catLabel = isCompact
        ? formatCompactDayVn(item.point.measured_at)
        : formatShortAxisDateVn(item.point.measured_at);
      categories.push(catLabel);

      if (
        item.target?.target_mean != null &&
        item.target?.target_sd != null &&
        item.target.target_sd > 0
      ) {
        const prevSeg = segments[segments.length - 1];
        if (
          prevSeg &&
          !item.breakLineBefore &&
          prevSeg.mean === item.target.target_mean &&
          prevSeg.sd === item.target.target_sd &&
          prevSeg.endIdx === catIdx - 1
        ) {
          prevSeg.endIdx = catIdx;
        } else {
          segments.push({
            startIdx: catIdx,
            endIdx: catIdx,
            mean: item.target.target_mean,
            sd: item.target.target_sd,
            effectiveFrom: item.target.effective_from,
          });
        }
      }

      const rawY = canPlotValue
        ? (item.point.value ?? center)
        : (item.point.z_score ?? 0);
      const clampedY = Math.max(yMin, Math.min(yMax, rawY));
      const color = pointStatusColor(item.point.status);
      const isExcl = item.point.is_excluded;
      const statusKey = normalizeRunStatus(item.point.status);
      const ruleCodes = item.point.violations.map((v) =>
        v.scope === "ACROSS_LEVEL" ? `${v.rule_code}*` : v.rule_code,
      );

      seriesData.push({
        value: clampedY,
        plottedItem: item,
        symbol: pointSymbolFor(item.point.status, isExcl),
        symbolSize: isExcl
          ? 16
          : statusKey === "REJECT"
            ? 13
            : statusKey === "WARNING"
              ? 12
              : 9,
        itemStyle: {
          color: isExcl ? "#ffffff" : color,
          borderColor: isExcl ? color : "#ffffff",
          borderWidth: 2,
        },
        label: isExcl
          ? {
              show: !isCompact,
              position: (item.point.z_score ?? 0) >= 0 ? "top" : "bottom",
              formatter: "/!\\",
              fontSize: 10,
              fontWeight: 700,
              color,
            }
          : ruleCodes.length > 0 && !isCompact
            ? {
                show: true,
                position: (item.point.z_score ?? 0) >= 0 ? "top" : "bottom",
                formatter: ruleCodes.slice(0, 2).join(", "),
                fontSize: 10,
                fontWeight: 600,
                color,
                backgroundColor: "rgba(255,255,255,0.92)",
                borderColor: color,
                borderWidth: 1,
                borderRadius: 3,
                padding: [1, 4],
              }
            : { show: false },
      });
    });

    const formatRefLabel = (k: number, m: number, s: number): string => {
      const prefix = k === 0 ? "Mean" : `${k > 0 ? "+" : ""}${k}SD`;
      if (!canPlotValue) {
        return isCompact ? prefix : k === 0 ? "Mean (0 SD)" : prefix;
      }
      if (isCompact) return prefix;
      return `${prefix} (${roundHalfUp(m + k * s, 2)})`;
    };

    const refLines: NonNullable<MarkLineComponentOption["data"]> = [];
    const buildSdLinesForRange = (
      m: number,
      s: number,
      range: [number, number] | null,
      showLabel: boolean,
    ) => {
      const specs: Array<{
        k: number;
        color: string;
        width: number;
        type: "solid" | "dashed" | "dotted";
        labelColor: string;
        bold?: boolean;
      }> = [
        { k: 3, color: "#dc2626", width: 1.5, type: "solid", labelColor: "#dc2626", bold: true },
        { k: 2, color: "#d97706", width: 1.25, type: "dashed", labelColor: "#b45309", bold: true },
        { k: 1, color: "#64748b", width: 1, type: "dotted", labelColor: "#475569" },
        { k: 0, color: "#16a34a", width: 2, type: "solid", labelColor: "#15803d", bold: true },
        { k: -1, color: "#64748b", width: 1, type: "dotted", labelColor: "#475569" },
        { k: -2, color: "#d97706", width: 1.25, type: "dashed", labelColor: "#b45309", bold: true },
        { k: -3, color: "#dc2626", width: 1.5, type: "solid", labelColor: "#dc2626", bold: true },
      ];

      for (const spec of specs) {
        const yVal = m + spec.k * s;
        const refText = formatRefLabel(spec.k, m, s);
        if (range) {
          refLines.push([
            {
              coord: [range[0], yVal],
              lineStyle: { color: spec.color, width: spec.width, type: spec.type },
            },
            {
              coord: [range[1], yVal],
              label: showLabel
                ? {
                    show: true,
                    formatter: () => refText,
                    color: spec.labelColor,
                    fontSize: isCompact ? 10 : 11,
                    fontWeight: spec.bold ? 600 : 400,
                  }
                : { show: false },
            },
          ]);
        } else {
          refLines.push({
            yAxis: yVal,
            lineStyle: { color: spec.color, width: spec.width, type: spec.type },
            label: {
              show: showLabel,
              formatter: () => refText,
              color: spec.labelColor,
              fontSize: isCompact ? 10 : 11,
              fontWeight: spec.bold ? 600 : 400,
            },
          });
        }
      }
    };

    const multiTargetRefSeries: LineSeriesOption[] = [];
    const sdBandRatio = step / Math.max(1e-9, yMax - yMin);
    const tightMultiTargetLabels = sdBandRatio < 0.06;

    if (canPlotValue && hasMultipleQuantTargets && segments.length > 1) {
      const specs: Array<{
        k: number;
        color: string;
        width: number;
        type: "solid" | "dashed" | "dotted";
        labelColor: string;
        bold?: boolean;
      }> = [
        { k: 3, color: "#dc2626", width: 1.4, type: "solid", labelColor: "#dc2626", bold: true },
        { k: 2, color: "#d97706", width: 1.2, type: "dashed", labelColor: "#b45309", bold: true },
        { k: 1, color: "#64748b", width: 0.9, type: "dotted", labelColor: "#475569" },
        { k: 0, color: "#16a34a", width: 1.8, type: "solid", labelColor: "#15803d", bold: true },
        { k: -1, color: "#64748b", width: 0.9, type: "dotted", labelColor: "#475569" },
        { k: -2, color: "#d97706", width: 1.2, type: "dashed", labelColor: "#b45309", bold: true },
        { k: -3, color: "#dc2626", width: 1.4, type: "solid", labelColor: "#dc2626", bold: true },
      ];

      // Ánh xạ mỗi category index sang (mean, sd) tương ứng của phân đoạn CLSI C24
      const segByCatIdx = new Map<number, LimitSegment>();
      for (const seg of segments) {
        for (let i = seg.startIdx; i <= seg.endIdx; i++) {
          segByCatIdx.set(i, seg);
        }
      }
      const lastSeg = segments[segments.length - 1];

      for (const spec of specs) {
        const lineData = categories.map((_, catIdx) => {
          const seg = segByCatIdx.get(catIdx);
          return seg ? seg.mean + spec.k * seg.sd : null;
        });
        const showEndLabel =
          !tightMultiTargetLabels || spec.k === 0 || Math.abs(spec.k) === 3;
        const endText = formatRefLabel(spec.k, lastSeg.mean, lastSeg.sd);
        multiTargetRefSeries.push({
          name: `ref_${spec.k}`,
          type: "line",
          step: "middle",
          symbol: "none",
          silent: true,
          connectNulls: false,
          z: 1,
          animation: false,
          tooltip: { show: false },
          lineStyle: { color: spec.color, width: spec.width, type: spec.type },
          endLabel: showEndLabel
            ? {
                show: true,
                distance: 6,
                formatter: () => endText,
                color: spec.labelColor,
                fontSize: isCompact ? 10 : 11,
                fontWeight: spec.bold ? 600 : 400,
              }
            : { show: false },
          data: lineData,
        });
      }
    } else {
      buildSdLinesForRange(center, step, null, true);
    }

    const markAreas: NonNullable<MarkAreaComponentOption["data"]> =
      !canPlotValue || !hasMultipleQuantTargets
        ? [
            [
              {
                yAxis: center - step,
                itemStyle: { color: "rgba(22, 163, 74, 0.05)" },
              },
              { yAxis: center + step },
            ],
            [
              {
                yAxis: center + 2 * step,
                itemStyle: { color: "rgba(217, 119, 6, 0.07)" },
              },
              { yAxis: center + 3 * step },
            ],
            [
              {
                yAxis: center - 3 * step,
                itemStyle: { color: "rgba(217, 119, 6, 0.07)" },
              },
              { yAxis: center - 2 * step },
            ],
            [
              {
                yAxis: center + 3 * step,
                itemStyle: { color: "rgba(220, 38, 38, 0.07)" },
              },
              { yAxis: yMax },
            ],
            [
              {
                yAxis: yMin,
                itemStyle: { color: "rgba(220, 38, 38, 0.07)" },
              },
              { yAxis: center - 3 * step },
            ],
          ]
        : [];

    const option: IqcChartOption = {
      animationDuration: 260,
      grid: {
        top: 30,
        right: isCompact ? 50 : 112,
        bottom: showZoom ? 72 : 44,
        left: isCompact ? 46 : 66,
      },
      dataZoom: showZoom
        ? [
            {
              type: "inside",
              start: Math.max(
                0,
                Math.round(
                  ((categories.length - (isCompact ? 12 : 24)) /
                    Math.max(1, categories.length)) *
                    100,
                ),
              ),
              end: 100,
            },
            {
              type: "slider",
              height: 18,
              bottom: 8,
              borderColor: "#cbd5e1",
              fillerColor: "rgba(15, 76, 129, 0.12)",
            },
          ]
        : [],
      tooltip: {
        trigger: "item",
        confine: true,
        backgroundColor: "#0f172a",
        borderColor: "#1e293b",
        textStyle: { color: "#f8fafc", fontSize: 12 },
        extraCssText:
          "max-width: min(300px, calc(100vw - 24px)); white-space: normal;",
        formatter: (params: unknown) => {
          const p = params as { data?: { plottedItem?: PlottedIqcPoint } } | undefined;
          if (!p?.data?.plottedItem) return "";
          return buildTooltipHtml(p.data.plottedItem, "lj", unit);
        },
      },
      xAxis: {
        type: "category",
        data: categories,
        boundaryGap: true,
        axisLine: { lineStyle: { color: "#cbd5e1" } },
        axisLabel: {
          color: "#475569",
          fontSize: isCompact ? 10 : 11,
          hideOverlap: true,
        },
      },
      yAxis: {
        type: "value",
        min: Number(yMin.toFixed(4)),
        max: Number(yMax.toFixed(4)),
        interval: hasMultipleQuantTargets && canPlotValue ? undefined : step,
        name: isCompact
          ? undefined
          : canPlotValue
            ? `${unit ? unit : title}`
            : "Z-score (SD)",
        nameTextStyle: {
          color: "#475569",
          fontSize: 11,
          fontWeight: 500,
          align: "left",
        },
        axisLine: { show: true, lineStyle: { color: "#cbd5e1" } },
        axisLabel: {
          color: "#475569",
          fontSize: isCompact ? 10 : 11,
          formatter: (val: number) =>
            canPlotValue
              ? roundHalfUp(val, 2)
              : `${val > 0 ? "+" : ""}${roundHalfUp(val, 0)}SD`,
        },
        splitLine: { show: false },
      },
      series: [
        ...multiTargetRefSeries,
        {
          name: title,
          type: "line",
          connectNulls: false,
          smooth: false,
          z: 3,
          data: seriesData,
          lineStyle: { color: "#0f4c81", width: 2 },
          markArea:
            markAreas.length > 0 ? { silent: true, data: markAreas } : undefined,
          markLine: {
            silent: true,
            symbol: ["none", "none"],
            animation: false,
            data: [...refLines, ...verticalMarkLines],
          },
        },
      ],
    };

    chart.setOption(option, true);
  }, [
    chartMode,
    ljScale,
    title,
    unit,
    points,
    fallbackTarget,
    isCompact,
  ]);

  const ariaLabel =
    chartMode === "step"
      ? `Biểu đồ Step Chart theo bậc cho ${title} (${points.length} điểm)`
      : `Biểu đồ Levey-Jennings cho ${title} với các đường chuẩn Mean, ±1SD, ±2SD, ±3SD (${points.length} điểm)`;

  return (
    <div className="min-w-0 w-full overflow-hidden">
      <div
        ref={containerRef}
        style={{ height: isCompact ? Math.min(height, 340) : height }}
        className="w-full"
        role="img"
        aria-label={ariaLabel}
        data-testid={chartMode === "step" ? "iqc-step-chart" : "iqc-lj-chart"}
      />
      {points.length === 0 && fallbackTarget ? (
        <p className="mt-1 text-center text-[11px] text-muted-foreground">
          Chưa có điểm chạy trong khoảng ngày chọn — biểu đồ đang hiển thị sẵn khung mục
          tiêu hiệu lực từ {formatDateVn(fallbackTarget.effective_from)}.
        </p>
      ) : null}
    </div>
  );
}
