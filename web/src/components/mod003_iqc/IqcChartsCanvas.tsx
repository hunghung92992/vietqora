import * as React from "react";
import * as echarts from "echarts/core";
import {
  LineChart,
  ScatterChart,
  type LineSeriesOption,
  type ScatterSeriesOption,
} from "echarts/charts";
import {
  DataZoomComponent,
  GridComponent,
  LegendComponent,
  MarkAreaComponent,
  MarkLineComponent,
  TooltipComponent,
  type DataZoomComponentOption,
  type GridComponentOption,
  type LegendComponentOption,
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
  formatZScore,
  normalizeRunStatus,
} from "@/components/mod003_iqc/constants";
import {
  type ChartSeriesInput,
  type DividerMarker,
  LEVEL_STYLES,
  type PlottedIqcPoint,
  type StepCompatibilityInfo,
  buildChartTimeline,
  computeStepDelta,
  formatClinicalNumber,
} from "@/components/mod003_iqc/chart-multi-utils";
import type { IqcTargetDto } from "@/lib/types";

echarts.use([
  LineChart,
  ScatterChart,
  LegendComponent,
  GridComponent,
  TooltipComponent,
  MarkLineComponent,
  MarkAreaComponent,
  DataZoomComponent,
  CanvasRenderer,
]);

type IqcChartOption = echarts.ComposeOption<
  | LineSeriesOption
  | ScatterSeriesOption
  | LegendComponentOption
  | GridComponentOption
  | TooltipComponentOption
  | MarkLineComponentOption
  | MarkAreaComponentOption
  | DataZoomComponentOption
>;

export type { PlottedIqcPoint };

export interface IqcChartsCanvasProps {
  chartMode: "lj" | "step";
  ljScale: "value" | "sdi";
  stepScale: "raw" | "delta";
  title: string;
  unit: string | null;
  seriesList: ChartSeriesInput[];
  stepCompatibility: StepCompatibilityInfo;
  fallbackTarget: IqcTargetDto | null;
  hiddenSeries: ReadonlySet<string>;
  onHiddenSeriesChange?: (hidden: Set<string>) => void;
  isViewer?: boolean;
  hasCapaModule?: boolean;
  height?: number;
  onSelectPoint?: (item: PlottedIqcPoint) => void;
}

function statusBadgeColors(status: string): { bg: string; fg: string } {
  switch (normalizeRunStatus(status)) {
    case "REJECT":
      return { bg: "rgba(220,38,38,0.22)", fg: "#fca5a5" };
    case "WARNING":
      return { bg: "rgba(217,119,6,0.25)", fg: "#fcd34d" };
    case "PASS":
      return { bg: "rgba(22,163,74,0.22)", fg: "#86efac" };
    default:
      return { bg: "rgba(100,116,139,0.25)", fg: "#cbd5e1" };
  }
}

function formatStepDeltaLabel(delta: number): string {
  if (delta === 0) return "0 bậc (Đúng đích)";
  return `${delta > 0 ? "+" : ""}${delta} bậc`;
}

