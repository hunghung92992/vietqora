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
  MarkLineComponent,
  TooltipComponent,
  type DataZoomComponentOption,
  type GridComponentOption,
  type LegendComponentOption,
  type MarkLineComponentOption,
  type TooltipComponentOption,
} from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";

import { escapeHtml } from "@/components/iqc/iqc-helpers";
import {
  formatCompactDayVn,
  formatDateTimeVn,
  formatShortAxisDateVn,
} from "@/components/mod003_iqc/constants";
import {
  SIGMA_TIER_META,
  formatFiniteNumber,
  formatSignedFiniteNumber,
} from "@/components/mod003_iqc/pkg2-constants";
import type {
  CusumPointDto,
  CusumResponse,
  OpSpecsResponse,
  YoudenPointDto,
  YoudenResponse,
} from "@/lib/types";

echarts.use([
  LineChart,
  ScatterChart,
  GridComponent,
  TooltipComponent,
  LegendComponent,
  MarkLineComponent,
  DataZoomComponent,
  CanvasRenderer,
]);

type AnalyticsChartOption = echarts.ComposeOption<
  | LineSeriesOption
  | ScatterSeriesOption
  | GridComponentOption
  | TooltipComponentOption
  | LegendComponentOption
  | MarkLineComponentOption
  | DataZoomComponentOption
>;

function useResponsiveEChart(
  buildOption: (isCompact: boolean) => AnalyticsChartOption | null,
) {
  const containerRef = React.useRef<HTMLDivElement | null>(null);
  const chartRef = React.useRef<echarts.ECharts | null>(null);
  const [isCompact, setIsCompact] = React.useState(false);

  React.useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    if (el.clientWidth > 0) {
      setIsCompact(el.clientWidth < 520);
    }
    const chart = echarts.init(el, undefined, { renderer: "canvas" });
    chartRef.current = chart;

    const ro = new ResizeObserver((entries) => {
      const nextW = entries[0]?.contentRect.width ?? el.clientWidth;
      if (nextW > 0) {
        setIsCompact((prev) => {
          const next = nextW < 520;
          return prev === next ? prev : next;
        });
        if (!chart.isDisposed()) {
          chart.resize();
        }
      }
    });
    ro.observe(el);

    return () => {
      ro.disconnect();
      if (!chart.isDisposed()) {
        chart.dispose();
      }
      chartRef.current = null;
    };
  }, []);

  React.useEffect(() => {
    const chart = chartRef.current;
    if (!chart || chart.isDisposed()) return;
    const option = buildOption(isCompact);
    if (!option) {
      chart.clear();
      return;
    }
    chart.setOption(option, { notMerge: true });
  }, [buildOption, isCompact]);

  return containerRef;
}

// =============================================================================
// 1) Biểu đồ Tabular CUSUM (S_H dương trên trục 0, -S_L âm dưới trục 0, ngưỡng ±h)
// =============================================================================

