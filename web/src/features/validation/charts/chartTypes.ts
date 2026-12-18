import type * as echarts from "echarts/core";
import type {
  BarSeriesOption,
  LineSeriesOption,
  ScatterSeriesOption,
} from "echarts/charts";
import type {
  GridComponentOption,
  LegendComponentOption,
  MarkLineComponentOption,
  MarkPointComponentOption,
  TooltipComponentOption,
} from "echarts/components";

export type ValidationChartOption = echarts.ComposeOption<
  | BarSeriesOption
  | LineSeriesOption
  | ScatterSeriesOption
  | GridComponentOption
  | TooltipComponentOption
  | LegendComponentOption
  | MarkLineComponentOption
  | MarkPointComponentOption
>;

export interface ChartTableRow {
  label: string;
  colA: string;
  colB: string;
  colC: string;
}

export interface BuiltChartSpec {
  id: string;
  title: string;
  ariaLabel: string;
  tableHeaders: [string, string, string, string];
  tableRows: ChartTableRow[];
  buildOption: (compact: boolean, reducedMotion: boolean) => ValidationChartOption;
}

export function baseFrame(
  compact: boolean,
  reducedMotion: boolean,
): Pick<ValidationChartOption, "animation" | "grid" | "tooltip"> {
  return {
    animation: !reducedMotion,
    grid: { top: 40, right: compact ? 16 : 28, bottom: 42, left: compact ? 44 : 56 },
    tooltip: { trigger: "axis", confine: true },
  };
}

export function numList(raw: unknown): number[] {
  return Array.isArray(raw)
    ? raw.filter((v): v is number => typeof v === "number" && Number.isFinite(v))
    : [];
}
