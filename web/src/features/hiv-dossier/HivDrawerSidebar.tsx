import { Badge } from "@/components/ui/badge";
import type { HivDrawerDto } from "./types";

interface HivDrawerSidebarProps {
  drawers: HivDrawerDto[];
  selectedDrawer: number;
  onSelect: (drawerNo: number) => void;
}

export function HivDrawerSidebar({ drawers, selectedDrawer, onSelect }: HivDrawerSidebarProps) {
  return (
    <aside className="space-y-1.5" aria-label="8 ngăn hồ sơ khẳng định HIV">
      {drawers.map((d) => {
        const active = d.drawer_no === selectedDrawer;
        const pct = d.total_items > 0 ? Math.round((d.passed_items / d.total_items) * 100) : 0;
        return (
          <button
            key={d.drawer_no}
            type="button"
            onClick={() => onSelect(d.drawer_no)}
            className={`w-full rounded-xl border px-3 py-2.5 text-left transition ${
              active
                ? "border-primary bg-primary/5 shadow-xs"
                : "border-border bg-card hover:border-primary/40 hover:bg-muted/40"
            }`}
          >
            <div className="flex items-start justify-between gap-2">
              <span className="text-xs font-semibold text-foreground">
                Ngăn {d.drawer_no} · {d.short_title}
              </span>
              <span className="shrink-0 text-xs font-semibold text-primary">{pct}%</span>
            </div>
            <div className="mt-1 flex flex-wrap items-center justify-between gap-1 text-[11px] text-muted-foreground">
              <span>
                Đạt {d.passed_items}/{d.total_items} mục
              </span>
              {d.evidence_count > 0 && (
                <Badge variant="outline" className="text-[10px]">
                  {d.evidence_count} minh chứng
                </Badge>
              )}
            </div>
          </button>
        );
      })}
    </aside>
  );
}