export function CusumChartCanvas({
  data,
  height = 340,
}: {
  data: CusumResponse;
  height?: number;
}) {
  const buildOption = React.useCallback(
    (isCompact: boolean): AnalyticsChartOption | null => {
      if (data.points.length === 0) return null;

      const categories = data.points.map((p) =>
        isCompact
          ? formatCompactDayVn(p.measured_at)
          : formatShortAxisDateVn(p.measured_at),
      );

      const maxAbs = Math.max(
        data.h * 1.25,
        data.max_s_h * 1.15,
        data.max_s_l * 1.15,
        3.5,
      );
      const yBound = Math.ceil(maxAbs * 2) / 2;

      const posData = data.points.map((p) => ({
        value: Number(p.s_h.toFixed(4)),
        raw: p,
        symbolSize: p.pos_shift ? 9 : 6,
        itemStyle: p.pos_shift
          ? { color: "#dc2626", borderColor: "#ffffff", borderWidth: 1.5 }
          : { color: "#0f4c81" },
      }));

      // Vẽ S_L ở phía âm (-S_L) để đối chiếu trực quan với ngưỡng -h (tooltip vẫn hiện S_L dương)
      const negData = data.points.map((p) => ({
        value: Number((-p.s_l).toFixed(4)),
        raw: p,
        symbolSize: p.neg_shift ? 9 : 6,
        itemStyle: p.neg_shift
          ? { color: "#dc2626", borderColor: "#ffffff", borderWidth: 1.5 }
          : { color: "#6d28d9" },
      }));

      const showZoom = data.points.length > (isCompact ? 12 : 28);

      return {
        animation: false,
        grid: {
          top: 38,
          right: isCompact ? 16 : 56,
          bottom: showZoom ? 56 : 36,
          left: isCompact ? 42 : 52,
        },
        legend: {
          top: 4,
          left: 4,
          type: "scroll",
          textStyle: { color: "#334155", fontSize: isCompact ? 11 : 12 },
          data: ["S_H (Dịch chuyển dương)", "-S_L (Dịch chuyển âm)"],
        },
        tooltip: {
          trigger: "axis",
          confine: true,
          backgroundColor: "#0f172a",
          borderColor: "#1e293b",
          textStyle: { color: "#f8fafc", fontSize: 12 },
          formatter: (rawParams: unknown) => {
            const arr = Array.isArray(rawParams) ? rawParams : [rawParams];
            const first = arr[0] as { data?: { raw?: CusumPointDto } } | undefined;
            const pt = first?.data?.raw;
            if (!pt) return "";
            const sigLabel =
              pt.signal === "CUSUM_BOTH_SHIFT"
                ? "Vượt ngưỡng ±h (Cả 2 phía)"
                : pt.signal === "CUSUM_POS_SHIFT"
                  ? "Vượt ngưỡng +h (Dịch chuyển dương)"
                  : pt.signal === "CUSUM_NEG_SHIFT"
                    ? "Vượt ngưỡng -h (Dịch chuyển âm)"
                    : "Trong giới hạn kiểm soát";
            const sigColor = pt.signal ? "#fca5a5" : "#86efac";
            return `
              <div style="min-width:210px;line-height:1.45;font-variant-numeric:tabular-nums">
                <div style="font-weight:700;margin-bottom:3px">${escapeHtml(formatDateTimeVn(pt.measured_at))}</div>
                <div>Giá trị đo: <strong>${escapeHtml(formatFiniteNumber(pt.value, 3))}</strong> · Z: <strong>${escapeHtml(formatSignedFiniteNumber(pt.z_score, 2))}</strong></div>
                <div>S<sub>H</sub>: <strong style="color:#93c5fd">${escapeHtml(formatFiniteNumber(pt.s_h, 3))}</strong> · S<sub>L</sub>: <strong style="color:#c4b5fd">${escapeHtml(formatFiniteNumber(pt.s_l, 3))}</strong></div>
                <div style="margin-top:2px;color:${sigColor};font-weight:600">${escapeHtml(sigLabel)}</div>
              </div>
            `;
          },
        },
        xAxis: {
          type: "category",
          data: categories,
          axisLine: { lineStyle: { color: "#cbd5e1" } },
          axisLabel: { color: "#475569", fontSize: 11 },
        },
        yAxis: {
          type: "value",
          min: -yBound,
          max: yBound,
          name: isCompact ? "" : "CUSUM",
          nameTextStyle: { color: "#475569", fontSize: 11 },
          splitLine: { lineStyle: { color: "#e2e8f0", type: "dashed" } },
          axisLabel: { color: "#475569", fontSize: 11 },
        },
        dataZoom: showZoom
          ? [
              { type: "inside", start: 0, end: 100 },
              {
                type: "slider",
                height: 18,
                bottom: 8,
                borderColor: "#cbd5e1",
                fillerColor: "rgba(15, 76, 129, 0.12)",
              },
            ]
          : undefined,
        series: [
          {
            name: "S_H (Dịch chuyển dương)",
            type: "line",
            data: posData,
            smooth: false,
            lineStyle: { color: "#0f4c81", width: 2 },
            markLine: {
              silent: true,
              symbol: ["none", "none"],
              animation: false,
              data: [
                {
                  yAxis: data.h,
                  lineStyle: { color: "#dc2626", width: 1.5, type: "dashed" },
                  label: {
                    formatter: () => `+h (${data.h})`,
                    color: "#dc2626",
                    fontSize: 11,
                    fontWeight: 700,
                    position: isCompact ? "insideEndTop" : "end",
                  },
                },
                {
                  yAxis: 0,
                  lineStyle: { color: "#64748b", width: 1, type: "solid" },
                  label: { show: false },
                },
                {
                  yAxis: -data.h,
                  lineStyle: { color: "#dc2626", width: 1.5, type: "dashed" },
                  label: {
                    formatter: () => `-h (-${data.h})`,
                    color: "#dc2626",
                    fontSize: 11,
                    fontWeight: 700,
                    position: isCompact ? "insideEndBottom" : "end",
                  },
                },
              ],
            },
          },
          {
            name: "-S_L (Dịch chuyển âm)",
            type: "line",
            data: negData,
            smooth: false,
            lineStyle: { color: "#6d28d9", width: 2 },
          },
        ],
      };
    },
    [data],
  );

  const containerRef = useResponsiveEChart(buildOption);

  return (
    <figure className="space-y-1.5">
      <div
        ref={containerRef}
        style={{ height }}
        className="w-full"
        role="img"
        aria-label={`Biểu đồ Tabular CUSUM cho ${data.test_code} Mức ${data.level_no} với k=${data.k}, h=${data.h}`}
      />
      <figcaption className="text-xs text-muted-foreground">
        Biểu đồ Tabular CUSUM ({data.equipment_name} · {data.test_code} Mức {data.level_no},
        lô {data.lot_number}, k = {data.k}, h = ±{data.h}). Đường S_L được vẽ đối xứng phía
        âm (-S_L) để trực quan hóa ngưỡng ±h.
      </figcaption>
    </figure>
  );
}

