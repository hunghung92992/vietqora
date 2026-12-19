import * as React from "react";
import { BellRing, Check, LockKeyhole, RefreshCw, X } from "lucide-react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { calendarApi } from "./api";
import type { AlertItem, AlertSource, CalendarPermissions, DigestPreview } from "./types";
import { escalationLabel, formatDateTime, severityLabel, SOURCE_META } from "./utils";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : "Không thể hoàn tất thao tác.";
}

export function AlertsCenterTab({ permissions }: { permissions: CalendarPermissions }) {
  const client = useQueryClient();
  const [source, setSource] = React.useState("");
  const [severity, setSeverity] = React.useState("");
  const [openOnly, setOpenOnly] = React.useState(true);
  const [digestOpen, setDigestOpen] = React.useState(false);

  const alerts = useQuery({
    queryKey: ["mod015", "alerts", source, severity, openOnly],
    queryFn: () => calendarApi.listAlerts({ source_module: source, severity, open_only: openOnly }),
  });
  const action = useMutation<unknown, Error, { id: string; kind: "ack" | "resolve" }>({
    mutationFn: ({ id, kind }) =>
      kind === "ack" ? calendarApi.acknowledgeAlert(id) : calendarApi.resolveAlert(id),
    onSuccess: () => void client.invalidateQueries({ queryKey: ["mod015", "alerts"] }),
  });
  const sync = useMutation({
    mutationFn: calendarApi.syncAlerts,
    onSuccess: () => void client.invalidateQueries({ queryKey: ["mod015", "alerts"] }),
  });
  const digest = useQuery({
    queryKey: ["mod015", "digest"],
    queryFn: calendarApi.digestPreview,
    enabled: digestOpen,
  });

  const data = alerts.data;
  const items = data?.alerts ?? [];
  const summary = data?.summary;

  return (
    <div className="space-y-4">
      {alerts.isError || action.isError || sync.isError ? (
        <Alert variant="destructive" role="alert">
          <AlertDescription>{errorText(alerts.error ?? action.error ?? sync.error)}</AlertDescription>
        </Alert>
      ) : null}

      <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-6">
        {(Object.keys(SOURCE_META) as AlertSource[]).map((key) => (
          <div key={key} className={`rounded-lg border p-3 ${SOURCE_META[key].className}`}>
            <p className="text-[11px] font-semibold">{SOURCE_META[key].label}</p>
            <p className="mt-1 text-2xl font-bold tabular-nums">{summary?.[key] ?? 0}</p>
          </div>
        ))}
      </div>

      <Card>
        <CardHeader className="flex-row flex-wrap items-center justify-between gap-3">
          <CardTitle className="flex items-center gap-2">
            <BellRing className="size-4 text-primary" aria-hidden="true" /> Cảnh báo đang theo dõi
          </CardTitle>
          <div className="flex flex-wrap items-center gap-2">
            <Select aria-label="Lọc nguồn" value={source} onChange={(e) => setSource(e.target.value)} className="w-auto min-w-32">
              <option value="">Tất cả nguồn</option>
              {Object.entries(SOURCE_META).map(([key, meta]) => (
                <option key={key} value={key}>{meta.label}</option>
              ))}
            </Select>
            <Select aria-label="Lọc mức độ" value={severity} onChange={(e) => setSeverity(e.target.value)} className="w-auto min-w-28">
              <option value="">Mọi mức độ</option>
              <option value="CRITICAL">Nghiêm trọng</option>
              <option value="WARNING">Cảnh báo</option>
              <option value="INFO">Thông tin</option>
            </Select>
            <label className="inline-flex min-h-9 items-center gap-2 rounded-md border border-border px-2.5 text-xs">
              <input type="checkbox" checked={openOnly} onChange={(e) => setOpenOnly(e.target.checked)} /> Đang mở
            </label>
            {permissions.canWrite ? (
              <Button size="sm" variant="outline" onClick={() => sync.mutate()} disabled={sync.isPending}>
                <RefreshCw className={sync.isPending ? "size-3.5 animate-spin" : "size-3.5"} aria-hidden="true" /> Quét 6 nguồn
              </Button>
            ) : null}
            <Button size="sm" variant="outline" onClick={() => setDigestOpen(true)}>Bản tin sáng</Button>
          </div>
        </CardHeader>
        <CardContent className="p-0">
          <div className="overflow-x-auto">
            <table className="w-full min-w-[760px] text-left text-xs">
              <caption className="sr-only">Danh sách cảnh báo theo nguồn</caption>
              <thead className="border-y border-border bg-muted/40 text-muted-foreground">
                <tr>
                  <th scope="col" className="px-4 py-2.5">Nguồn / nội dung</th>
                  <th scope="col" className="px-4 py-2.5">Mức độ</th>
                  <th scope="col" className="px-4 py-2.5">Lặp</th>
                  <th scope="col" className="px-4 py-2.5">Leo thang</th>
                  <th scope="col" className="px-4 py-2.5">Cập nhật</th>
                  <th scope="col" className="px-4 py-2.5 text-right">Thao tác</th>
                </tr>
              </thead>
              <tbody>
                {items.map((item) => (
                  <AlertRow
                    key={item.id}
                    item={item}
                    permissions={permissions}
                    busy={action.isPending}
                    onAction={(kind) => action.mutate({ id: item.id, kind })}
                  />
                ))}
              </tbody>
            </table>
          </div>
          {!alerts.isPending && items.length === 0 ? (
            <p className="px-4 py-10 text-center text-sm text-muted-foreground">
              Không có cảnh báo phù hợp. Hệ thống sẽ cập nhật khi có tín hiệu mới.
            </p>
          ) : null}
        </CardContent>
      </Card>

      <RightDrawer
        open={digestOpen}
        onClose={() => setDigestOpen(false)}
        title="Bản tin sáng"
        description="Tổng hợp cảnh báo mở và ghi chú bàn giao ca trong ngày (giờ Việt Nam)."
        size="lg"
      >
        {digest.isPending ? (
          <p className="text-sm text-muted-foreground">Đang tạo bản tin…</p>
        ) : digest.isError ? (
          <Alert variant="destructive"><AlertDescription>{errorText(digest.error)}</AlertDescription></Alert>
        ) : (
          <DigestView data={digest.data} />
        )}
      </RightDrawer>
    </div>
  );
}

