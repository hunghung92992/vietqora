import { CalendarClock, CheckSquare, Loader2, Lock, Paperclip } from "lucide-react";

import {
  CAPA_RISK_META,
  CAPA_SOURCE_LABELS,
  CAPA_STATUS_META,
  CAPA_STATUS_ORDER,
  formatDateVn,
} from "@/components/mod011/constants";
import { Badge } from "@/components/ui/badge";
import type { CapaIncidentDto } from "@/lib/types";
import { cn } from "@/lib/utils";

interface CapaKanbanBoardProps {
  items: CapaIncidentDto[];
  isLoading?: boolean;
  onSelect: (incident: CapaIncidentDto) => void;
}

export function CapaKanbanBoard({ items, isLoading = false, onSelect }: CapaKanbanBoardProps) {
  if (isLoading) {
    return (
      <div className="flex items-center justify-center gap-2 rounded-lg border border-border bg-card py-12 text-xs text-muted-foreground">
        <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
        <span>Đang tải tiến độ xử lý phiếu Sự cố / SKPH…</span>
      </div>
    );
  }
  return (
    <div
      className="overflow-x-auto pb-2 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
      tabIndex={0}
      role="region"
      aria-label="Bảng tiến độ xử lý 5 bước vòng đời phiếu Sự cố và CAPA"
    >
      <div className="grid min-w-[1050px] grid-cols-5 gap-3">
        {CAPA_STATUS_ORDER.map((status) => {
          const meta = CAPA_STATUS_META[status];
          const colItems = items.filter((it) => it.status === status);
          return (
            <div
              key={status}
              className="flex min-h-[360px] flex-col rounded-lg border border-border bg-muted/25"
            >
              <div className="flex items-center justify-between gap-2 border-b border-border bg-card px-3 py-2.5 rounded-t-lg">
                <span className="truncate text-xs font-semibold text-foreground">
                  {meta.label}
                </span>
                <Badge variant={meta.variant} className="shrink-0 tabular-nums text-[10px]">
                  {colItems.length}
                </Badge>
              </div>

              <div className="flex-1 space-y-2 p-2">
                {colItems.length === 0 ? (
                  <p className="py-8 text-center text-[11px] text-muted-foreground">
                    Trống
                  </p>
                ) : (
                  colItems.map((it) => {
                    const riskMeta = CAPA_RISK_META[it.risk_level];
                    return (
                      <button
                        key={it.id}
                        type="button"
                        onClick={() => onSelect(it)}
                        className={cn(
                          "w-full rounded-md border bg-card p-2.5 text-left transition-colors hover:border-primary/50 hover:bg-accent/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                          it.is_overdue ? "border-destructive/50" : "border-border",
                        )}
                      >
                        <div className="flex items-center justify-between gap-1.5">
                          <span className="font-mono text-[11px] font-semibold text-primary">
                            {it.ticket_code}
                          </span>
                          <Badge variant={riskMeta.variant} className="text-[10px]">
                            {riskMeta.label}
                          </Badge>
                        </div>

                        <div className="mt-1.5 line-clamp-2 text-xs font-semibold text-foreground">
                          {it.title}
                        </div>

                        <div className="mt-1.5 text-[11px] text-muted-foreground truncate">
                          {CAPA_SOURCE_LABELS[it.source_type]}
                          {it.equipment_code ? ` · ${it.equipment_code}` : ""}
                        </div>

                        <div className="mt-2 flex flex-wrap items-center justify-between gap-1.5 border-t border-border/60 pt-1.5 text-[10px] text-muted-foreground tabular-nums">
                          <span className="inline-flex items-center gap-1">
                            {it.closed_at ? (
                              <Lock className="size-3 text-super" aria-hidden="true" />
                            ) : (
                              <CalendarClock
                                className={cn(
                                  "size-3",
                                  it.is_overdue ? "text-destructive" : "text-muted-foreground",
                                )}
                                aria-hidden="true"
                              />
                            )}
                            <span className={it.is_overdue ? "font-semibold text-destructive" : ""}>
                              {it.due_date ? formatDateVn(it.due_date) : "Chưa đặt hạn"}
                            </span>
                          </span>

                          <div className="inline-flex items-center gap-2">
                            <span className="inline-flex items-center gap-0.5" title="Hành động hoàn thành">
                              <CheckSquare className="size-3" aria-hidden="true" />
                              {it.completed_actions_count}/{it.actions_count}
                            </span>
                            {it.evidence_count > 0 && (
                              <span className="inline-flex items-center gap-0.5" title="Minh chứng đính kèm">
                                <Paperclip className="size-3" aria-hidden="true" />
                                {it.evidence_count}
                              </span>
                            )}
                          </div>
                        </div>
                      </button>
                    );
                  })
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
