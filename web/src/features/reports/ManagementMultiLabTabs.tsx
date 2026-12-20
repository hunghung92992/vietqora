import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, Download, Loader2 } from "lucide-react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { ApiError } from "@/lib/api";
import { MultiLabChart } from "./ReportsCharts";
import { reportsApi } from "./api";
import type { ManagementReviewRequest } from "./types";

function errorText(error: unknown): string {
  return error instanceof ApiError ? error.detail : error instanceof Error ? error.message : "Không thể tải báo cáo.";
}

export function ReportsLoading() {
  return (
    <div className="flex min-h-40 items-center justify-center gap-2 text-sm text-muted-foreground" role="status" aria-live="polite">
      <Loader2 className="size-4 animate-spin" aria-hidden="true" />Đang tải báo cáo…
    </div>
  );
}

export function ReportsErrorBox({ error }: { error: unknown }) {
  return (
    <Alert variant="destructive">
      <AlertTriangle className="size-4" aria-hidden="true" />
      <AlertDescription>{errorText(error)}</AlertDescription>
    </Alert>
  );
}

export function ReportKpiCard({ title, value, detail }: { title: string; value: string; detail: string }) {
  return (
    <Card>
      <CardHeader className="pb-2"><CardTitle className="text-sm">{title}</CardTitle></CardHeader>
      <CardContent>
        <p className="text-2xl font-semibold tabular-nums">{value}</p>
        <p className="mt-1 text-xs text-muted-foreground">{detail}</p>
      </CardContent>
    </Card>
  );
}