// =============================================================================
// 2) Biểu đồ Youden Plot (Z_X vs Z_Y, đường chéo 45°, vòng/vùng ±2SD & ±3SD)
// =============================================================================

function buildSquarePoints(limit: number): [number, number][] {
  return [
    [-limit, -limit],
    [limit, -limit],
    [limit, limit],
    [-limit, limit],
    [-limit, -limit],
  ];
}

export function YoudenChartCanvas({
  data,
}: {
  data: YoudenResponse;
  height?: number;
}) {
  const buildOption = React.useCallback(
    (isCompact: boolean): AnalyticsChartOption | null => {
      const maxCoord = data.points.reduce((acc, p) => {
        const ax = Number.isFinite(p.z_x) ? Math.abs(p.z_x) : 0;
        const ay = Number.isFinite(p.z_y) ? Math.abs(p.z_y) : 0;
        return Math.max(acc, ax, ay);
      }, 3.5);
      const bound = Math.max(4, Math.ceil(maxCoord + 0.5));

      const in2Sd: Array<{ value: [number, number]; raw: YoudenPointDto }> = [];
      const in3Sd: Array<{ value: [number, number]; raw: YoudenPointDto }> = [];
      const out3Sd: Array<{ value: [number, number]; raw: YoudenPointDto }> = [];

      for (const p of data.points) {
        if (!Number.isFinite(p.z_x) || !Number.isFinite(p.z_y)) continue;
        const entry = {
          value: [Number(p.z_x.toFixed(3)), Number(p.z_y.toFixed(3))] as [number, number],
          raw: p,
        };
        if (p.within_2sd) in2Sd.push(entry);
        else if (p.within_3sd) in3Sd.push(entry);
        else out3Sd.push(entry);
      }

      const xName = isCompact
        ? `Z Mức ${data.chain_x.level_no}`
        : `Z-score Mức ${data.chain_x.level_no} (${data.chain_x.lot_number})`;
      const yName = isCompact
        ? `Z Mức ${data.chain_y.level_no}`
        : `Z-score Mức ${data.chain_y.level_no} (${data.chain_y.lot_number})`;

      return {
        animation: false,
        grid: {
          top: 44,
          right: isCompact ? 16 : 28,
          bottom: 48,
          left: isCompact ? 46 : 56,
        },
        legend: {
          top: 4,
          left: 4,
          type: "scroll",
          textStyle: { color: "#334155", fontSize: isCompact ? 11 : 12 },
          data: [
            "Trong ±2SD",
            "Ngoài ±2SD (trong ±3SD)",
            "Vượt ±3SD",
            "Đường chéo 45°",
            "Vùng ±2SD",
            "Vùng ±3SD",
          ],
        },
        tooltip: {
          trigger: "item",
          confine: true,
          backgroundColor: "#0f172a",
          borderColor: "#1e293b",
          textStyle: { color: "#f8fafc", fontSize: 12 },
          formatter: (rawParam: unknown) => {
            const p = (rawParam as { data?: { raw?: YoudenPointDto } })?.data?.raw;
            if (!p) return "";
            const zoneLabel = p.within_2sd
              ? "Trong giới hạn ±2SD"
              : p.within_3sd
                ? "Ngoài ±2SD (trong ±3SD)"
                : "Vượt giới hạn ±3SD";
            const zoneColor = p.within_2sd
              ? "#86efac"
              : p.within_3sd
                ? "#fcd34d"
                : "#fca5a5";
            return `
              <div style="min-width:215px;line-height:1.45;font-variant-numeric:tabular-nums">
                <div style="font-weight:700;margin-bottom:3px">${escapeHtml(formatDateTimeVn(p.measured_at))}</div>
                <div>Ghép cặp: <strong>${p.pair_mode === "BATCH" ? "Cùng lượt chạy" : "Cùng ngày"}</strong></div>
                <div>Trục X (Mức ${data.chain_x.level_no}): <strong>Z = ${escapeHtml(formatSignedFiniteNumber(p.z_x, 2))}</strong> (GT: ${escapeHtml(formatFiniteNumber(p.value_x, 2))})</div>
                <div>Trục Y (Mức ${data.chain_y.level_no}): <strong>Z = ${escapeHtml(formatSignedFiniteNumber(p.z_y, 2))}</strong> (GT: ${escapeHtml(formatFiniteNumber(p.value_y, 2))})</div>
                <div>Khoảng cách chéo: <strong>${escapeHtml(formatSignedFiniteNumber(p.diagonal_distance, 2))} SD</strong></div>
                <div style="margin-top:2px;color:${zoneColor};font-weight:600">${escapeHtml(zoneLabel)}</div>
              </div>
            `;
          },
        },
        xAxis: {
          type: "value",
          min: -bound,
          max: bound,
          name: xName,
          nameLocation: "middle",
          nameGap: 28,
          nameTextStyle: { color: "#334155", fontSize: 11, fontWeight: 600 },
          splitLine: { lineStyle: { color: "#e2e8f0", type: "dashed" } },
          axisLine: { lineStyle: { color: "#94a3b8" } },
          axisLabel: { color: "#475569", fontSize: 11 },
        },
        yAxis: {
          type: "value",
          min: -bound,
          max: bound,
          name: yName,
          nameLocation: "middle",
          nameGap: isCompact ? 32 : 42,
          nameTextStyle: { color: "#334155", fontSize: 11, fontWeight: 600 },
          splitLine: { lineStyle: { color: "#e2e8f0", type: "dashed" } },
          axisLine: { lineStyle: { color: "#94a3b8" } },
          axisLabel: { color: "#475569", fontSize: 11 },
        },
        series: [
          {
            name: "Đường chéo 45°",
            type: "line",
            symbol: "none",
            silent: true,
            tooltip: { show: false },
            lineStyle: { color: "#0f4c81", width: 1.5, type: "dashed" },
            data: [
              [-bound, -bound],
              [bound, bound],
            ],
            markLine: {
              silent: true,
              symbol: ["none", "none"],
              animation: false,
              lineStyle: { color: "#94a3b8", width: 1, type: "solid" },
              label: { show: false },
              data: [{ xAxis: 0 }, { yAxis: 0 }],
            },
          },
          {
            name: "Vùng ±2SD",
            type: "line",
            symbol: "none",
            silent: true,
            tooltip: { show: false },
            lineStyle: { color: "#16a34a", width: 1.4, type: "dashed" },
            data: buildSquarePoints(2),
          },
          {
            name: "Vùng ±3SD",
            type: "line",
            symbol: "none",
            silent: true,
            tooltip: { show: false },
            lineStyle: { color: "#dc2626", width: 1.4, type: "dotted" },
            data: buildSquarePoints(3),
          },
          {
            name: "Trong ±2SD",
            type: "scatter",
            symbolSize: 9,
            itemStyle: { color: "#16a34a", borderColor: "#ffffff", borderWidth: 1 },
            data: in2Sd,
          },
          {
            name: "Ngoài ±2SD (trong ±3SD)",
            type: "scatter",
            symbolSize: 10,
            itemStyle: { color: "#d97706", borderColor: "#ffffff", borderWidth: 1.2 },
            data: in3Sd,
          },
          {
            name: "Vượt ±3SD",
            type: "scatter",
            symbolSize: 11,
            itemStyle: { color: "#dc2626", borderColor: "#ffffff", borderWidth: 1.5 },
            data: out3Sd,
          },
        ],
      };
    },
    [data],
  );

  const containerRef = useResponsiveEChart(buildOption);

  return (
    <figure className="space-y-1.5">
      <div
        ref={containerRef}
        className="mx-auto aspect-square w-full max-w-[440px]"
        role="img"
        aria-label={`Biểu đồ Youden Plot ghép cặp ${data.chain_x.test_code} Mức ${data.chain_x.level_no} và Mức ${data.chain_y.level_no}`}
      />
      <figcaption className="text-xs text-muted-foreground">
        Biểu đồ Youden ghép cặp Z-score tỷ lệ 1:1 giữa Mức {data.chain_x.level_no} (
        {data.chain_x.lot_number}) và Mức {data.chain_y.level_no} ({data.chain_y.lot_number})
        với vùng giới hạn ±2SD và ±3SD. Điểm tập trung dọc đường chéo 45° gợi ý sai số hệ
        thống; điểm phân tán xa đường chéo gợi ý sai số ngẫu nhiên.
      </figcaption>
    </figure>
  );
}

