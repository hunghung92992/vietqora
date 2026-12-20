import * as React from "react";
import { Download, LockKeyhole, Plus, Save } from "lucide-react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { calendarApi } from "./api";
import type { CalendarPermissions } from "./types";
import { parseJsonArrayText } from "./utils";

const MONTHS = ["T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8", "T9", "T10", "T11", "T12"];
const SAMPLE_ITEM = { name: "Đánh giá nội bộ 2429-BYT", months: [3, 6, 9, 12], progress: 25 };

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : "Không thể hoàn tất thao tác.";
}

function planItems(value: unknown): Array<{ name?: string; months?: number[]; progress?: number }> {
  return Array.isArray(value)
    ? value.filter(
        (item): item is { name?: string; months?: number[]; progress?: number } =>
          typeof item === "object" && item !== null,
      )
    : [];
}

export function AnnualPlanTab({ permissions }: { permissions: CalendarPermissions }) {
  const client = useQueryClient();
  const [year, setYear] = React.useState(new Date().getFullYear());
  const [drawer, setDrawer] = React.useState(false);
  const [title, setTitle] = React.useState("");
  const [itemsText, setItemsText] = React.useState("[]");

  const parsedItems = React.useMemo(() => parseJsonArrayText(itemsText), [itemsText]);
  const plans = useQuery({ queryKey: ["mod015", "plans"], queryFn: calendarApi.listPlans });
  const save = useMutation({
    mutationFn: () => {
      if (!parsedItems.value) throw new Error(parsedItems.error ?? "JSON hạng mục không hợp lệ.");
      return calendarApi.savePlan(year, { title: title.trim(), items_json: parsedItems.value });
    },
    onSuccess: () => {
      setDrawer(false);
      void client.invalidateQueries({ queryKey: ["mod015", "plans"] });
    },
  });
  const approve = useMutation({
    mutationFn: () => calendarApi.approvePlan(year),
    onSuccess: () => void client.invalidateQueries({ queryKey: ["mod015", "plans"] }),
  });
  const exportPlan = useMutation({ mutationFn: ({ format }: { format: "docx" | "xlsx" }) => calendarApi.downloadAnnualPlan(year, format) });

  const plan = (plans.data ?? []).find((item) => item.plan_year === year);
  const items = planItems(plan?.items_json);
  const error = plans.error ?? save.error ?? approve.error ?? exportPlan.error;

  const openEditor = () => {
    setTitle(plan?.title ?? `Kế hoạch chất lượng năm ${year}`);
    setItemsText(JSON.stringify(plan?.items_json ?? [], null, 2));
    setDrawer(true);
  };

  const appendSampleItem = () => {
    const base = parsedItems.value ?? [];
    setItemsText(JSON.stringify([...base, SAMPLE_ITEM], null, 2));
  };

  return (
    <div className="space-y-4">
      {error ? <Alert variant="destructive"><AlertDescription>{errorText(error)}</AlertDescription></Alert> : null}
      <Card>
        <CardHeader className="flex-row flex-wrap items-center justify-between gap-3">
          <div>
            <CardTitle>Kế hoạch chất lượng 12 tháng</CardTitle>
            <p className="mt-1 text-xs text-muted-foreground">Ma trận hoạt động theo tháng, có thể lưu nháp trước khi ký khóa.</p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <label className="inline-flex items-center gap-2 text-xs font-medium">
              Năm
              <Input
                type="number"
                min={2000}
                max={2200}
                value={year}
                onChange={(e) => setYear(Number(e.target.value))}
                className="w-24 tabular-nums"
              />
            </label>
            {permissions.canWrite && plan?.status !== "LOCKED" ? (
              <Button size="sm" onClick={openEditor}>
                <Plus className="size-3.5" aria-hidden="true" /> Sửa kế hoạch
              </Button>
            ) : null}
            {permissions.canApprovePlan && plan && plan.status !== "LOCKED" ? (
              <Button size="sm" variant="super" onClick={() => approve.mutate()} disabled={approve.isPending}>
                <LockKeyhole className="size-3.5" aria-hidden="true" /> Phê duyệt & khóa
              </Button>
            ) : null}
            {plan ? <><Button size="sm" variant="outline" onClick={() => exportPlan.mutate({ format: "docx" })} disabled={exportPlan.isPending}><Download className="size-3.5" aria-hidden="true" /> Xuất DOCX</Button><Button size="sm" variant="outline" onClick={() => exportPlan.mutate({ format: "xlsx" })} disabled={exportPlan.isPending}><Download className="size-3.5" aria-hidden="true" /> Xuất Excel</Button></> : null}
          </div>
        </CardHeader>
        <CardContent>
          {plan?.status === "LOCKED" ? (
            <div className="mb-4 flex flex-wrap items-center gap-2 rounded-md border border-super/30 bg-super/5 px-3 py-2 text-xs text-super">
              <LockKeyhole className="size-4" aria-hidden="true" />
              <strong>ĐÃ KHÓA BẤT BIẾN · SHA-256</strong>
              <span className="break-all font-mono">{plan.sha256}</span>
            </div>
          ) : null}
          <div className="overflow-x-auto">
            <table className="w-full min-w-[820px] text-xs">
              <caption className="sr-only">Ma trận kế hoạch năm {year}</caption>
              <thead>
                <tr className="border-b border-border text-muted-foreground">
                  <th scope="col" className="w-64 px-3 py-2 text-left">Hạng mục</th>
                  {MONTHS.map((month) => <th scope="col" key={month} className="px-1 py-2 text-center">{month}</th>)}
                  <th scope="col" className="w-28 px-3 py-2 text-right">Tiến độ</th>
                </tr>
              </thead>
              <tbody>
                {items.map((item, index) => {
                  const months = item.months ?? [];
                  const progress = Math.min(100, Math.max(0, Number(item.progress ?? 0)));
                  return (
                    <tr key={`${item.name ?? "item"}-${index}`} className="border-b border-border last:border-0">
                      <th scope="row" className="px-3 py-3 text-left font-medium">{item.name ?? `Hạng mục ${index + 1}`}</th>
                      {MONTHS.map((_, monthIndex) => (
                        <td key={monthIndex} className="px-1 py-3 text-center">
                          {months.includes(monthIndex + 1) ? (
                            <span
                              className="inline-flex size-5 items-center justify-center rounded bg-primary text-[10px] font-bold text-white"
                              aria-label={`Thực hiện tháng ${monthIndex + 1}`}
                            >
                              •
                            </span>
                          ) : (
                            <span className="text-border" aria-hidden="true">·</span>
                          )}
                        </td>
                      ))}
                      <td className="px-3 py-3">
                        <div className="flex items-center justify-end gap-2">
                          <div className="h-2 w-16 overflow-hidden rounded-full bg-muted">
                            <div className="h-full bg-success" style={{ width: `${progress}%` }} />
                          </div>
                          <span className="tabular-nums">{progress}%</span>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            {!plan ? (
              <div className="py-10 text-center">
                <p className="text-sm font-medium">Chưa có kế hoạch cho năm {year}</p>
                <p className="mt-1 text-xs text-muted-foreground">Tạo bản nháp để bắt đầu ma trận công việc.</p>
                {permissions.canWrite ? (
                  <Button size="sm" className="mt-4" onClick={openEditor}>
                    <Plus className="size-3.5" aria-hidden="true" /> Tạo kế hoạch
                  </Button>
                ) : null}
              </div>
            ) : null}
          </div>
        </CardContent>
      </Card>

      <RightDrawer
        open={drawer}
        onClose={() => setDrawer(false)}
        title="Lưu kế hoạch chất lượng"
        description="Mỗi hạng mục gồm name, months (1..12) và progress (0..100)."
        preventClose={save.isPending}
        footer={
          <>
            <Button variant="outline" onClick={() => setDrawer(false)}>Hủy</Button>
            <Button
              onClick={() => save.mutate()}
              disabled={save.isPending || !title.trim() || Boolean(parsedItems.error)}
            >
              <Save className="size-3.5" aria-hidden="true" /> Lưu nháp
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <label className="block space-y-1.5 text-xs font-medium">
            Tiêu đề
            <Input value={title} onChange={(e) => setTitle(e.target.value)} />
          </label>
          <div className="space-y-1.5">
            <div className="flex items-center justify-between">
              <label htmlFor="plan-items-json" className="text-xs font-medium">Danh sách hạng mục (JSON)</label>
              <Button type="button" size="sm" variant="outline" onClick={appendSampleItem}>
                <Plus className="size-3" aria-hidden="true" /> Thêm dòng mẫu
              </Button>
            </div>
            <textarea
              id="plan-items-json"
              className="min-h-56 w-full rounded-md border border-input bg-card px-3 py-2 font-mono text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              value={itemsText}
              onChange={(e) => setItemsText(e.target.value)}
            />
            {parsedItems.error ? (
              <p className="text-xs text-destructive" role="alert">{parsedItems.error}</p>
            ) : null}
          </div>
        </div>
      </RightDrawer>
    </div>
  );
}
