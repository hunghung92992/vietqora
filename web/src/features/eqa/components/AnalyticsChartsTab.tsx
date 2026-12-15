import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import * as echarts from "echarts/core";
import { BarChart, LineChart, ScatterChart, type BarSeriesOption, type LineSeriesOption, type ScatterSeriesOption } from "echarts/charts";
import { GridComponent, LegendComponent, MarkLineComponent, TooltipComponent, type GridComponentOption, type LegendComponentOption, type MarkLineComponentOption, type TooltipComponentOption } from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";
import { Loader2 } from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { eqaApi } from "../api";
import type { EqaChartPayload } from "../types";

echarts.use([BarChart, LineChart, ScatterChart, GridComponent, TooltipComponent, LegendComponent, MarkLineComponent, CanvasRenderer]);

type ChartOption = echarts.ComposeOption<BarSeriesOption | LineSeriesOption | ScatterSeriesOption | GridComponentOption | TooltipComponentOption | LegendComponentOption | MarkLineComponentOption>;
type ChartRow = { sample_code: string; assessment_type: string; peer_tier: string; z_score: number | null; bias_pct: number | null; verdict: string | null };

function rowsOf(payload: EqaChartPayload | undefined): ChartRow[] {
  if (!payload || !Array.isArray(payload.series)) return [];
  return payload.series.filter((value): value is ChartRow => {
    if (!value || typeof value !== "object") return false;
    const row = value as Record<string, unknown>;
    return typeof row.sample_code === "string" && typeof row.peer_tier === "string";
  }).map((row) => ({
    sample_code: row.sample_code,
    assessment_type: row.assessment_type,
    peer_tier: row.peer_tier,
    z_score: typeof row.z_score === "number" ? row.z_score : null,
    bias_pct: typeof row.bias_pct === "number" ? row.bias_pct : null,
    verdict: typeof row.verdict === "string" ? row.verdict : null,
  }));
}

function useChart(build: (compact: boolean) => ChartOption | null) {
  const ref = React.useRef<HTMLDivElement | null>(null);
  const chart = React.useRef<echarts.ECharts | null>(null);
  const [compact, setCompact] = React.useState(false);
  React.useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const instance = echarts.init(element, undefined, { renderer: "canvas" });
    chart.current = instance;
    const observer = new ResizeObserver(([entry]) => {
      const width = entry?.contentRect.width ?? element.clientWidth;
      setCompact(width < 560);
      instance.resize();
    });
    observer.observe(element);
    return () => { observer.disconnect(); instance.dispose(); chart.current = null; };
  }, []);
  React.useEffect(() => {
    const instance = chart.current;
    if (!instance || instance.isDisposed()) return;
    const option = build(compact);
    if (option) instance.setOption(option, { notMerge: true }); else instance.clear();
  }, [build, compact]);
  return ref;
}

function axisBase(compact: boolean): Pick<ChartOption, "grid" | "tooltip"> {
  return {
    grid: { top: 38, right: compact ? 16 : 28, bottom: 42, left: compact ? 42 : 54 },
    tooltip: { trigger: "axis", confine: true },
  };
}

function ShewhartChart({ rows }: { rows: ChartRow[] }) {
  const build = React.useCallback((compact: boolean): ChartOption | null => {
    const values = rows.map((row) => row.z_score);
    if (!values.some((value) => value !== null)) return null;
    return { ...axisBase(compact), legend: { top: 4, data: ["Z-score"] }, xAxis: { type: "category", data: rows.map((row) => row.sample_code) }, yAxis: { type: "value", min: -4, max: 4, splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } }, series: [{ name: "Z-score", type: "line", data: values, connectNulls: false, lineStyle: { color: "#0f4c81", width: 2 }, markLine: { silent: true, symbol: ["none", "none"], data: [{ yAxis: 2, lineStyle: { color: "#d97706", type: "dashed" } }, { yAxis: -2, lineStyle: { color: "#d97706", type: "dashed" } }, { yAxis: 3, lineStyle: { color: "#dc2626", type: "dashed" } }, { yAxis: -3, lineStyle: { color: "#dc2626", type: "dashed" } }] } }] };
  }, [rows]);
  return <ChartFrame ref={useChart(build)} label="Shewhart Z-score theo thứ tự mẫu" rows={rows} />;
}

function LevelChart({ rows }: { rows: ChartRow[] }) {
  const build = React.useCallback((compact: boolean): ChartOption | null => {
    const grouped = new Map<string, number[]>();
    rows.forEach((row) => { if (row.z_score !== null) grouped.set(row.sample_code, [...(grouped.get(row.sample_code) ?? []), row.z_score]); });
    if (grouped.size === 0) return null;
    const labels = [...grouped.keys()];
    return { ...axisBase(compact), legend: { top: 4, data: ["Z-score trung bình"] }, xAxis: { type: "category", data: labels }, yAxis: { type: "value", splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } }, series: [{ name: "Z-score trung bình", type: "bar", data: labels.map((label) => { const values = grouped.get(label) ?? []; return values.reduce((sum, value) => sum + value, 0) / values.length; }), itemStyle: { color: "#6d28d9" } }] };
  }, [rows]);
  return <ChartFrame ref={useChart(build)} label="Z-score theo mức nồng độ hoặc mã mẫu" rows={rows} />;
}

