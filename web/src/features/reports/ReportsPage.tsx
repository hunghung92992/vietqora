import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { BarChart3, Download, FileLock2, Layers3, RefreshCw } from "lucide-react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { useAuth } from "@/contexts/auth-context";
import { isSimplifiedRole } from "@/lib/navigation";
import {
  ManagementTab,
  MultiLabTab,
  ReportKpiCard,
  ReportsErrorBox,
  ReportsLoading,
} from "./ManagementMultiLabTabs";
import { ReportsCharts } from "./ReportsCharts";
import { reportsApi } from "./api";
import {
  canExportRaw,
  canLockManagementReview,
  canViewMultiLab,
  dateRangeError,
  flattenClusterMetrics,
  formatNumber,
  formatPercent,
  formatVnd,
} from "./utils";

const TABS = [
  { id: "executive", label: "Tổng quan QIs", icon: BarChart3 },
  { id: "clusters", label: "5 cụm báo cáo", icon: Layers3 },
  { id: "management", label: "Gói xem xét lãnh đạo", icon: FileLock2 },
  { id: "multi", label: "Đối sánh đa Lab", icon: BarChart3 },
] as const;
type TabId = (typeof TABS)[number]["id"];

function recentDate(days: number): string {
  const date = new Date();
  date.setDate(date.getDate() - days);
  return date.toISOString().slice(0, 10);
}

function ExecutiveTab({ tenantId, from, to }: { tenantId: string; from: string; to: string }) {
  const report = useQuery({
    queryKey: ["reports", "qis", tenantId, from, to],
    queryFn: () => reportsApi.qis(from, to),
  });
  if (report.isPending) return <ReportsLoading />;
  if (report.isError) return <ReportsErrorBox error={report.error} />;
  const p = report.data.pillars;
  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        <ReportKpiCard title="IQC & Six Sigma" value={formatPercent(p.iqc.pass_rate_pct)} detail={`${formatNumber(p.iqc.sigma_ge_6_count)} chỉ tiêu Sigma ≥ 6 · ${formatNumber(p.iqc.hard_lock_count)} Hard-Lock`} />
        <ReportKpiCard title="EQA" value={formatPercent(p.eqa.pass_rate_pct)} detail={`${formatNumber(p.eqa.valid_rounds)} đợt hợp lệ · đã loại VOID`} />
        <ReportKpiCard title="CAPA" value={formatNumber(p.capa.open_count)} detail={`${formatNumber(p.capa.overdue_count)} quá hạn · ${formatPercent(p.capa.closed_on_time_pct)} đóng đúng hạn`} />
        <ReportKpiCard title="Thiết bị" value={formatPercent(p.equipment.reliability?.uptime_pct)} detail={`${formatNumber(p.equipment.reliability?.mtbf_hours)} giờ MTBF · ${formatNumber(p.equipment.reliability?.mttr_hours)} giờ MTTR`} />
        <ReportKpiCard title="Kho FEFO" value={p.inventory.inventory_value_vnd !== undefined ? formatVnd(p.inventory.inventory_value_vnd) : "Đã ẩn"} detail={`${formatPercent(p.inventory.waste_rate_pct)} tỷ lệ hao hụt`} />
        <ReportKpiCard title="XNGTSD & Cảnh báo" value={formatPercent(p.xngtsd_coverage_pct)} detail={`${formatPercent(p.alert_sla_on_time_pct)} SLA · ${formatNumber(p.lis_disconnect_over_5m)} lần LIS > 5 phút`} />
      </div>
      <ReportsCharts report={report.data} />
      <Card>
        <CardContent className="grid gap-3 p-4 text-sm sm:grid-cols-2">
          <p><strong>CME thực hành:</strong> {formatNumber(report.data.cme.practice_completions)}</p>
          <p><strong>Xác nhận tài liệu:</strong> {formatNumber(report.data.cme.document_acknowledgements)}</p>
        </CardContent>
      </Card>
    </div>
  );
}