function DigestView({ data }: { data?: DigestPreview }) {
  const counts = data?.source_counts ?? {};
  const list = data?.alerts ?? [];
  const handovers = data?.handover_summaries ?? [];
  return (
    <div className="space-y-4 text-xs">
      <p className="text-muted-foreground">Ngày tổng hợp: <strong className="text-foreground">{data?.date_vn ?? "Hôm nay"}</strong></p>
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
        {(Object.keys(SOURCE_META) as AlertSource[]).map((key) => (
          <div key={key} className={`rounded border p-2 ${SOURCE_META[key].className}`}>
            <p className="text-[11px] font-semibold">{SOURCE_META[key].label}</p>
            <p className="mt-0.5 text-lg font-bold tabular-nums">{counts[key] ?? 0}</p>
          </div>
        ))}
      </div>
      <div className="space-y-2">
        <p className="font-semibold text-foreground">Cảnh báo ưu tiên ({list.length})</p>
        {list.length === 0 ? (
          <p className="text-muted-foreground">Không có cảnh báo mở trong bản tin hôm nay.</p>
        ) : (
          <ul className="divide-y divide-border rounded-md border border-border">
            {list.map((item) => (
              <li key={item.id} className="flex items-start justify-between gap-2 p-2.5">
                <p className="font-medium text-foreground">{item.message}</p>
                <Badge variant={item.severity.toUpperCase() === "CRITICAL" ? "destructive" : "warning"}>
                  {severityLabel(item.severity)}
                </Badge>
              </li>
            ))}
          </ul>
        )}
      </div>
      <div className="space-y-2">
        <p className="font-semibold text-foreground">Ghi chú bàn giao chưa đóng ({handovers.length})</p>
        {handovers.length === 0 ? (
          <p className="text-muted-foreground">Không có ghi chú bàn giao tồn đọng.</p>
        ) : (
          <ul className="list-disc space-y-1 pl-5 text-muted-foreground">
            {handovers.map((note, idx) => <li key={idx}>{note || "(Không có ghi chú)"}</li>)}
          </ul>
        )}
      </div>
    </div>
  );
}

function AlertRow({
  item,
  permissions,
  busy,
  onAction,
}: {
  item: AlertItem;
  permissions: CalendarPermissions;
  busy: boolean;
  onAction: (kind: "ack" | "resolve") => void;
}) {
  const meta = SOURCE_META[item.source_module] ?? SOURCE_META.CAPA_VALIDATION;
  return (
    <tr className="border-b border-border align-top last:border-0">
      <td className="px-4 py-3">
        <div className="flex items-start gap-2">
          <span className={`mt-0.5 rounded border px-1.5 py-0.5 text-[10px] font-semibold ${meta.className}`}>
            {meta.shortLabel}
          </span>
          <div>
            <p className="font-medium text-foreground">{item.payload_json.message ?? "Cảnh báo cần xử lý"}</p>
            <p className="mt-0.5 text-[11px] text-muted-foreground">
              {item.payload_json.rule_code ?? "—"} · {item.payload_json.entity_id ?? "Không có mã đối tượng"}
            </p>
          </div>
        </div>
      </td>
      <td className="px-4 py-3">
        <Badge variant={item.severity === "CRITICAL" ? "destructive" : item.severity === "WARNING" ? "warning" : "secondary"}>
          {severityLabel(item.severity)}
        </Badge>
        {item.is_non_dismissible ? (
          <span className="mt-1 flex items-center gap-1 text-[10px] font-semibold text-destructive">
            <LockKeyhole className="size-3" aria-hidden="true" /> Bắt buộc xử lý
          </span>
        ) : null}
      </td>
      <td className="px-4 py-3 font-semibold tabular-nums">{item.occurrence_count}</td>
      <td className="px-4 py-3 text-muted-foreground">{escalationLabel(item.escalation_level)}</td>
      <td className="px-4 py-3 whitespace-nowrap tabular-nums text-muted-foreground">{formatDateTime(item.updated_at)}</td>
      <td className="px-4 py-3">
        <div className="flex justify-end gap-1.5">
          {permissions.canWrite && !item.acknowledged_by ? (
            <Button size="sm" variant="outline" onClick={() => onAction("ack")} disabled={busy}>
              <Check className="size-3" aria-hidden="true" /> Xác nhận
            </Button>
          ) : null}
          {permissions.canWrite ? (
            <Button
              size="sm"
              variant="ghost"
              onClick={() => onAction("resolve")}
              disabled={busy || item.is_non_dismissible}
              title={
                item.is_non_dismissible
                  ? "Cảnh báo bắt buộc chỉ tự đóng khi xử lý xong tại nguồn"
                  : "Đóng cảnh báo"
              }
            >
              <X className="size-3" aria-hidden="true" /> Đóng
            </Button>
          ) : null}
        </div>
      </td>
    </tr>
  );
}
