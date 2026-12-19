import * as React from "react";
import { Check } from "lucide-react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Textarea } from "@/components/ui/textarea";
import { calendarApi } from "./api";
import type { CalendarPermissions, Handover, HandoverInput } from "./types";
import { countJsonItems, formatDateTime } from "./utils";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : "Không thể hoàn tất thao tác.";
}

export function HandoverSection({ permissions }: { permissions: CalendarPermissions }) {
  const client = useQueryClient();
  const handovers = useQuery({ queryKey: ["mod015", "handovers"], queryFn: calendarApi.listHandovers });
  const [open, setOpen] = React.useState(false);
  const [form, setForm] = React.useState<HandoverInput>({
    department: "",
    shift_code: "CA SÁNG",
    handover_date: new Date().toISOString().slice(0, 10),
    notes: "",
  });

  const saveHandover = useMutation({
    mutationFn: () => calendarApi.createHandover(form),
    onSuccess: () => {
      setOpen(false);
      void client.invalidateQueries({ queryKey: ["mod015", "handovers"] });
    },
  });
  const confirmHandover = useMutation({
    mutationFn: calendarApi.confirmHandover,
    onSuccess: () => void client.invalidateQueries({ queryKey: ["mod015", "handovers"] }),
  });

  const handoverList = handovers.data ?? [];
  const err = handovers.error ?? saveHandover.error ?? confirmHandover.error;

  return (
    <>
      {err ? <Alert variant="destructive"><AlertDescription>{errorText(err)}</AlertDescription></Alert> : null}

      <Card>
        <CardHeader className="flex-row items-center justify-between">
          <div>
            <CardTitle>Sổ bàn giao ca trực</CardTitle>
            <p className="mt-1 text-xs text-muted-foreground">
              Snapshot hard-lock và tồn đọng được chụp tại thời điểm lập biên bản.
            </p>
          </div>
          {permissions.canWrite ? (
            <Button size="sm" variant="outline" onClick={() => setOpen(true)}>Lập bàn giao ca</Button>
          ) : null}
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-2">
          {handoverList.map((item) => (
            <HandoverCard
              key={item.id}
              item={item}
              permissions={permissions}
              busy={confirmHandover.isPending}
              onConfirm={() => confirmHandover.mutate(item.id)}
            />
          ))}
          {handoverList.length === 0 && !handovers.isPending ? (
            <p className="text-sm text-muted-foreground md:col-span-2">Chưa có biên bản bàn giao.</p>
          ) : null}
        </CardContent>
      </Card>

      <RightDrawer
        open={open}
        onClose={() => setOpen(false)}
        title="Lập bàn giao ca"
        description="Không nhập thông tin định danh bệnh nhân."
        preventClose={saveHandover.isPending}
        footer={
          <>
            <Button variant="outline" onClick={() => setOpen(false)}>Hủy</Button>
            <Button onClick={() => saveHandover.mutate()} disabled={saveHandover.isPending || !form.department.trim()}>
              Lập biên bản
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <label className="block space-y-1.5 text-xs font-medium">
            Bộ phận
            <Input value={form.department} onChange={(e) => setForm({ ...form, department: e.target.value })} />
          </label>
          <label className="block space-y-1.5 text-xs font-medium">
            Mã ca
            <Input value={form.shift_code} onChange={(e) => setForm({ ...form, shift_code: e.target.value })} />
          </label>
          <label className="block space-y-1.5 text-xs font-medium">
            Ngày bàn giao
            <Input type="date" value={form.handover_date} onChange={(e) => setForm({ ...form, handover_date: e.target.value })} />
          </label>
          <label className="block space-y-1.5 text-xs font-medium">
            Ghi chú
            <Textarea value={form.notes ?? ""} onChange={(e) => setForm({ ...form, notes: e.target.value })} />
          </label>
        </div>
      </RightDrawer>
    </>
  );
}

function HandoverCard({
  item,
  permissions,
  busy,
  onConfirm,
}: {
  item: Handover;
  permissions: CalendarPermissions;
  busy: boolean;
  onConfirm: () => void;
}) {
  return (
    <div className="rounded-lg border border-border p-3">
      <div className="flex items-start justify-between gap-2">
        <div>
          <p className="font-semibold">{item.department} · {item.shift_code}</p>
          <p className="mt-1 text-xs text-muted-foreground tabular-nums">
            {item.handover_date} · {item.confirmed_at ? `Đã nhận ${formatDateTime(item.confirmed_at)}` : "Chưa nhận ca"}
          </p>
        </div>
        <Badge variant={item.confirmed_at ? "success" : "warning"}>
          {item.confirmed_at ? "Đã xác nhận" : "Chờ nhận"}
        </Badge>
      </div>
      <div className="mt-3 flex flex-wrap gap-2 text-xs">
        <span className="rounded bg-destructive/10 px-2 py-1 text-destructive">
          Hard-lock: {countJsonItems(item.hard_locked_snapshot_json)}
        </span>
        <span className="rounded bg-warning/10 px-2 py-1 text-amber-800">
          Tồn đọng: {countJsonItems(item.pending_items_json)}
        </span>
      </div>
      {item.notes ? <p className="mt-3 border-t border-border pt-2 text-xs text-muted-foreground">{item.notes}</p> : null}
      {permissions.canWrite && !item.confirmed_at ? (
        <Button size="sm" variant="outline" className="mt-3" onClick={onConfirm} disabled={busy}>
          <Check className="size-3.5" aria-hidden="true" /> Xác nhận nhận ca
        </Button>
      ) : null}
    </div>
  );
}