function ClustersTab({ tenantId, from, to, canRaw, simplified }: { tenantId: string; from: string; to: string; canRaw: boolean; simplified: boolean }) {
  const report = useQuery({
    queryKey: ["reports", "clusters", tenantId, from, to],
    queryFn: () => reportsApi.clusters(from, to),
  });
  const raw = useMutation({ mutationFn: reportsApi.raw });
  if (report.isPending) return <ReportsLoading />;
  if (report.isError) return <ReportsErrorBox error={report.error} />;
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-sm text-muted-foreground">Năm cụm báo cáo liên phân hệ trong khoảng đã chọn.</p>
        {canRaw ? (
          <div className="flex gap-2">
            <Button type="button" size="sm" variant="outline" onClick={() => raw.mutate("csv")} disabled={raw.isPending}>
              <Download className="mr-1.5 size-3.5" aria-hidden="true" />CSV
            </Button>
            <Button type="button" size="sm" variant="outline" onClick={() => raw.mutate("json")} disabled={raw.isPending}>
              JSON
            </Button>
          </div>
        ) : null}
      </div>
      {raw.error ? <ReportsErrorBox error={raw.error} /> : null}
      <div className="grid gap-3 lg:grid-cols-2">
        {report.data.clusters.map((cluster) => (
          <Card key={cluster.id}>
            <CardHeader>
              <CardTitle className="text-sm">{cluster.label}</CardTitle>
              {!simplified ? (
                <div className="flex flex-wrap gap-1">
                  {cluster.modules.map((module) => <Badge key={module} variant="secondary">{module}</Badge>)}
                </div>
              ) : null}
            </CardHeader>
            <CardContent className="grid grid-cols-2 gap-2 text-xs">
              {flattenClusterMetrics(cluster).map((item) => (
                <div key={item.key} className="rounded border border-border p-2">
                  <span className="block text-muted-foreground">{item.label}</span>
                  <strong className="tabular-nums">{item.display}</strong>
                </div>
              ))}
            </CardContent>
          </Card>
        ))}
      </div>
    </div>
  );
}

export function ReportsPage() {
  const { me } = useAuth();
  const client = useQueryClient();
  const [tab, setTab] = React.useState<TabId>("executive");
  const [from, setFrom] = React.useState(recentDate(90));
  const [to, setTo] = React.useState(new Date().toISOString().slice(0, 10));
  const rangeError = dateRangeError(from, to);
  const availableTabs = TABS.filter((item) => item.id !== "multi" || canViewMultiLab(me?.role ?? "VIEWER"));
  if (!me) return null;
  if (!me.tenant.enabled_modules.includes("MOD-016")) {
    return <Alert variant="warning"><AlertDescription>Phân hệ Báo cáo BI chưa được bật cho phòng xét nghiệm này.</AlertDescription></Alert>;
  }
  const tenantId = me.tenant.id;
  const simplified = isSimplifiedRole(me.role);
  return (
    <div className="space-y-4">
      <header className="border-b border-border pb-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-xl font-semibold tracking-tight">Báo cáo BI & Phân tích chất lượng</h1>
            <p className="mt-1 text-sm text-muted-foreground">Tổng hợp điều hành theo khoảng thời gian, có kiểm soát quyền và dữ liệu tài chính.</p>
          </div>
          <Button type="button" variant="outline" size="sm" onClick={() => void client.invalidateQueries({ queryKey: ["reports"] })}>
            <RefreshCw className="mr-1.5 size-3.5" aria-hidden="true" />Làm mới
          </Button>
        </div>
      </header>
      <form className="flex flex-wrap items-end gap-3" onSubmit={(event) => event.preventDefault()}>
        <label className="space-y-1 text-sm">Từ ngày<Input name="from" type="date" value={from} onChange={(event) => setFrom(event.target.value)} aria-invalid={Boolean(rangeError)} /></label>
        <label className="space-y-1 text-sm">Đến ngày<Input name="to" type="date" value={to} onChange={(event) => setTo(event.target.value)} aria-invalid={Boolean(rangeError)} /></label>
        {rangeError ? <p className="pb-2 text-xs text-destructive" role="alert">{rangeError}</p> : null}
      </form>
      <div role="tablist" aria-label="Các khu vực báo cáo" className="flex gap-1 overflow-x-auto border-b border-border">
        {availableTabs.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            aria-controls={`reports-panel-${id}`}
            tabIndex={tab === id ? 0 : -1}
            onClick={() => setTab(id)}
            onKeyDown={(event) => {
              if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
              event.preventDefault();
              const index = availableTabs.findIndex((item) => item.id === tab);
              const next = event.key === "ArrowRight" ? (index + 1) % availableTabs.length : (index - 1 + availableTabs.length) % availableTabs.length;
              setTab(availableTabs[next].id);
            }}
            className={`inline-flex min-h-11 shrink-0 items-center gap-2 border-b-2 px-3 text-sm font-medium focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${tab === id ? "border-primary text-primary" : "border-transparent text-muted-foreground hover:text-foreground"}`}
          >
            <Icon className="size-4" aria-hidden="true" />{label}
          </button>
        ))}
      </div>
      <div id={`reports-panel-${tab}`} role="tabpanel" tabIndex={0}>
        {rangeError ? <Alert variant="warning"><AlertDescription>Hãy sửa khoảng ngày trước khi tải dữ liệu.</AlertDescription></Alert> : tab === "executive" ? <ExecutiveTab tenantId={tenantId} from={from} to={to} /> : tab === "clusters" ? <ClustersTab tenantId={tenantId} from={from} to={to} canRaw={canExportRaw(me)} simplified={simplified} /> : tab === "management" ? <ManagementTab tenantId={tenantId} canLock={canLockManagementReview(me.role)} /> : <MultiLabTab tenantId={tenantId} />}
      </div>
    </div>
  );
}

export default ReportsPage;
