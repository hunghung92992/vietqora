import * as React from "react";
import { Bell, Check, LockKeyhole } from "lucide-react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "react-router-dom";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useAuth } from "@/contexts/auth-context";
import { canEditPage, canViewPage } from "@/lib/page-permissions";
import { calendarApi } from "./api";
import { formatDateTime, SOURCE_META } from "./utils";

export function AlertBellMenu({ isLocked }: { isLocked: boolean }) {
  const { me, canWrite } = useAuth();
  const client = useQueryClient();
  const [open, setOpen] = React.useState(false);
  const ref = React.useRef<HTMLDivElement | null>(null);
  const tenantId = me?.tenant.id ?? "";
  const canSeeCalendar = canViewPage(me, "calendar");
  const canWriteCalendar = canWrite && canEditPage(me, "calendar");
  const enabled = Boolean(
    me &&
      tenantId &&
      !isLocked &&
      canSeeCalendar &&
      me.tenant.enabled_modules.includes("MOD-015"),
  );

  const query = useQuery({
    queryKey: ["mod015", "alerts", "bell", tenantId],
    queryFn: () => calendarApi.listAlerts({ open_only: true }),
    enabled,
    staleTime: 10_000,
    refetchInterval: enabled ? 30_000 : false,
  });

  const acknowledge = useMutation({
    mutationFn: calendarApi.acknowledgeAlert,
    onSuccess: () => void client.invalidateQueries({ queryKey: ["mod015", "alerts"] }),
  });

  React.useEffect(() => {
    if (isLocked) setOpen(false);
  }, [isLocked]);

  React.useEffect(() => {
    if (!open) return;
    const handleOutside = (event: PointerEvent) => {
      if (ref.current && !ref.current.contains(event.target as Node)) setOpen(false);
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("pointerdown", handleOutside);
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("pointerdown", handleOutside);
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  const items = query.data?.alerts.slice(0, 5) ?? [];
  const count = query.data?.unprocessed_count ?? 0;

  return (
    <div className="relative" ref={ref}>
      <Button
        type="button"
        variant="ghost"
        size="icon"
        className="relative h-9 w-9"
        onClick={() => setOpen((value) => !value)}
        aria-label={count ? `Cảnh báo, ${count} chưa xử lý` : "Trung tâm cảnh báo"}
        aria-expanded={open}
        disabled={!enabled}
      >
        <Bell className="size-4" aria-hidden="true" />
        {count > 0 ? (
          <span className="absolute -right-0.5 -top-0.5 min-w-4 rounded-full bg-destructive px-1 text-[10px] font-bold leading-4 text-white tabular-nums">
            {count > 99 ? "99+" : count}
          </span>
        ) : null}
      </Button>
      {open ? (
        <div
          role="region"
          aria-label="Cảnh báo mới nhất"
          className="absolute right-0 top-11 z-30 w-[min(23rem,calc(100vw-1.5rem))] rounded-lg border border-border bg-card p-3 shadow-[0_12px_32px_rgb(15_23_42/0.14)]"
        >
          <div className="flex items-center justify-between border-b border-border pb-2">
            <div>
              <p className="text-sm font-semibold">Cảnh báo mới nhất</p>
              <p className="text-[11px] text-muted-foreground">{count} mục chưa xử lý</p>
            </div>
            {count > 0 ? (
              <Badge variant="destructive">Cần chú ý</Badge>
            ) : (
              <Badge variant="success">Ổn định</Badge>
            )}
          </div>
          {acknowledge.isError ? (
            <p className="mt-2 rounded bg-destructive/10 px-2 py-1 text-[11px] text-destructive" role="alert">
              {acknowledge.error instanceof Error ? acknowledge.error.message : "Không thể xác nhận cảnh báo."}
            </p>
          ) : null}
          <ul className="divide-y divide-border">
            {items.map((item) => {
              const meta = SOURCE_META[item.source_module];
              return (
                <li key={item.id} className="py-2.5">
                  <div className="flex gap-2">
                    <span
                      className={`mt-0.5 rounded border px-1.5 py-0.5 text-[10px] font-semibold ${meta?.className ?? ""}`}
                    >
                      {meta?.shortLabel ?? item.source_module}
                    </span>
                    <div className="min-w-0 flex-1">
                      <p className="line-clamp-2 text-xs font-medium">
                        {item.payload_json.message ?? "Cảnh báo cần xử lý"}
                      </p>
                      <p className="mt-1 text-[10px] text-muted-foreground">
                        {formatDateTime(item.updated_at)}
                      </p>
                    </div>
                    {item.is_non_dismissible ? (
                      <LockKeyhole className="size-3.5 shrink-0 text-destructive" aria-label="Bắt buộc xử lý" />
                    ) : null}
                  </div>
                  {canWriteCalendar && !item.acknowledged_by ? (
                    <Button
                      variant="link"
                      size="sm"
                      className="mt-1 h-7 px-0 text-xs"
                      onClick={() => acknowledge.mutate(item.id)}
                      disabled={acknowledge.isPending}
                    >
                      <Check className="size-3" aria-hidden="true" /> Xác nhận
                    </Button>
                  ) : null}
                </li>
              );
            })}
          </ul>
          {items.length === 0 ? (
            <p className="py-5 text-center text-xs text-muted-foreground">Chưa có cảnh báo mới.</p>
          ) : null}
          <Link
            to="/calendar"
            onClick={() => setOpen(false)}
            className="mt-2 block border-t border-border pt-2 text-center text-xs font-semibold text-primary hover:underline"
          >
            Mở Trung tâm Cảnh báo
          </Link>
        </div>
      ) : null}
    </div>
  );
}