export function ManagementTab({ tenantId, canLock }: { tenantId: string; canLock: boolean }) {
  const client = useQueryClient();
  const saved = useQuery({ queryKey: ["reports", "saved", tenantId], queryFn: reportsApi.saved });
  const [period, setPeriod] = React.useState("Năm 2026");
  const [format, setFormat] = React.useState<ManagementReviewRequest["format"]>("docx");
  const [lock, setLock] = React.useState(false);
  const exportPack = useMutation({
    mutationFn: () => reportsApi.managementReview({ period_label: period, format, lock }),
    onSuccess: () => void client.invalidateQueries({ queryKey: ["reports", "saved", tenantId] }),
  });

  return (
    <div className="space-y-4">
      <Card>
        <CardHeader><CardTitle className="text-sm">Xuất gói xem xét của lãnh đạo</CardTitle></CardHeader>
        <CardContent>
          <form
            className="grid gap-4 md:grid-cols-[1fr_180px_auto]"
            onSubmit={(event) => { event.preventDefault(); exportPack.mutate(); }}
          >
            <label className="space-y-1 text-sm">
              Kỳ báo cáo
              <Input name="period_label" value={period} maxLength={64} onChange={(event) => setPeriod(event.target.value)} required />
            </label>
            <label className="space-y-1 text-sm">
              Định dạng
              <select
                name="format"
                value={format}
                onChange={(event) => setFormat(event.target.value as ManagementReviewRequest["format"])}
                className="flex h-10 w-full rounded-md border border-input bg-card px-3 text-sm"
              >
                <option value="docx">DOCX</option>
                <option value="xlsx">XLSX</option>
                <option value="zip">ZIP</option>
              </select>
            </label>
            <div className="flex flex-col justify-end gap-2">
              <label className={`flex min-h-10 items-center gap-2 text-sm ${canLock ? "" : "text-muted-foreground"}`}>
                <input name="lock" type="checkbox" checked={lock} disabled={!canLock} onChange={(event) => setLock(event.target.checked)} />
                Chốt khóa SHA-256
              </label>
              <Button type="submit" disabled={exportPack.isPending || !period.trim()}>
                <Download className="mr-1.5 size-4" aria-hidden="true" />{exportPack.isPending ? "Đang xuất…" : "Xuất 1-click"}
              </Button>
            </div>
          </form>
          {!canLock ? <p className="mt-3 text-xs text-muted-foreground">Vai trò hiện tại chỉ có thể tải bản nháp.</p> : null}
          {exportPack.error ? <ReportsErrorBox error={exportPack.error} /> : null}
          {exportPack.data ? (
            <p className="mt-3 text-sm text-green-700">Đã tải gói báo cáo. SHA-256: <span className="font-mono">{exportPack.data}</span></p>
          ) : null}
        </CardContent>
      </Card>
      <Card>
        <CardHeader><CardTitle className="text-sm">Kho bản đã khóa bất biến</CardTitle></CardHeader>
        <CardContent>
          {saved.isPending ? <ReportsLoading /> : saved.isError ? <ReportsErrorBox error={saved.error} /> : (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <caption className="sr-only">Lịch sử gói báo cáo đã khóa</caption>
                <thead>
                  <tr className="border-b border-border">
                    <th scope="col" className="px-2 py-2">Kỳ</th>
                    <th scope="col" className="px-2 py-2">Loại</th>
                    <th scope="col" className="px-2 py-2">Đã khóa</th>
                    <th scope="col" className="px-2 py-2">SHA-256</th>
                  </tr>
                </thead>
                <tbody>
                  {saved.data.map((item) => (
                    <tr key={item.id} className="border-b border-border">
                      <th scope="row" className="px-2 py-2 font-medium">{item.period_label}</th>
                      <td className="px-2 py-2">{item.report_type}</td>
                      <td className="px-2 py-2 tabular-nums">
                        {item.locked_at
                          ? new Intl.DateTimeFormat("vi-VN", { dateStyle: "short", timeStyle: "short", timeZone: "Asia/Ho_Chi_Minh" }).format(new Date(item.locked_at))
                          : "—"}
                      </td>
                      <td className="max-w-xs break-all px-2 py-2 font-mono">{item.sha256 ?? "—"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}

export function MultiLabTab({ tenantId }: { tenantId: string }) {
  const report = useQuery({ queryKey: ["reports", "multi-lab", tenantId], queryFn: reportsApi.multiLab });
  if (report.isPending) return <ReportsLoading />;
  if (report.isError) return <ReportsErrorBox error={report.error} />;
  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-3">
        <ReportKpiCard title="Trung vị" value={`${report.data.median_score.toFixed(1)} điểm`} detail="Điểm tổng hợp ẩn danh" />
        <ReportKpiCard title="Phân vị 25" value={`${report.data.p25_score.toFixed(1)} điểm`} detail="Nhóm dưới" />
        <ReportKpiCard title="Phân vị 75" value={`${report.data.p75_score.toFixed(1)} điểm`} detail="Nhóm trên" />
      </div>
      <Card>
        <CardHeader><CardTitle className="text-sm">Biểu đồ đối sánh điểm tổng hợp ẩn danh</CardTitle></CardHeader>
        <CardContent><MultiLabChart labs={report.data.labs} /></CardContent>
      </Card>
      <Card>
        <CardContent className="p-0">
          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs">
              <caption className="sr-only">Xếp hạng đối sánh đa Lab ẩn danh</caption>
              <thead>
                <tr className="border-b border-border">
                  <th scope="col" className="px-3 py-2">Hạng</th>
                  <th scope="col" className="px-3 py-2">Mã ẩn danh</th>
                  <th scope="col" className="px-3 py-2 text-right">Điểm tổng hợp</th>
                  <th scope="col" className="px-3 py-2">Điểm 6 trụ cột</th>
                </tr>
              </thead>
              <tbody>
                {report.data.labs.map((lab) => (
                  <tr key={lab.lab_code} className="border-b border-border">
                    <th scope="row" className="px-3 py-2 tabular-nums">{lab.rank}</th>
                    <td className="px-3 py-2 font-mono">{lab.lab_code}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{lab.composite_score.toFixed(1)}</td>
                    <td className="px-3 py-2 tabular-nums">{lab.pillar_scores.map((score) => score.toFixed(0)).join(" · ")}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
