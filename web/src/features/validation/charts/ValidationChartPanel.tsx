import * as React from "react";
import * as echarts from "echarts/core";
import { BarChart, LineChart, ScatterChart } from "echarts/charts";
import {
  GridComponent,
  LegendComponent,
  MarkLineComponent,
  MarkPointComponent,
  TooltipComponent,
} from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";

import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { buildProtocolCharts, type BuiltChartSpec } from "./chartBuilders";

echarts.use([
  BarChart,
  LineChart,
  ScatterChart,
  GridComponent,
  TooltipComponent,
  LegendComponent,
  MarkLineComponent,
  MarkPointComponent,
  CanvasRenderer,
]);

function useReducedMotion(): boolean {
  const [reduced, setReduced] = React.useState(() =>
    typeof window !== "undefined" && typeof window.matchMedia === "function"
      ? window.matchMedia("(prefers-reduced-motion: reduce)").matches
      : false,
  );
  React.useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    setReduced(mq.matches);
    const handler = (event: MediaQueryListEvent) => setReduced(event.matches);
    mq.addEventListener("change", handler);
    return () => mq.removeEventListener("change", handler);
  }, []);
  return reduced;
}

function SingleValidationChart({
  spec,
  reducedMotion,
}: {
  spec: BuiltChartSpec;
  reducedMotion: boolean;
}) {
  const containerRef = React.useRef<HTMLDivElement | null>(null);
  const chartRef = React.useRef<echarts.ECharts | null>(null);
  const [compact, setCompact] = React.useState(false);

  React.useEffect(() => {
    const element = containerRef.current;
    if (!element) return;
    const instance = echarts.init(element, undefined, { renderer: "canvas" });
    chartRef.current = instance;

    const observer = new ResizeObserver(([entry]) => {
      const width = entry?.contentRect.width ?? element.clientWidth;
      setCompact(width < 520);
      instance.resize();
    });
    observer.observe(element);

    return () => {
      observer.disconnect();
      instance.dispose();
      chartRef.current = null;
    };
  }, []);

  React.useEffect(() => {
    const instance = chartRef.current;
    if (!instance || instance.isDisposed()) return;
    const option = spec.buildOption(compact, reducedMotion);
    instance.setOption(option, { notMerge: true });
  }, [spec, compact, reducedMotion]);

  return (
    <Card>
      <CardHeader className="pb-2">
        <CardTitle className="text-sm font-semibold">{spec.title}</CardTitle>
      </CardHeader>
      <CardContent className="space-y-2">
        <div
          ref={containerRef}
          role="img"
          aria-label={spec.ariaLabel}
          className="h-64 w-full"
        />
        <details className="rounded-md border border-border bg-background px-3 py-2 text-xs">
          <summary className="cursor-pointer font-medium text-foreground">
            Xem dữ liệu dạng bảng
          </summary>
          <div
            className="clinical-table-wrap mt-2"
            tabIndex={0}
            role="region"
            aria-label={`Bảng dữ liệu ${spec.title}`}
          >
            <table className="clinical-table">
              <caption className="sr-only">{spec.title}</caption>
              <thead>
                <tr>
                  <th scope="col">{spec.tableHeaders[0]}</th>
                  <th scope="col" className="num-col">{spec.tableHeaders[1]}</th>
                  <th scope="col" className="num-col">{spec.tableHeaders[2]}</th>
                  <th scope="col" className="num-col">{spec.tableHeaders[3]}</th>
                </tr>
              </thead>
              <tbody>
                {spec.tableRows.map((row, idx) => (
                  <tr key={`${row.label}-${idx}`}>
                    <th scope="row" className="font-medium">{row.label}</th>
                    <td className="num-col">{row.colA}</td>
                    <td className="num-col">{row.colB}</td>
                    <td className="num-col">{row.colC}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </details>
      </CardContent>
    </Card>
  );
}

export interface ValidationChartPanelProps {
  protocolCode: string;
  inputPayload: Record<string, unknown>;
  metrics: Record<string, unknown> | null;
}

export function ValidationChartPanel({
  protocolCode,
  inputPayload,
  metrics,
}: ValidationChartPanelProps) {
  const reducedMotion = useReducedMotion();

  const specs = React.useMemo(() => {
    if (!metrics) return [];
    return buildProtocolCharts(protocolCode, inputPayload, metrics);
  }, [protocolCode, inputPayload, metrics]);

  if (specs.length === 0) {
    return (
      <div className="rounded-md border border-dashed border-border bg-background/50 p-6 text-center text-xs text-muted-foreground">
        Biểu đồ phân tích sẽ tự động hiển thị sau khi chạy tính toán chuẩn này.
      </div>
    );
  }

  return (
    <div className={`grid gap-4 ${specs.length > 1 ? "xl:grid-cols-2" : "grid-cols-1"}`}>
      {specs.map((spec) => (
        <SingleValidationChart
          key={spec.id}
          spec={spec}
          reducedMotion={reducedMotion}
        />
      ))}
    </div>
  );
}
