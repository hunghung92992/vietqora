import * as React from "react";
import { CalendarPlus, Download, Pencil, Trash2 } from "lucide-react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { calendarApi } from "./api";
import { HandoverSection } from "./HandoverSection";
import type { CalendarEvent, CalendarInput, CalendarPermissions } from "./types";
import {
  eventStatusLabel,
  eventTypeLabel,
  formatDateTime,
  localInputToUtcIso,
  utcIsoToLocalInput,
} from "./utils";

interface EventFormDraft {
  title: string;
  event_type: string;
  start_local: string;
  end_local: string;
  status: string;
}

const EMPTY_DRAFT: EventFormDraft = {
  title: "",
  event_type: "QUALITY",
  start_local: "",
  end_local: "",
  status: "OPEN",
};

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : "Không thể hoàn tất thao tác.";
}

export function ScheduleHandoverTab({ permissions }: { permissions: CalendarPermissions }) {
  const client = useQueryClient();
  const events = useQuery({ queryKey: ["mod015", "events"], queryFn: calendarApi.listEvents });
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [editing, setEditing] = React.useState<CalendarEvent | null>(null);
  const [eventForm, setEventForm] = React.useState<EventFormDraft>(EMPTY_DRAFT);

  const saveEvent = useMutation({
    mutationFn: () => {
      const startIso = localInputToUtcIso(eventForm.start_local);
      if (!startIso) throw new Error("Thời gian bắt đầu không hợp lệ.");
      const endIso = eventForm.end_local ? localInputToUtcIso(eventForm.end_local) : null;
      if (eventForm.end_local && !endIso) throw new Error("Thời gian kết thúc không hợp lệ.");
      const payload: CalendarInput = {
        title: eventForm.title.trim(),
        event_type: eventForm.event_type,
        start_at: startIso,
        end_at: endIso,
        status: eventForm.status,
      };
      return editing ? calendarApi.updateEvent(editing.id, payload) : calendarApi.createEvent(payload);
    },
    onSuccess: () => {
      setDrawerOpen(false);
      void client.invalidateQueries({ queryKey: ["mod015", "events"] });
    },
  });
  const removeEvent = useMutation({
    mutationFn: calendarApi.deleteEvent,
    onSuccess: () => void client.invalidateQueries({ queryKey: ["mod015", "events"] }),
  });
  const downloadIcs = useMutation({ mutationFn: calendarApi.downloadIcs });
  const [exportMonth, setExportMonth] = React.useState(new Date().getMonth() + 1);
  const [exportYear, setExportYear] = React.useState(new Date().getFullYear());
  const downloadMonth = useMutation({ mutationFn: () => calendarApi.downloadMonthlyCalendar(exportYear, exportMonth) });

  const list = events.data ?? [];
  const err = events.error ?? saveEvent.error ?? removeEvent.error ?? downloadIcs.error ?? downloadMonth.error;

  return (
    <div className="space-y-4">
      {err ? <Alert variant="destructive"><AlertDescription>{errorText(err)}</AlertDescription></Alert> : null}

      <Card>
        <CardHeader className="flex-row flex-wrap items-center justify-between gap-3">
          <div>
            <CardTitle>Lịch công việc</CardTitle>
            <p className="mt-1 text-xs text-muted-foreground">{list.length} sự kiện · giờ hiển thị theo múi giờ Việt Nam</p>
          </div>
          <div className="flex flex-wrap gap-2">
            {permissions.canWrite ? (
              <Button
                size="sm"
                onClick={() => {
                  setEditing(null);
                  setEventForm({ ...EMPTY_DRAFT });
                  setDrawerOpen(true);
                }}
              >
                <CalendarPlus className="size-3.5" aria-hidden="true" /> Thêm sự kiện
              </Button>
            ) : null}
            <Button size="sm" variant="outline" onClick={() => downloadIcs.mutate()} disabled={downloadIcs.isPending}>
              <Download className="size-3.5" aria-hidden="true" /> {downloadIcs.isPending ? "Đang tải…" : "Tải lịch .ics"}
            </Button>
            <label className="flex items-center gap-1.5 text-xs font-medium">Tháng <Input className="h-9 w-16 tabular-nums" type="number" min={1} max={12} value={exportMonth} onChange={(event) => setExportMonth(Number(event.target.value))} /></label>
            <label className="flex items-center gap-1.5 text-xs font-medium">Năm <Input className="h-9 w-20 tabular-nums" type="number" min={2000} max={2200} value={exportYear} onChange={(event) => setExportYear(Number(event.target.value))} /></label>
            <Button size="sm" variant="outline" onClick={() => downloadMonth.mutate()} disabled={downloadMonth.isPending}><Download className="size-3.5" aria-hidden="true" /> {downloadMonth.isPending ? "Đang tải…" : "Xuất lịch tháng (DOCX)"}</Button>
          </div>
        </CardHeader>
        <CardContent className="p-0">
          <div className="overflow-x-auto">
            <table className="w-full min-w-[700px] text-left text-xs">
              <caption className="sr-only">Lịch công việc</caption>
              <thead className="border-y border-border bg-muted/40 text-muted-foreground">
                <tr>
                  <th scope="col" className="px-4 py-2.5">Công việc</th>
                  <th scope="col" className="px-4 py-2.5">Loại</th>
                  <th scope="col" className="px-4 py-2.5">Bắt đầu</th>
                  <th scope="col" className="px-4 py-2.5">Kết thúc</th>
                  <th scope="col" className="px-4 py-2.5">Trạng thái</th>
                  <th scope="col" className="px-4 py-2.5 text-right">Thao tác</th>
                </tr>
              </thead>
              <tbody>
                {list.map((event) => (
                  <tr key={event.id} className="border-b border-border last:border-0">
                    <td className="px-4 py-3 font-medium">{event.title}</td>
                    <td className="px-4 py-3 text-muted-foreground">{eventTypeLabel(event.event_type)}</td>
                    <td className="px-4 py-3 tabular-nums">{formatDateTime(event.start_at)}</td>
                    <td className="px-4 py-3 tabular-nums">{formatDateTime(event.end_at)}</td>
                    <td className="px-4 py-3">
                      <Badge variant={event.status === "OPEN" ? "success" : "secondary"}>
                        {eventStatusLabel(event.status)}
                      </Badge>
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex justify-end gap-1">
                        {permissions.canWrite ? (
                          <Button
                            size="sm"
                            variant="ghost"
                            aria-label={`Sửa ${event.title}`}
                            onClick={() => {
                              setEditing(event);
                              setEventForm({
                                title: event.title,
                                event_type: event.event_type,
                                start_local: utcIsoToLocalInput(event.start_at),
                                end_local: utcIsoToLocalInput(event.end_at),
                                status: event.status,
                              });
                              setDrawerOpen(true);
                            }}
                          >
                            <Pencil className="size-3" aria-hidden="true" /> Sửa
                          </Button>
                        ) : null}
                        {permissions.canWrite && ["OPEN", "CANCELLED"].includes(event.status) ? (
                          <Button
                            size="sm"
                            variant="ghost"
                            aria-label={`Xóa ${event.title}`}
                            onClick={() => removeEvent.mutate(event.id)}
                          >
                            <Trash2 className="size-3 text-destructive" aria-hidden="true" />
                          </Button>
                        ) : null}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            {list.length === 0 && !events.isPending ? (
              <p className="px-4 py-8 text-center text-sm text-muted-foreground">
                Chưa có sự kiện. Tạo lịch cho ca trực hoặc kiểm tra chất lượng tiếp theo.
              </p>
            ) : null}
          </div>
        </CardContent>
      </Card>

      <HandoverSection permissions={permissions} />

      <RightDrawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title={editing ? "Sửa sự kiện" : "Thêm sự kiện"}
        description="Nhập thông tin công việc theo giờ địa phương; hệ thống tự chuẩn hóa UTC khi lưu."
        preventClose={saveEvent.isPending}
        footer={
          <>
            <Button variant="outline" onClick={() => setDrawerOpen(false)}>Hủy</Button>
            <Button onClick={() => saveEvent.mutate()} disabled={saveEvent.isPending || !eventForm.title.trim() || !eventForm.start_local}>
              Lưu sự kiện
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <label className="block space-y-1.5 text-xs font-medium">
            Tên công việc
            <Input value={eventForm.title} onChange={(e) => setEventForm({ ...eventForm, title: e.target.value })} />
          </label>
          <label className="block space-y-1.5 text-xs font-medium">
            Loại công việc
            <Select value={eventForm.event_type} onChange={(e) => setEventForm({ ...eventForm, event_type: e.target.value })}>
              <option value="QUALITY">Chất lượng</option>
              <option value="MAINTENANCE">Bảo trì</option>
              <option value="SHIFT">Ca trực</option>
              <option value="OTHER">Khác</option>
            </Select>
          </label>
          <div className="grid gap-4 sm:grid-cols-2">
            <label className="block space-y-1.5 text-xs font-medium">
              Bắt đầu
              <Input type="datetime-local" value={eventForm.start_local} onChange={(e) => setEventForm({ ...eventForm, start_local: e.target.value })} />
            </label>
            <label className="block space-y-1.5 text-xs font-medium">
              Kết thúc
              <Input type="datetime-local" value={eventForm.end_local} onChange={(e) => setEventForm({ ...eventForm, end_local: e.target.value })} />
            </label>
          </div>
        </div>
      </RightDrawer>
    </div>
  );
}