function buildAxisTooltipHtml(
  items: PlottedIqcPoint[],
  chartMode: "lj" | "step",
  unit: string | null,
  fallbackTarget: IqcTargetDto | null,
  isViewer: boolean,
  hasCapaModule: boolean,
): string {
  if (items.length === 0) return "";
  const sorted = [...items].sort((a, b) => {
    if (a.levelNo !== b.levelNo) return a.levelNo - b.levelNo;
    return a.lotNumber.localeCompare(b.lotNumber, "vi");
  });

  const headerTime = escapeHtml(formatDateTimeVn(sorted[0].point.measured_at));
  const unitSuffix = unit ? ` ${escapeHtml(unit)}` : "";
  const countBadge =
    sorted.length > 1
      ? `<span style="font-size:10px;font-weight:600;background:#1e293b;color:#93c5fd;padding:1px 6px;border-radius:999px">${sorted.length} điểm</span>`
      : "";

  const blocks = sorted
    .map((item) => {
      const { point, target, lotNumber, levelNo } = item;
      const lvlColor = LEVEL_STYLES[levelNo].stroke;
      const stKey = normalizeRunStatus(point.status);
      const stMeta = IQC_STATUS_META[stKey];
      const stPalette = statusBadgeColors(point.status);

      const statusPill = `<span style="font-size:10px;font-weight:700;background:${stPalette.bg};color:${stPalette.fg};padding:1px 5px;border-radius:4px">${escapeHtml(stMeta.label)}</span>`;
      const exclPill = point.is_excluded
        ? `<span style="font-size:10px;font-weight:700;background:rgba(217,119,6,0.25);color:#fde68a;padding:1px 5px;border-radius:4px">/!\\ Loại trừ</span>`
        : "";

      let metricsHtml = "";
      if (chartMode === "lj") {
        const valText =
          point.value !== null
            ? `${formatClinicalNumber(point.value, 2, 4)}${unitSuffix}`
            : "—";
        const zText = escapeHtml(formatZScore(point.z_score));
        const targetInfo =
          target?.target_mean != null && target?.target_sd != null
            ? `Mean <strong>${formatClinicalNumber(target.target_mean, 2, 4)}</strong> · SD <strong>${formatClinicalNumber(target.target_sd, 3, 4)}</strong>`
            : `<span style="color:#94a3b8">Chưa có Mean/SD</span>`;
        metricsHtml = `
          <div style="display:flex;flex-wrap:wrap;gap:4px 10px;font-variant-numeric:tabular-nums">
            <span>Giá trị: <strong>${valText}</strong></span>
            <span>Z: <strong>${zText}</strong></span>
          </div>
          <div style="color:#cbd5e1;font-size:11px;font-variant-numeric:tabular-nums">${targetInfo}</div>
        `;
      } else {
        const deltaInfo = computeStepDelta(item, fallbackTarget?.step_target);
        const valText = escapeHtml(point.qual_value ?? "—");
        const targetInfo = deltaInfo
          ? `Đích <strong>${escapeHtml(deltaInfo.expectedLabel)}</strong> (±${deltaInfo.tolerance} bậc) · Δ: <strong>${escapeHtml(formatStepDeltaLabel(deltaInfo.delta))}</strong>`
          : `<span style="color:#94a3b8">Chưa có đích bậc</span>`;
        metricsHtml = `
          <div>Giá trị: <strong>${valText}</strong></div>
          <div style="color:#cbd5e1;font-size:11px">${targetInfo}</div>
        `;
      }

      const violationsHtml =
        point.violations.length > 0
          ? `<div style="margin-top:2px;font-size:11px">Luật vi phạm: <strong style="color:#fca5a5">${point.violations
              .map((v) => escapeHtml(formatRuleBadgeLabel(v.rule_code, v.scope)))
              .join(", ")}</strong></div>`
          : "";

      const actorDisplay = escapeHtml(point.actor_name?.trim() || "—");
      const metaExtra: string[] = [`Người nhập: <strong>${actorDisplay}</strong>`];
      if (point.is_locked) metaExtra.push(`<span style="color:#c4b5fd">Đã chốt sổ</span>`);
      if (point.is_excluded && point.exclude_reason) {
        metaExtra.push(`<span style="color:#fde68a">Lý do: ${escapeHtml(point.exclude_reason)}</span>`);
      }

      return `
        <div style="padding:3px 0;border-top:1px solid #1e293b">
          <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:1px">
            <span style="display:inline-flex;align-items:center;gap:5px;font-weight:700">
              <span style="display:inline-block;width:8px;height:8px;border-radius:999px;background:${lvlColor};border:1px solid #fff"></span>
              <span>Mức ${levelNo}</span>
              <span style="color:#94a3b8">·</span>
              <span style="font-family:monospace;color:#e2e8f0;font-weight:600">${escapeHtml(lotNumber)}</span>
            </span>
            <span style="display:inline-flex;align-items:center;gap:4px">${statusPill}${exclPill}</span>
          </div>
          ${metricsHtml}
          ${violationsHtml}
          <div style="margin-top:1px;font-size:11px;color:#cbd5e1;display:flex;flex-wrap:wrap;gap:2px 8px">${metaExtra.join(" · ")}</div>
        </div>
      `;
    })
    .join("");

  const footerHint = isViewer
    ? "Nhấn vào điểm để xem chi tiết"
    : hasCapaModule
      ? "Nhấn vào điểm để mở chi tiết / ghi chú / SKPH"
      : "Nhấn vào điểm để mở chi tiết / ghi chú";

  return `
    <div style="min-width:220px;max-width:350px;line-height:1.36;white-space:normal">
      <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;font-weight:700;margin-bottom:2px">
        <span>${headerTime}</span>
        ${countBadge}
      </div>
      ${blocks}
      <div style="margin-top:3px;padding-top:3px;border-top:1px solid #1e293b;font-size:10px;color:#94a3b8">
        ${footerHint}
      </div>
    </div>
  `;
}

function buildVerticalMarkLines(
  dividers: DividerMarker[],
  totalSlots: number,
  isCompact: boolean,
): NonNullable<MarkLineComponentOption["data"]> {
  const minGap = Math.max(2, Math.round(totalSlots * (isCompact ? 0.22 : 0.12)));
  const lastTierSlot = [-999, -999];

  return dividers.map((div) => {
    const color = div.kind === "lot" ? "#0f4c81" : "#6d28d9";
    let showLabel = true;
    let tier = 0;

    if (div.slotIdx - lastTierSlot[0] >= minGap) {
      tier = 0;
      lastTierSlot[0] = div.slotIdx;
    } else if (!isCompact && div.slotIdx - lastTierSlot[1] >= minGap) {
      tier = 1;
      lastTierSlot[1] = div.slotIdx;
    } else {
      showLabel = false;
    }

    const labelText = isCompact ? div.compactLabel : div.label;
    return {
      xAxis: div.slotIdx,
      lineStyle: {
        color,
        width: 1.4,
        type: "dashed",
      },
      label: {
        show: showLabel,
        formatter: () => labelText,
        position: "insideEndTop",
        distance: tier === 0 ? 4 : 22,
        color,
        fontSize: 10,
        fontWeight: 600,
        backgroundColor: "rgba(255,255,255,0.94)",
        borderColor: color,
        borderWidth: 0.6,
        padding: [2, 4],
        borderRadius: 3,
      },
    };
  });
}