function JChart({ rows }: { rows: ChartRow[] }) {
  const build = React.useCallback((compact: boolean): ChartOption | null => {
    const values = rows.map((row) => row.bias_pct).filter((value): value is number => value !== null);
    if (values.length === 0) return null;
    const labels = rows.filter((row) => row.bias_pct !== null).map((row) => row.sample_code);
    return { ...axisBase(compact), legend: { top: 4, data: ["J-index / Bias"] }, xAxis: { type: "category", data: labels }, yAxis: { type: "value", min: -8, max: 8, splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } }, series: [{ name: "J-index / Bias", type: "line", data: values, lineStyle: { color: "#16a34a", width: 2 }, markLine: { silent: true, symbol: ["none", "none"], data: [{ yAxis: 0, lineStyle: { color: "#64748b" } }, { yAxis: 2, lineStyle: { color: "#d97706", type: "dashed" } }, { yAxis: -2, lineStyle: { color: "#d97706", type: "dashed" } }, { yAxis: 3, lineStyle: { color: "#dc2626", type: "dashed" } }, { yAxis: -3, lineStyle: { color: "#dc2626", type: "dashed" } }] } }] };
  }, [rows]);
  return <ChartFrame ref={useChart(build)} label="J-chart đa thông số" rows={rows} />;
}

function PeerChart({ rows }: { rows: ChartRow[] }) {
  const build = React.useCallback((compact: boolean): ChartOption | null => {
    const all = rows.filter((row) => row.peer_tier === "ALL_METHODS" && row.z_score !== null).map((row) => [row.z_score as number, row.bias_pct ?? 0]);
    const same = rows.filter((row) => row.peer_tier === "SAME_INSTRUMENT" && row.z_score !== null).map((row) => [row.z_score as number, row.bias_pct ?? 0]);
    if (all.length + same.length === 0) return null;
    return { ...axisBase(compact), legend: { top: 4, data: ["Tất cả phương pháp", "Cùng thiết bị"] }, xAxis: { type: "value", name: "Z-score", min: -8, max: 8 }, yAxis: { type: "value", name: "Bias %", splitLine: { lineStyle: { type: "dashed", color: "#e2e8f0" } } }, series: [{ name: "Tất cả phương pháp", type: "scatter", data: all, itemStyle: { color: "#0f4c81" } }, { name: "Cùng thiết bị", type: "scatter", data: same, itemStyle: { color: "#d97706" } }] };
  }, [rows]);
  return <ChartFrame ref={useChart(build)} label="Tương quan và vị trí nhóm Peer Group" rows={rows} />;
}

const ChartFrame = React.forwardRef<HTMLDivElement, { label: string; rows: ChartRow[] }>(({ label, rows }, ref) => (
  <>
    <div ref={ref} role="img" aria-label={label} className="h-64 w-full" />
    <details className="mt-2 rounded-md border border-border bg-background px-3 py-2 text-xs">
      <summary className="cursor-pointer font-medium text-foreground">Xem dữ liệu dạng bảng</summary>
      <div className="clinical-table-wrap mt-2" tabIndex={0} role="region" aria-label={`Dữ liệu ${label}`}>
        <table className="clinical-table">
          <caption className="sr-only">{label}</caption>
          <thead>
            <tr>
              <th scope="col">Mã mẫu</th>
              <th scope="col">Mức Peer</th>
              <th scope="col" className="num-col">Z-score</th>
              <th scope="col" className="num-col">Bias %</th>
              <th scope="col">Kết luận</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row, index) => (
              <tr key={`${row.sample_code}-${row.peer_tier}-${index}`}>
                <th scope="row">{row.sample_code}</th>
                <td>{row.peer_tier}</td>
                <td className="num-col">{row.z_score ?? "—"}</td>
                <td className="num-col">{row.bias_pct ?? "—"}</td>
                <td>{row.verdict ?? "—"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </details>
  </>
));
ChartFrame.displayName = "ChartFrame";

export function AnalyticsChartsTab({ roundId }: { roundId: string }) {
  const charts = useQuery({ queryKey: ["eqa", "charts", roundId], queryFn: () => eqaApi.getCharts(roundId), enabled: Boolean(roundId) });
  if (!roundId) return <Card><CardContent className="p-8 text-center text-sm text-muted-foreground">Chọn một đợt mẫu để xem phân tích.</CardContent></Card>;
  if (charts.isError) return <Alert variant="destructive"><AlertDescription>{charts.error instanceof Error ? charts.error.message : "Không thể tải dữ liệu biểu đồ."}</AlertDescription></Alert>;
  if (charts.isPending) return <Card><CardContent className="flex min-h-40 items-center justify-center gap-2 text-sm text-muted-foreground" role="status" aria-live="polite"><Loader2 className="size-4 animate-spin" aria-hidden="true" /><span>Đang tải dữ liệu phân tích…</span></CardContent></Card>;
  const rows = rowsOf(charts.data);
  return <div className="space-y-4"><Alert><AlertDescription><Badge variant="secondary" className="mr-2">Minh bạch</Badge>Đã loại trừ các đợt VOID khỏi dữ liệu phân tích; các chuỗi được nối theo thứ tự mã mẫu trả về.</AlertDescription></Alert>{rows.length === 0 ? <Card><CardContent className="p-8 text-center text-sm text-muted-foreground">Chưa có dữ liệu đủ điều kiện để vẽ biểu đồ.</CardContent></Card> : <div className="grid gap-4 xl:grid-cols-2">{[["Shewhart Z-score theo thứ tự mẫu", <ShewhartChart key="shewhart" rows={rows} />], ["Z-score theo mức nồng độ / mã mẫu", <LevelChart key="level" rows={rows} />], ["J-chart đa thông số", <JChart key="j" rows={rows} />], ["Tương quan & vị trí Peer Group", <PeerChart key="peer" rows={rows} />]].map(([title, chart]) => <Card key={String(title)}><CardHeader><CardTitle className="text-sm">{title}</CardTitle></CardHeader><CardContent>{chart}</CardContent></Card>)}</div>}</div>;
}