// =============================================================================
// 3) Biểu đồ OPSpecs (X = CV%, Y = |Bias%|, các đường ranh giới 6σ..3σ theo TEa%)
// =============================================================================

const OPSPECS_LINE_COLORS: Record<number, string> = {
  6: "#16a34a",
  5: "#0d9488",
  4: "#0f4c81",
  3: "#d97706",
};

const OPSPECS_RULE_HINTS: Record<number, string> = {
  6: "1-3s (N=2)",
  5: "1-3s / 2-2s / R-4s",
  4: "1-3s / 2-2s / R-4s / 4-1s",
  3: "Đa quy tắc đầy đủ (N=4–6)",
};

export function OpSpecsChartCanvas({
  data,
  height = 360,
}: {
  data: OpSpecsResponse;
  height?: number;
}) {
  const buildOption = React.useCallback(
    (isCompact: boolean): AnalyticsChartOption | null => {
      if (!data.tea_percent || data.sigma_lines.length === 0) return null;

      const xMax = Math.max(
        data.axis_cv_max ?? data.tea_percent / 2,
        (data.operating_point?.cv_percent ?? 0) * 1.15,
        1,
      );
      const yMax = Math.max(
        data.axis_bias_max ?? data.tea_percent,
        (data.operating_point?.bias_abs_percent ?? 0) * 1.15,
        1,
      );

      const lineSeries: LineSeriesOption[] = data.sigma_lines.map((line) => {
        const color = OPSPECS_LINE_COLORS[line.sigma_level] ?? "#64748b";
        const hint = OPSPECS_RULE_HINTS[line.sigma_level] ?? "";
        return {
          name: `${line.sigma_level}σ${hint ? ` · ${hint}` : ""}`,
          type: "line",
          symbol: "none",
          lineStyle: {
            color,
            width: line.sigma_level === 6 ? 2.2 : 1.7,
            type: line.sigma_level === 3 ? "dashed" : "solid",
          },
          areaStyle:
            line.sigma_level === 6
              ? { color: "rgba(22, 163, 74, 0.08)" }
              : line.sigma_level === 4
                ? { color: "rgba(15, 76, 129, 0.04)" }
                : undefined,
          data: line.points.map(([x, y]) => [
            Number(x.toFixed(3)),
            Number(y.toFixed(3)),
          ]),
        };
      });

      const opSeries: ScatterSeriesOption[] = data.operating_point
        ? [
            {
              name: "Điểm vận hành hiện tại",
              type: "scatter",
              symbol: "diamond",
              symbolSize: 15,
              z: 10,
              itemStyle: {
                color:
                  SIGMA_TIER_META[data.operating_point.sigma_tier]?.color ??
                  "#0f4c81",
                borderColor: "#ffffff",
                borderWidth: 2,
              },
              label: {
                show: true,
                position: "top",
                formatter: () =>
                  `σ = ${formatFiniteNumber(data.operating_point?.sigma, 2)}`,
                color: "#0f172a",
                fontWeight: 700,
                fontSize: 11,
                backgroundColor: "rgba(255,255,255,0.92)",
                padding: [2, 5],
                borderRadius: 4,
              },
              data: [
                [
                  Number(data.operating_point.cv_percent.toFixed(3)),
                  Number(data.operating_point.bias_abs_percent.toFixed(3)),
                ],
              ],
            },
          ]
        : [];

      return {
        animation: false,
        grid: {
          top: 44,
          right: isCompact ? 16 : 32,
          bottom: 46,
          left: isCompact ? 46 : 58,
        },
        legend: {
          top: 4,
          left: 4,
          type: "scroll",
          textStyle: { color: "#334155", fontSize: isCompact ? 11 : 12 },
        },
        tooltip: {
          trigger: "item",
          confine: true,
          backgroundColor: "#0f172a",
          borderColor: "#1e293b",
          textStyle: { color: "#f8fafc", fontSize: 12 },
          formatter: (rawParam: unknown) => {
            const p = rawParam as { seriesName?: string; value?: [number, number] };
            if (p.seriesName === "Điểm vận hành hiện tại" && data.operating_point) {
              const op = data.operating_point;
              const tierMeta =
                SIGMA_TIER_META[op.sigma_tier]?.label ?? op.sigma_tier;
              return `
                <div style="min-width:210px;line-height:1.45;font-variant-numeric:tabular-nums">
                  <div style="font-weight:700;margin-bottom:3px">${escapeHtml(data.test_code)} · Mức ${data.level_no}</div>
                  <div>CV%: <strong>${escapeHtml(formatFiniteNumber(op.cv_percent, 2, "%"))}</strong> · |Bias%|: <strong>${escapeHtml(formatFiniteNumber(op.bias_abs_percent, 2, "%"))}</strong></div>
                  <div>TEa%: <strong>${escapeHtml(formatFiniteNumber(data.tea_percent, 2, "%"))}</strong> · Sigma: <strong>${escapeHtml(formatFiniteNumber(op.sigma, 2))}</strong></div>
                  <div>Phân hạng: <strong>${escapeHtml(tierMeta)}</strong></div>
                  <div>Ngưỡng |Bias%| tại 6σ: <strong>${escapeHtml(formatFiniteNumber(op.bias_limit_at_6_sigma, 2, "%"))}</strong></div>
                </div>
              `;
            }
            if (!Array.isArray(p.value)) return "";
            return `
              <div style="font-variant-numeric:tabular-nums">
                <div style="font-weight:700">${escapeHtml(p.seriesName ?? "")}</div>
                <div>CV%: <strong>${escapeHtml(formatFiniteNumber(p.value[0], 2, "%"))}</strong> · |Bias%|: <strong>${escapeHtml(formatFiniteNumber(p.value[1], 2, "%"))}</strong></div>
              </div>
            `;
          },
        },
        xAxis: {
          type: "value",
          min: 0,
          max: Number(xMax.toFixed(2)),
          name: "Độ không chụm CV% (s%)",
          nameLocation: "middle",
          nameGap: 28,
          nameTextStyle: { color: "#334155", fontSize: 11, fontWeight: 600 },
          splitLine: { lineStyle: { color: "#e2e8f0", type: "dashed" } },
          axisLabel: {
            color: "#475569",
            fontSize: 11,
            formatter: "{value}%",
          },
        },
        yAxis: {
          type: "value",
          min: 0,
          max: Number(yMax.toFixed(2)),
          name: "|Bias%|",
          nameLocation: "middle",
          nameGap: isCompact ? 34 : 44,
          nameTextStyle: { color: "#334155", fontSize: 11, fontWeight: 600 },
          splitLine: { lineStyle: { color: "#e2e8f0", type: "dashed" } },
          axisLabel: {
            color: "#475569",
            fontSize: 11,
            formatter: "{value}%",
          },
        },
        series: [...lineSeries, ...opSeries],
      };
    },
    [data],
  );

  const containerRef = useResponsiveEChart(buildOption);

  return (
    <figure className="space-y-1.5">
      <div
        ref={containerRef}
        style={{ height }}
        className="w-full"
        role="img"
        aria-label={`Biểu đồ OPSpecs cho ${data.test_code} Mức ${data.level_no} với TEa=${data.tea_percent ?? "chưa khai báo"}%`}
      />
      <figcaption className="text-xs text-muted-foreground">
        Biểu đồ chuẩn hóa OPSpecs (trục X = CV%, trục Y = |Bias%| theo TEa ={" "}
        {formatFiniteNumber(data.tea_percent, 2, "%")}). Điểm vận hành nằm bên dưới đường 6σ
        đạt chuẩn World-class (chỉ cần quy tắc đơn 1-3s).
      </figcaption>
    </figure>
  );
}