export function IqcChartsCanvas({
  chartMode,
  ljScale,
  stepScale,
  title,
  unit,
  seriesList,
  stepCompatibility,
  fallbackTarget,
  hiddenSeries,
  onHiddenSeriesChange,
  isViewer = false,
  hasCapaModule = false,
  height = 430,
  onSelectPoint,
}: IqcChartsCanvasProps) {
  const containerRef = React.useRef<HTMLDivElement | null>(null);
  const chartRef = React.useRef<echarts.ECharts | null>(null);
  const onSelectRef = React.useRef(onSelectPoint);
  onSelectRef.current = onSelectPoint;
  const onHiddenChangeRef = React.useRef(onHiddenSeriesChange);
  onHiddenChangeRef.current = onHiddenSeriesChange;

  const [containerWidth, setContainerWidth] = React.useState<number>(900);
  const isCompact = containerWidth < 560;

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

    chart.on("legendselectchanged", (rawParams: unknown) => {
      const params = rawParams as { selected?: Record<string, boolean> } | undefined;
      if (!params?.selected) return;
      const nextHidden = new Set<string>();
      for (const [name, visible] of Object.entries(params.selected)) {
        if (!visible) nextHidden.add(name);
      }
      onHiddenChangeRef.current?.(nextHidden);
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

  const totalPoints = React.useMemo(
    () => seriesList.reduce((acc, s) => acc + s.points.length, 0),
    [seriesList],
  );

  React.useEffect(() => {
    const chart = chartRef.current;
    if (!chart) return;

    const visibleSeries = seriesList.filter((s) => !hiddenSeries.has(s.seriesName));
    const { slots, dividers, lotBridges } = buildChartTimeline(visibleSeries);
    const categories =
      slots.length > 0
        ? slots.map((s) =>
            isCompact
              ? formatCompactDayVn(s.measuredAt)
              : formatShortAxisDateVn(s.measuredAt),
          )
        : [""];
    const showZoom = slots.length > (isCompact ? 12 : 26);

    const legendSelected: Record<string, boolean> = {};
    const legendData = seriesList.map((s) => {
      legendSelected[s.seriesName] = !hiddenSeries.has(s.seriesName);
      return {
        name: s.seriesName,
        icon: s.lotStyle.symbol,
        itemStyle: {
          color: s.levelStyle.stroke,
          borderColor: "#ffffff",
          borderWidth: 1,
        },
        lineStyle: {
          color: s.levelStyle.stroke,
          width: 2,
          type: s.lotStyle.lineType,
        },
      };
    });

    const verticalMarkLines = buildVerticalMarkLines(
      dividers,
      slots.length,
      isCompact,
    );

    const sharedTooltip: TooltipComponentOption = {
      trigger: "axis",
      axisPointer: {
        type: "line",
        lineStyle: { color: "#64748b", width: 1, type: "dashed" },
      },
      confine: true,
      backgroundColor: "#0f172a",
      borderColor: "#1e293b",
      textStyle: { color: "#f8fafc", fontSize: 12 },
      extraCssText:
        "max-width: min(360px, calc(100vw - 24px)); max-height: min(420px, 82vh); overflow-y: auto; white-space: normal;",
      formatter: (rawParams: unknown) => {
        const arr = Array.isArray(rawParams) ? rawParams : [rawParams];
        const byId = new Map<string, PlottedIqcPoint>();
        for (const entry of arr) {
          const item = (entry as { data?: { plottedItem?: PlottedIqcPoint } })
            ?.data?.plottedItem;
          if (item && !byId.has(item.point.id)) {
            byId.set(item.point.id, item);
          }
        }
        return buildAxisTooltipHtml(
          Array.from(byId.values()),
          chartMode,
          unit,
          fallbackTarget,
          isViewer,
          hasCapaModule,
        );
      },
    };

    const sharedLegend: LegendComponentOption = {
      show: seriesList.length > 0,
      type: "scroll",
      top: 0,
      left: 4,
      right: 4,
      itemGap: isCompact ? 10 : 14,
      itemWidth: 18,
      itemHeight: 10,
      pageIconSize: 11,
      textStyle: {
        color: "#334155",
        fontSize: isCompact ? 11 : 12,
        fontWeight: 500,
      },
      selected: legendSelected,
      data: legendData,
    };

    const sharedDataZoom: DataZoomComponentOption[] = showZoom
      ? [
          {
            type: "inside",
            start: Math.max(
              0,
              Math.round(
                ((slots.length - (isCompact ? 12 : 24)) /
                  Math.max(1, slots.length)) *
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
      : [];

    // Đếm tổng số điểm vi phạm để tránh chồng nhãn trên màn hình nhiều điểm
    const totalViolatedPoints = visibleSeries.reduce(
      (sum, s) =>
        sum +
        s.points.filter(
          (p) => !p.point.is_excluded && p.point.violations.length > 0,
        ).length,
      0,
    );
    const showRuleLabels = !isCompact && totalViolatedPoints <= 18;

    // =========================================================================
    // 1. STEP CHART (SEMI_QUANT / QUAL) — ĐA MỨC & ĐA LÔ (RAW | DELTA)
    // =========================================================================
    if (chartMode === "step") {
      const effectiveStepScale: "raw" | "delta" =
        stepScale === "raw" && stepCompatibility.canUseRawScale
          ? "raw"
          : "delta";
      const orderedLevels = stepCompatibility.orderedLevels;

      const slotIndexByPointId = new Map<string, number>();
      for (const slot of slots) {
        for (const item of slot.items) {
          slotIndexByPointId.set(item.point.id, slot.slotIdx);
        }
      }

      const resolveStepY = (item: PlottedIqcPoint): number | null => {
        if (effectiveStepScale === "delta") {
          const d = computeStepDelta(item, fallbackTarget?.step_target);
          return d ? d.delta : null;
        }
        if (
          item.point.qual_value != null &&
          orderedLevels.includes(item.point.qual_value)
        ) {
          return orderedLevels.indexOf(item.point.qual_value);
        }
        if (
          typeof item.point.value === "number" &&
          Number.isFinite(item.point.value)
        ) {
          return Math.max(
            0,
            Math.min(orderedLevels.length - 1, Math.round(item.point.value)),
          );
        }
        return null;
      };

      let minDelta = -Math.max(2, stepCompatibility.maxTolerance + 1);
      let maxDelta = Math.max(2, stepCompatibility.maxTolerance + 1);
      if (effectiveStepScale === "delta") {
        for (const s of visibleSeries) {
          for (const item of s.points) {
            const y = resolveStepY(item);
            if (y === null) continue;
            minDelta = Math.min(minDelta, y - 1);
            maxDelta = Math.max(maxDelta, y + 1);
          }
        }
      }

      const horizontalMarkLines: NonNullable<MarkLineComponentOption["data"]> = [];
      const markAreas: NonNullable<MarkAreaComponentOption["data"]> = [];
      let maxRightLabelLen = 6;

      if (effectiveStepScale === "delta") {
        const zeroLabel = isCompact ? "Đích (0)" : "Đích (0 bậc)";
        maxRightLabelLen = Math.max(maxRightLabelLen, zeroLabel.length);
        horizontalMarkLines.push({
          yAxis: 0,
          lineStyle: { color: "#16a34a", width: 2, type: "solid" },
          label: {
            formatter: () => zeroLabel,
            color: "#15803d",
            fontSize: 11,
            fontWeight: 700,
          },
        });

        const tol = stepCompatibility.maxTolerance;
        if (tol > 0) {
          markAreas.push([
            { yAxis: -tol, itemStyle: { color: "rgba(22, 163, 74, 0.09)" } },
            { yAxis: tol },
          ]);
          const tolSuffix =
            stepCompatibility.commonTolerance === null ? " (tối đa)" : "";
          const posLabel = isCompact ? `+${tol}` : `+${tol} bậc${tolSuffix}`;
          const negLabel = isCompact ? `-${tol}` : `-${tol} bậc${tolSuffix}`;
          maxRightLabelLen = Math.max(maxRightLabelLen, posLabel.length);
          horizontalMarkLines.push({
            yAxis: tol,
            lineStyle: { color: "#d97706", width: 1.2, type: "dashed" },
            label: {
              formatter: () => posLabel,
              color: "#b45309",
              fontSize: 10,
            },
          });
          horizontalMarkLines.push({
            yAxis: -tol,
            lineStyle: { color: "#d97706", width: 1.2, type: "dashed" },
            label: {
              formatter: () => negLabel,
              color: "#b45309",
              fontSize: 10,
            },
          });
        }
      } else {
        // Thang bậc gốc: gom theo cùng vị trí bậc (idx) để không vẽ chồng 2 đường trùng Y
        const expectedByIdx = new Map<
          number,
          { idx: number; expected: string; tolerance: number; levels: number[] }
        >();
        for (const s of visibleSeries.length > 0 ? visibleSeries : seriesList) {
          const st =
            s.targets[s.targets.length - 1]?.step_target ??
            s.chain.target?.step_target ??
            fallbackTarget?.step_target ??
            null;
          if (!st) continue;
          const idx = orderedLevels.indexOf(st.expected);
          if (idx < 0) continue;
          const existing = expectedByIdx.get(idx);
          if (existing) {
            if (!existing.levels.includes(s.chain.level_no)) {
              existing.levels.push(s.chain.level_no);
              existing.levels.sort((a, b) => a - b);
            }
            existing.tolerance = Math.max(existing.tolerance, st.tolerance_steps);
          } else {
            expectedByIdx.set(idx, {
              idx,
              expected: st.expected,
              tolerance: st.tolerance_steps,
              levels: [s.chain.level_no],
            });
          }
        }

        const targetsList = Array.from(expectedByIdx.values());
        if (targetsList.length === 1) {
          const single = targetsList[0];
          const lbl = isCompact ? "Đích" : `Đích: ${single.expected}`;
          maxRightLabelLen = Math.max(maxRightLabelLen, lbl.length);
          horizontalMarkLines.push({
            yAxis: single.idx,
            lineStyle: { color: "#16a34a", width: 2, type: "solid" },
            label: {
              position: isCompact ? "insideEndTop" : "end",
              formatter: () => lbl,
              color: "#15803d",
              fontSize: 11,
              fontWeight: 700,
              backgroundColor: isCompact ? "rgba(255,255,255,0.9)" : undefined,
              padding: isCompact ? [1, 3] : undefined,
              borderRadius: isCompact ? 3 : undefined,
            },
          });
          const bandLow = Math.max(0, single.idx - single.tolerance);
          const bandHigh = Math.min(
            orderedLevels.length - 1,
            single.idx + single.tolerance,
          );
          markAreas.push([
            {
              yAxis: orderedLevels[bandLow],
              itemStyle: { color: "rgba(22, 163, 74, 0.10)" },
            },
            { yAxis: orderedLevels[bandHigh] },
          ]);
          if (single.tolerance > 0) {
            if (single.idx + single.tolerance <= orderedLevels.length - 1) {
              const pLbl = isCompact
                ? `+${single.tolerance}`
                : `+${single.tolerance} bậc`;
              maxRightLabelLen = Math.max(maxRightLabelLen, pLbl.length);
              horizontalMarkLines.push({
                yAxis: single.idx + single.tolerance,
                lineStyle: { color: "#d97706", width: 1.2, type: "dashed" },
                label: {
                  formatter: () => pLbl,
                  color: "#b45309",
                  fontSize: 10,
                },
              });
            }
            if (single.idx - single.tolerance >= 0) {
              const nLbl = isCompact
                ? `-${single.tolerance}`
                : `-${single.tolerance} bậc`;
              maxRightLabelLen = Math.max(maxRightLabelLen, nLbl.length);
              horizontalMarkLines.push({
                yAxis: single.idx - single.tolerance,
                lineStyle: { color: "#d97706", width: 1.2, type: "dashed" },
                label: {
                  formatter: () => nLbl,
                  color: "#b45309",
                  fontSize: 10,
                },
              });
            }
          }
        } else {
          for (const tgt of targetsList) {
            const primaryLvl = tgt.levels[0] as 1 | 2 | 3;
            const strokeColor = LEVEL_STYLES[primaryLvl].stroke;
            const lvlPrefix = tgt.levels.map((l) => `L${l}`).join("/");
            const lbl = isCompact
              ? `${lvlPrefix}: ${tgt.expected}`
              : `Đích ${lvlPrefix}: ${tgt.expected}`;
            horizontalMarkLines.push({
              yAxis: tgt.idx,
              lineStyle: { color: strokeColor, width: 1.6, type: "dashed" },
              label: {
                position: "insideEndTop",
                formatter: () => lbl,
                color: strokeColor,
                fontSize: 10,
                fontWeight: 600,
                backgroundColor: "rgba(255,255,255,0.92)",
                padding: [1, 4],
                borderRadius: 3,
              },
            });
          }
        }
      }

      const seriesOptions: Array<LineSeriesOption | ScatterSeriesOption> = [
        {
          name: "__iqc_reference_frame",
          type: "line",
          silent: true,
          symbol: "none",
          tooltip: { show: false },
          z: 1,
          data: [],
          markArea:
            markAreas.length > 0 ? { silent: true, data: markAreas } : undefined,
          markLine: {
            silent: true,
            symbol: ["none", "none"],
            animation: false,
            data: [...horizontalMarkLines, ...verticalMarkLines],
          },
        },
      ];

      // Cầu nối qua lô khi reset_on_lot_change = false
      for (const link of lotBridges) {
        const yFrom = resolveStepY(link.fromItem);
        const yTo = resolveStepY(link.toItem);
        if (yFrom === null || yTo === null) continue;
        seriesOptions.push({
          name: `__bridge_${link.levelNo}_${link.fromSlot}_${link.toSlot}`,
          type: "line",
          step: "middle",
          symbol: "none",
          silent: true,
          z: 2,
          tooltip: { show: false },
          lineStyle: {
            color: LEVEL_STYLES[link.levelNo].stroke,
            width: 1.5,
            type: "dashed",
            opacity: 0.65,
          },
          data: [
            [link.fromSlot, yFrom],
            [link.toSlot, yTo],
          ],
        });
      }

      for (const s of seriesList) {
        const lineData: Array<Record<string, unknown>> = [];
        const excludedData: Array<Record<string, unknown>> = [];

        const orderedPts = [...s.points].sort((a, b) => {
          const sa = slotIndexByPointId.get(a.point.id) ?? 0;
          const sb = slotIndexByPointId.get(b.point.id) ?? 0;
          return sa - sb;
        });

        for (const item of orderedPts) {
          const slotIdx = slotIndexByPointId.get(item.point.id);
          if (slotIdx === undefined) continue;
          const yVal = resolveStepY(item);
          if (yVal === null) {
            lineData.push({ value: [slotIdx, null] });
            continue;
          }
          const statusKey = normalizeRunStatus(item.point.status);
          const isReject = statusKey === "REJECT";
          const isWarn = statusKey === "WARNING";

          if (item.point.is_excluded) {
            lineData.push({ value: [slotIdx, null] });
            const borderColor = isReject
              ? "#dc2626"
              : isWarn
                ? "#d97706"
                : s.levelStyle.stroke;
            excludedData.push({
              value: [slotIdx, yVal],
              plottedItem: item,
              symbol: s.lotStyle.symbol,
              symbolSize: 12,
              itemStyle: {
                color: "#ffffff",
                borderColor,
                borderWidth: 2.2,
              },
              label: !isCompact
                ? {
                    show: true,
                    position: "top",
                    formatter: "/!\\",
                    fontSize: 9,
                    fontWeight: 700,
                    color: "#b45309",
                  }
                : { show: false },
            });
          } else {
            lineData.push({
              value: [slotIdx, yVal],
              plottedItem: item,
              symbol: s.lotStyle.symbol,
              symbolSize: isReject ? 12 : isWarn ? 11 : 8.5,
              itemStyle: isReject
                ? {
                    color: s.levelStyle.stroke,
                    borderColor: "#dc2626",
                    borderWidth: 3.2,
                    shadowColor: "rgba(220, 38, 38, 0.58)",
                    shadowBlur: 10,
                  }
                : isWarn
                  ? {
                      color: s.levelStyle.stroke,
                      borderColor: "#d97706",
                      borderWidth: 2.8,
                      shadowColor: "rgba(217, 119, 6, 0.52)",
                      shadowBlur: 9,
                    }
                  : {
                      color: s.levelStyle.stroke,
                      borderColor: "#ffffff",
                      borderWidth: 1.5,
                    },
              label:
                showRuleLabels && item.point.violations.length > 0
                  ? {
                      show: true,
                      position: "top",
                      formatter: "Lệch bậc",
                      fontSize: 9,
                      fontWeight: 600,
                      color: "#dc2626",
                      backgroundColor: "rgba(255,255,255,0.92)",
                      borderColor: "#dc2626",
                      borderWidth: 1,
                      borderRadius: 3,
                      padding: [1, 3],
                    }
                  : { show: false },
            });
          }
        }

        seriesOptions.push({
          name: s.seriesName,
          type: "line",
          step: "middle",
          connectNulls: false,
          z: 3,
          symbol: s.lotStyle.symbol,
          lineStyle: {
            color: s.levelStyle.stroke,
            width: 2,
            type: s.lotStyle.lineType,
          },
          itemStyle: { color: s.levelStyle.stroke },
          data: lineData,
        });

        if (excludedData.length > 0) {
          seriesOptions.push({
            name: s.seriesName,
            type: "scatter",
            z: 4,
            data: excludedData,
          });
        }
      }

      const maxLabelLen =
        effectiveStepScale === "delta"
          ? 8
          : orderedLevels.reduce((m, s) => Math.max(m, s.length), 4);
      const yLeftPad = isCompact
        ? Math.min(74, Math.max(50, maxLabelLen * 6 + 12))
        : Math.min(120, Math.max(70, maxLabelLen * 7 + 16));
      const yRightPad = isCompact
        ? Math.min(64, Math.max(40, maxRightLabelLen * 6 + 10))
        : Math.min(148, Math.max(88, maxRightLabelLen * 7 + 16));

      const option: IqcChartOption = {
        animationDuration: 240,
        legend: sharedLegend,
        grid: {
          top: isCompact ? 44 : 56,
          right: yRightPad,
          bottom: showZoom ? 72 : 42,
          left: yLeftPad,
        },
        dataZoom: sharedDataZoom,
        tooltip: sharedTooltip,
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
        yAxis:
          effectiveStepScale === "delta"
            ? {
                type: "value",
                min: minDelta,
                max: maxDelta,
                interval: 1,
                name: isCompact ? undefined : "Độ lệch (Δ bậc)",
                nameGap: 10,
                nameTextStyle: {
                  color: "#475569",
                  fontSize: 11,
                  fontWeight: 500,
                },
                axisLine: { show: true, lineStyle: { color: "#cbd5e1" } },
                axisTick: { show: true, lineStyle: { color: "#cbd5e1" } },
                splitLine: {
                  show: true,
                  lineStyle: { color: "#e2e8f0", type: "dotted" },
                },
                axisLabel: {
                  color: "#334155",
                  fontSize: isCompact ? 10 : 11,
                  fontWeight: 600,
                  formatter: (val: number) =>
                    val === 0
                      ? "0 (Đích)"
                      : `${val > 0 ? "+" : ""}${Math.round(val)}`,
                },
              }
            : {
                type: "category",
                data: orderedLevels,
                boundaryGap: true,
                axisLine: { show: true, lineStyle: { color: "#cbd5e1" } },
                axisTick: { show: true, lineStyle: { color: "#cbd5e1" } },
                splitLine: {
                  show: true,
                  lineStyle: { color: "#e2e8f0", type: "dotted" },
                },
                axisLabel: {
                  color: "#334155",
                  fontSize: isCompact ? 11 : 12,
                  fontWeight: 600,
                },
              },
        series: seriesOptions,
      };

      chart.setOption(option, true);
      return;
    }

    // =========================================================================
    // 2. LEVEY-JENNINGS CHART (QUANT) — ĐA MỨC & ĐA LÔ (SDI | GIÁ TRỊ THỰC)
    // =========================================================================
    const visibleLevels = new Set(seriesList.map((s) => s.chain.level_no));
    const activeVisibleSeries =
      visibleSeries.length > 0 ? visibleSeries : seriesList;

    // Ưu tiên mục tiêu của điểm thực tế mới nhất đang hiển thị (tránh lệch đường chuẩn khi lô/mốc mới chưa có điểm)
    let latestPlottedTarget: IqcTargetDto | null = null;
    for (let i = slots.length - 1; i >= 0 && !latestPlottedTarget; i--) {
      const slotItems = slots[i].items;
      for (let j = slotItems.length - 1; j >= 0; j--) {
        const tgt = slotItems[j].target;
        if (
          tgt?.target_mean != null &&
          tgt?.target_sd != null &&
          Number.isFinite(tgt.target_mean) &&
          Number.isFinite(tgt.target_sd) &&
          tgt.target_sd > 0
        ) {
          latestPlottedTarget = tgt;
          break;
        }
      }
    }

    const activeChainFallbackTarget =
      activeVisibleSeries.find((s) => (s.chain.is_active_on_day ?? true) && s.chain.target)
        ?.chain.target ??
      activeVisibleSeries[activeVisibleSeries.length - 1]?.targets.slice(-1)[0] ??
      activeVisibleSeries[activeVisibleSeries.length - 1]?.chain.target ??
      fallbackTarget ??
      null;

    const primaryTarget = latestPlottedTarget ?? activeChainFallbackTarget;

    // Phân đoạn bậc thang đường chuẩn theo từng slot hiển thị (dùng trước để xác định có >1 phân đoạn thực tế không)
    interface LimitSegment {
      startIdx: number;
      endIdx: number;
      mean: number;
      sd: number;
    }
    const segments: LimitSegment[] = [];
    slots.forEach((slot) => {
      const targetHolder = [...slot.items]
        .reverse()
        .find(
          (it) =>
            it.target?.target_mean != null &&
            it.target?.target_sd != null &&
            it.target.target_sd > 0,
        );
      if (
        !targetHolder ||
        targetHolder.target?.target_mean == null ||
        targetHolder.target?.target_sd == null
      ) {
        return;
      }
      const m = targetHolder.target.target_mean;
      const sd = targetHolder.target.target_sd;
      const prev = segments[segments.length - 1];
      if (
        prev &&
        prev.mean === m &&
        prev.sd === sd &&
        prev.endIdx === slot.slotIdx - 1
      ) {
        prev.endIdx = slot.slotIdx;
      } else {
        segments.push({
          startIdx: slot.slotIdx,
          endIdx: slot.slotIdx,
          mean: m,
          sd,
        });
      }
    });

    const distinctSegmentShapes = new Set(
      segments.map((seg) => `${seg.mean}:${seg.sd}`),
    );
    const hasSteppedValueTargets =
      segments.length > 1 && distinctSegmentShapes.size > 1;

    const canPlotValue =
      visibleLevels.size === 1 &&
      ljScale === "value" &&
      primaryTarget?.target_mean != null &&
      primaryTarget?.target_sd != null &&
      Number.isFinite(primaryTarget.target_mean) &&
      Number.isFinite(primaryTarget.target_sd) &&
      primaryTarget.target_sd > 0;

    let center = 0;
    let step = 1;
    let yMin = -4;
    let yMax = 4;

    if (canPlotValue) {
      const baseSeg = segments.length === 1 ? segments[0] : null;
      center = baseSeg?.mean ?? primaryTarget!.target_mean!;
      step = baseSeg?.sd ?? primaryTarget!.target_sd!;
      yMin = center - 4 * step;
      yMax = center + 4 * step;

      if (hasSteppedValueTargets) {
        // Giữ khung trục Y bám đúng ±4SD của mọi phân đoạn mục tiêu (không để 1 lỗi nhập/điểm loại trừ bóp dẹt đồ thị)
        yMin = Infinity;
        yMax = -Infinity;
        for (const seg of segments) {
          yMin = Math.min(yMin, seg.mean - 4 * seg.sd);
          yMax = Math.max(yMax, seg.mean + 4 * seg.sd);
        }
        const pad = Math.max((yMax - yMin) * 0.04, step * 0.35);
        yMin -= pad;
        yMax += pad;
      }
    }

    const slotIndexByPointId = new Map<string, number>();
    for (const slot of slots) {
      for (const item of slot.items) {
        slotIndexByPointId.set(item.point.id, slot.slotIdx);
      }
    }

    const resolveLjY = (item: PlottedIqcPoint): number | null => {
      const rawY = canPlotValue ? item.point.value : item.point.z_score;
      if (rawY === null || !Number.isFinite(rawY)) return null;
      return Math.max(yMin, Math.min(yMax, rawY));
    };

    const valueDecimals = step < 0.01 ? 4 : step < 0.1 ? 3 : 2;

    const formatRefLabel = (k: number, m: number, s: number): string => {
      const prefix = k === 0 ? "Mean" : `${k > 0 ? "+" : ""}${k}SD`;
      if (!canPlotValue) {
        return isCompact ? prefix : k === 0 ? "Mean (0 SD)" : prefix;
      }
      if (isCompact) return prefix;
      return `${prefix} (${formatClinicalNumber(m + k * s, valueDecimals, Math.max(3, valueDecimals))})`;
    };

    const sdSpecs: Array<{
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
      { k: 0, color: "#16a34a", width: 1.9, type: "solid", labelColor: "#15803d", bold: true },
      { k: -1, color: "#64748b", width: 0.9, type: "dotted", labelColor: "#475569" },
      { k: -2, color: "#d97706", width: 1.2, type: "dashed", labelColor: "#b45309", bold: true },
      { k: -3, color: "#dc2626", width: 1.4, type: "solid", labelColor: "#dc2626", bold: true },
    ];

    const refLines: NonNullable<MarkLineComponentOption["data"]> = [];
    const multiTargetRefSeries: LineSeriesOption[] = [];

    if (canPlotValue && hasSteppedValueTargets) {
      const lastSeg = segments[segments.length - 1];
      const sdBandRatio = lastSeg.sd / Math.max(1e-9, yMax - yMin);
      const tightMultiTargetLabels = sdBandRatio < 0.06;

      const segBySlot = new Map<number, LimitSegment>();
      for (const seg of segments) {
        for (let i = seg.startIdx; i <= seg.endIdx; i++) {
          segBySlot.set(i, seg);
        }
      }
      // Nếu slot thiếu target (rất hiếm), kế thừa phân đoạn gần nhất để đường bậc thang không bị đứt ẩn
      let carrySeg = segments[0];
      for (let i = 0; i < categories.length; i++) {
        const found = segBySlot.get(i);
        if (found) carrySeg = found;
        else if (carrySeg) segBySlot.set(i, carrySeg);
      }

      for (const spec of sdSpecs) {
        const lineData = categories.map((_, slotIdx) => {
          const seg = segBySlot.get(slotIdx);
          return seg ? seg.mean + spec.k * seg.sd : null;
        });
        const showEndLabel =
          !tightMultiTargetLabels || spec.k === 0 || Math.abs(spec.k) === 3;
        const endText = formatRefLabel(spec.k, lastSeg.mean, lastSeg.sd);
        multiTargetRefSeries.push({
          name: `__ref_${spec.k}`,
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
      for (const spec of sdSpecs) {
        const yVal = center + spec.k * step;
        const refText = formatRefLabel(spec.k, center, step);
        refLines.push({
          yAxis: yVal,
          lineStyle: { color: spec.color, width: spec.width, type: spec.type },
          label: {
            show: true,
            formatter: () => refText,
            color: spec.labelColor,
            fontSize: isCompact ? 10 : 11,
            fontWeight: spec.bold ? 600 : 400,
          },
        });
      }
    }

    const markAreas: NonNullable<MarkAreaComponentOption["data"]> =
      !canPlotValue || !hasSteppedValueTargets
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

    const seriesOptions: Array<LineSeriesOption | ScatterSeriesOption> = [
      {
        name: "__iqc_reference_frame",
        type: "line",
        silent: true,
        symbol: "none",
        tooltip: { show: false },
        z: 1,
        data: [],
        markArea:
          markAreas.length > 0 ? { silent: true, data: markAreas } : undefined,
        markLine: {
          silent: true,
          symbol: ["none", "none"],
          animation: false,
          data: [...refLines, ...verticalMarkLines],
        },
      },
      ...multiTargetRefSeries,
    ];

    // Cầu nối qua lô khi reset_on_lot_change = false
    for (const link of lotBridges) {
      const yFrom = resolveLjY(link.fromItem);
      const yTo = resolveLjY(link.toItem);
      if (yFrom === null || yTo === null) continue;
      seriesOptions.push({
        name: `__bridge_${link.levelNo}_${link.fromSlot}_${link.toSlot}`,
        type: "line",
        symbol: "none",
        silent: true,
        z: 2,
        tooltip: { show: false },
        lineStyle: {
          color: LEVEL_STYLES[link.levelNo].stroke,
          width: 1.5,
          type: "dashed",
          opacity: 0.65,
        },
        data: [
          [link.fromSlot, yFrom],
          [link.toSlot, yTo],
        ],
      });
    }

    for (const s of seriesList) {
      const lineData: Array<Record<string, unknown>> = [];
      const excludedData: Array<Record<string, unknown>> = [];

      const orderedPts = [...s.points].sort((a, b) => {
        const sa = slotIndexByPointId.get(a.point.id) ?? 0;
        const sb = slotIndexByPointId.get(b.point.id) ?? 0;
        return sa - sb;
      });

      for (const item of orderedPts) {
        const slotIdx = slotIndexByPointId.get(item.point.id);
        if (slotIdx === undefined) continue;
        const yVal = resolveLjY(item);
        if (yVal === null) {
          lineData.push({ value: [slotIdx, null] });
          continue;
        }
        const statusKey = normalizeRunStatus(item.point.status);
        const isReject = statusKey === "REJECT";
        const isWarn = statusKey === "WARNING";
        const ruleCodes = item.point.violations.map((v) =>
          v.scope === "ACROSS_LEVEL" ? `${v.rule_code}*` : v.rule_code,
        );

        if (item.point.is_excluded) {
          // Ngắt đường nối tại điểm loại trừ và vẽ rỗng trên lớp scatter cùng tên legend
          lineData.push({ value: [slotIdx, null] });
          const borderColor = isReject
            ? "#dc2626"
            : isWarn
              ? "#d97706"
              : s.levelStyle.stroke;
          excludedData.push({
            value: [slotIdx, yVal],
            plottedItem: item,
            symbol: s.lotStyle.symbol,
            symbolSize: 12,
            itemStyle: {
              color: "#ffffff",
              borderColor,
              borderWidth: 2.2,
            },
            label: !isCompact
              ? {
                  show: true,
                  position: (item.point.z_score ?? 0) >= 0 ? "top" : "bottom",
                  formatter: "/!\\",
                  fontSize: 9,
                  fontWeight: 700,
                  color: "#b45309",
                }
              : { show: false },
          });
        } else {
          const labelColor = isReject ? "#dc2626" : "#b45309";
          lineData.push({
            value: [slotIdx, yVal],
            plottedItem: item,
            symbol: s.lotStyle.symbol,
            symbolSize: isReject ? 12.5 : isWarn ? 11 : 8,
            itemStyle: isReject
              ? {
                  color: s.levelStyle.stroke,
                  borderColor: "#dc2626",
                  borderWidth: 3.2,
                  shadowColor: "rgba(220, 38, 38, 0.6)",
                  shadowBlur: 11,
                }
              : isWarn
                ? {
                    color: s.levelStyle.stroke,
                    borderColor: "#d97706",
                    borderWidth: 2.8,
                    shadowColor: "rgba(217, 119, 6, 0.52)",
                    shadowBlur: 9,
                  }
                : {
                    color: s.levelStyle.stroke,
                    borderColor: "#ffffff",
                    borderWidth: 1.5,
                  },
            label:
              showRuleLabels && ruleCodes.length > 0
                ? {
                    show: true,
                    position: (item.point.z_score ?? 0) >= 0 ? "top" : "bottom",
                    formatter: ruleCodes.slice(0, 2).join(", "),
                    fontSize: 9,
                    fontWeight: 600,
                    color: labelColor,
                    backgroundColor: "rgba(255,255,255,0.92)",
                    borderColor: labelColor,
                    borderWidth: 1,
                    borderRadius: 3,
                    padding: [1, 3],
                  }
                : { show: false },
          });
        }
      }

      seriesOptions.push({
        name: s.seriesName,
        type: "line",
        connectNulls: false,
        smooth: false,
        z: 3,
        symbol: s.lotStyle.symbol,
        lineStyle: {
          color: s.levelStyle.stroke,
          width: 2,
          type: s.lotStyle.lineType,
        },
        itemStyle: { color: s.levelStyle.stroke },
        data: lineData,
      });

      if (excludedData.length > 0) {
        seriesOptions.push({
          name: s.seriesName,
          type: "scatter",
          z: 4,
          data: excludedData,
        });
      }
    }

    const maxYTickLen = canPlotValue
      ? Math.max(
          formatClinicalNumber(yMin, valueDecimals, valueDecimals).length,
          formatClinicalNumber(yMax, valueDecimals, valueDecimals).length,
        )
      : 4;
    const ljLeftPad = isCompact
      ? Math.min(72, Math.max(46, maxYTickLen * 6.5 + 14))
      : Math.min(84, Math.max(66, maxYTickLen * 7 + 16));

    const option: IqcChartOption = {
      animationDuration: 240,
      legend: sharedLegend,
      grid: {
        top: isCompact ? 44 : 56,
        right: isCompact ? 50 : 122,
        bottom: showZoom ? 72 : 42,
        left: ljLeftPad,
      },
      dataZoom: sharedDataZoom,
      tooltip: sharedTooltip,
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
        min: Number(yMin.toPrecision(8)),
        max: Number(yMax.toPrecision(8)),
        interval: hasSteppedValueTargets && canPlotValue ? undefined : step,
        name: isCompact
          ? undefined
          : canPlotValue
            ? `${unit ? unit : title}`
            : "Z-score (SD)",
        nameGap: 10,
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
              ? formatClinicalNumber(val, valueDecimals, valueDecimals)
              : `${val > 0 ? "+" : ""}${roundHalfUp(val, 0)}SD`,
        },
        splitLine: { show: false },
      },
      series: seriesOptions,
    };

    chart.setOption(option, true);
  }, [
    chartMode,
    ljScale,
    stepScale,
    title,
    unit,
    seriesList,
    stepCompatibility,
    fallbackTarget,
    hiddenSeries,
    isViewer,
    hasCapaModule,
    isCompact,
  ]);

  const ariaLabel =
    chartMode === "step"
      ? `Biểu đồ Step Chart đa mức cho ${title} (${seriesList.length} chuỗi, ${totalPoints} điểm)`
      : `Biểu đồ Levey-Jennings đa mức cho ${title} (${seriesList.length} chuỗi, ${totalPoints} điểm)`;

  return (
    <div className="min-w-0 w-full overflow-hidden">
      <div
        ref={containerRef}
        style={{ height: isCompact ? Math.min(height, 360) : height }}
        className="w-full"
        role="img"
        aria-label={ariaLabel}
        data-testid={chartMode === "step" ? "iqc-step-chart" : "iqc-lj-chart"}
      />
      {totalPoints === 0 && fallbackTarget ? (
        <p className="mt-1 text-center text-[11px] text-muted-foreground">
          Chưa có điểm chạy trong khoảng ngày chọn — biểu đồ đang hiển thị sẵn khung mục
          tiêu hiệu lực từ {formatDateVn(fallbackTarget.effective_from)}.
        </p>
      ) : null}
    </div>
  );
}
