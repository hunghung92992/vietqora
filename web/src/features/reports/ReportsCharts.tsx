import * as React from "react";
import * as echarts from "echarts/core";
import { BarChart, LineChart, type BarSeriesOption, type LineSeriesOption } from "echarts/charts";
import { GridComponent, TooltipComponent, type GridComponentOption, type TooltipComponentOption } from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import type { MultiLabReport, QisReport } from "./types";
import { correlationStrengthLabel, escapeHtml } from "./utils";

echarts.use([BarChart, LineChart, GridComponent, TooltipComponent, CanvasRenderer]);
type ChartOption = echarts.ComposeOption<
  BarSeriesOption | LineSeriesOption | GridComponentOption | TooltipComponentOption
>;

const CAUSE_LABELS: Record<string, string> = {
  MAN: "Con người",
  MACHINE: "Máy móc",
  MATERIAL: "Vật tư",
  METHOD: "Phương pháp",
  ENVIRONMENT: "Môi trường",
  OTHER: "Khác",
};

function useChart(build: () => ChartOption) {
  const ref = React.useRef<HTMLDivElement | null>(null);
  React.useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const chart = echarts.init(element, undefined, { renderer: "canvas" });
    chart.setOption(build());
    const resize = () => chart.resize();
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("resize", resize);
      chart.dispose();
    };
  }, [build]);
  return ref;
}

function ParetoChart({ rows }: { rows: QisReport["capa_pareto_5m"] }) {
  const build = React.useCallback(
    (): ChartOption => ({
      grid: { top: 20, right: 46, bottom: 48, left: 44 },
      tooltip: {
        trigger: "axis",
        confine: true,
        formatter: (params) => {
          const items = Array.isArray(params) ? params : [params];
          return items
            .map(
              (item) =>
                `${escapeHtml(String(item.seriesName ?? ""))}: ${escapeHtml(String(item.value ?? "—"))}`,
            )
            .join("<br>");
        },
      },
      xAxis: {
        type: "category",
        data: rows.map((row) => CAUSE_LABELS[row.cause] ?? row.cause),
        axisLabel: { interval: 0, rotate: rows.length > 4 ? 25 : 0 },
      },
      yAxis: [
        { type: "value", name: "Số phiếu" },
        { type: "value", name: "% lũy kế", min: 0, max: 100 },
      ],
      series: [
        { type: "bar", name: "Số phiếu", data: rows.map((row) => row.count), itemStyle: { color: "#0f4c81" } },
        {
          type: "line",
          name: "% lũy kế",
          yAxisIndex: 1,
          data: rows.map((row) => row.cumulative_pct),
          itemStyle: { color: "#d97706" },
          lineStyle: { width: 2 },
        },
      ],
    }),
    [rows],
  );
  return (
    <div>
      <div ref={useChart(build)} role="img" aria-label="Biểu đồ Pareto nguyên nhân 5M của CAPA" className="h-64 w-full" />
      <details className="mt-2 rounded-md border border-border px-3 py-2 text-xs">
        <summary className="cursor-pointer font-medium">Xem bảng dữ liệu Pareto</summary>
        <div className="mt-2 overflow-x-auto">
          <table className="w-full">
            <caption className="sr-only">Dữ liệu Pareto CAPA</caption>
            <thead>
              <tr>
                <th className="px-2 py-1 text-left">Nguyên nhân</th>
                <th className="px-2 py-1 text-right">Số phiếu</th>
                <th className="px-2 py-1 text-right">Lũy kế</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.cause}>
                  <th scope="row" className="px-2 py-1 text-left font-normal">{CAUSE_LABELS[row.cause] ?? row.cause}</th>
                  <td className="px-2 py-1 text-right tabular-nums">{row.count}</td>
                  <td className="px-2 py-1 text-right tabular-nums">{row.cumulative_pct.toFixed(1)}%</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </div>
  );
}

export function MultiLabChart({ labs }: { labs: MultiLabReport["labs"] }) {
  const build = React.useCallback(
    (): ChartOption => ({
      grid: { top: 20, right: 20, bottom: 36, left: 48 },
      tooltip: {
        trigger: "axis",
        confine: true,
        formatter: (params) => {
          const items = Array.isArray(params) ? params : [params];
          return items
            .map(
              (item) =>
                `${escapeHtml(String(item.name ?? ""))}: ${escapeHtml(String(item.value ?? "—"))} điểm`,
            )
            .join("<br>");
        },
      },
      xAxis: { type: "category", data: labs.map((lab) => lab.lab_code) },
      yAxis: { type: "value", min: 0, max: 100, name: "Điểm" },
      series: [
        {
          type: "bar",
          name: "Điểm tổng hợp",
          data: labs.map((lab) => Number(lab.composite_score.toFixed(1))),
          itemStyle: { color: "#0f4c81" },
        },
      ],
    }),
    [labs],
  );
  if (!labs.length) return null;
  return <div ref={useChart(build)} role="img" aria-label="Biểu đồ đối sánh điểm tổng hợp đa Lab ẩn danh" className="h-56 w-full" />;
}

export function ReportsCharts({ report }: { report: QisReport }) {
  const corr = report.iqc_sigma_vs_zscore_correlation;
  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <Card>
        <CardHeader><CardTitle className="text-sm">Pareto 5M CAPA</CardTitle></CardHeader>
        <CardContent>
          {report.capa_pareto_5m.length ? (
            <ParetoChart rows={report.capa_pareto_5m} />
          ) : (
            <p className="text-sm text-muted-foreground">Chưa có dữ liệu nguyên nhân CAPA trong khoảng đã chọn.</p>
          )}
        </CardContent>
      </Card>
      <Card>
        <CardHeader><CardTitle className="text-sm">Tương quan Sigma và Z-score</CardTitle></CardHeader>
        <CardContent>
          <p className="text-3xl font-semibold tabular-nums">{corr ? corr.r.toFixed(2) : "—"}</p>
          <p className="mt-2 text-sm text-muted-foreground">
            {corr
              ? `Mức độ: ${correlationStrengthLabel(corr.strength)}. Giá trị dương là thuận chiều, âm là nghịch chiều.`
              : "Chưa đủ cặp dữ liệu để tính tương quan."}
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
