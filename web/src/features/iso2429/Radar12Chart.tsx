import * as React from "react";
import * as echarts from "echarts/core";
import { RadarChart, type RadarSeriesOption } from "echarts/charts";
import {
  RadarComponent,
  TooltipComponent,
  type TooltipComponentOption,
} from "echarts/components";
import type { RadarComponentOption } from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";
import { ISO2429_CHAPTERS, escapeHtml, formatPct } from "./constants";
import type { ChapterScoreSummary } from "./types";

echarts.use([RadarChart, RadarComponent, TooltipComponent, CanvasRenderer]);

type RadarOption = echarts.ComposeOption<
  RadarSeriesOption | RadarComponentOption | TooltipComponentOption
>;

export function Radar12Chart({ chapters }: { chapters: ChapterScoreSummary[] }) {
  const containerRef = React.useRef<HTMLDivElement | null>(null);
  const byNo = React.useMemo(() => {
    const map = new Map<number, ChapterScoreSummary>();
    for (const c of chapters) map.set(c.chapter_no, c);
    return map;
  }, [chapters]);

  React.useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const chart = echarts.init(el, undefined, { renderer: "canvas" });
    const values = ISO2429_CHAPTERS.map((meta) => {
      const s = byNo.get(meta.no);
      return s ? Number(s.percentage.toFixed(1)) : 0;
    });
    const option: RadarOption = {
      tooltip: {
        trigger: "item",
        confine: true,
        formatter: () =>
          ISO2429_CHAPTERS.map((meta, idx) => {
            const pct = values[idx] ?? 0;
            return `${escapeHtml(`Ch.${meta.roman} ${meta.shortTitle}`)}: <strong>${escapeHtml(pct.toFixed(1))}%</strong>`;
          }).join("<br/>"),
      },
      radar: {
        radius: "66%",
        indicator: ISO2429_CHAPTERS.map((m) => ({ name: `Ch.${m.roman}`, max: 100 })),
        splitNumber: 4,
        axisName: { color: "#475569", fontSize: 11 },
      },
      series: [
        {
          type: "radar",
          data: [
            {
              value: values,
              name: "Tỷ lệ đạt 12 chương (%)",
              areaStyle: { color: "rgba(15, 118, 110, 0.16)" },
              lineStyle: { color: "#0f766e", width: 2 },
              itemStyle: { color: "#0f766e" },
            },
          ],
        },
      ],
    };
    chart.setOption(option);
    const onResize = () => chart.resize();
    window.addEventListener("resize", onResize);
    return () => {
      window.removeEventListener("resize", onResize);
      chart.dispose();
    };
  }, [byNo]);

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,360px)_minmax(0,1fr)]">
      <div
        ref={containerRef}
        className="h-[260px] w-full"
        role="img"
        aria-label="Biểu đồ Radar tỷ lệ đạt điểm 12 chương 2429-BYT"
      />
      <div className="overflow-x-auto">
        <table className="w-full text-left text-xs">
          <caption className="sr-only">Bảng tỷ lệ đạt điểm theo 12 chương 2429-BYT</caption>
          <thead>
            <tr className="border-b border-border text-muted-foreground">
              <th scope="col" className="py-1.5 pr-3 font-medium">Chương</th>
              <th scope="col" className="py-1.5 pr-3 font-medium text-right">Điểm đạt</th>
              <th scope="col" className="py-1.5 pr-3 font-medium text-right">Tỷ lệ</th>
              <th scope="col" className="py-1.5 font-medium text-right">Sao 1* / 3*</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border/60">
            {ISO2429_CHAPTERS.map((meta) => {
              const s = byNo.get(meta.no);
              return (
                <tr key={meta.no}>
                  <td className="py-1 pr-3 font-medium text-foreground">
                    Ch.{meta.roman} — {meta.shortTitle}
                  </td>
                  <td className="py-1 pr-3 text-right tabular-nums">
                    {(s?.earned ?? 0).toFixed(1)} / {(s?.applied_max ?? 0).toFixed(0)}
                  </td>
                  <td className="py-1 pr-3 text-right tabular-nums font-medium">
                    {formatPct(s?.percentage)}
                  </td>
                  <td className="py-1 text-right tabular-nums text-muted-foreground">
                    {s?.star1_earned ?? 0}/{s?.star1_applied ?? 0} · {s?.star3_earned ?? 0}/{s?.star3_applied ?? 0}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
