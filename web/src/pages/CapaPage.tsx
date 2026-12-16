import * as React from "react";
import { Link, useSearchParams } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  AlertCircle,
  ArrowRight,
  Building2,
  Eye,
  FileSpreadsheet,
  Kanban,
  Loader2,
  Lock,
  Paperclip,
  Plus,
  Search,
  Settings2,
  Table2,
} from "lucide-react";

import { CapaDetailDrawer } from "@/components/mod011/CapaDetailDrawer";
import { CapaDocxConfigDialog } from "@/components/mod011/CapaDocxConfigDialog";
import { CapaKanbanBoard } from "@/components/mod011/CapaKanbanBoard";
import { QuickReportDrawer } from "@/components/mod011/QuickReportDrawer";
import {
  type CapaBm02RowInput,
  type CapaDocxTemplateConfig,
  exportCapaBm02Docx,
  loadCapaDocxConfig,
  saveCapaDocxConfig,
} from "@/components/mod011/capaDocxExport";
import {
  CAPA_RISK_META,
  CAPA_SOURCE_LABELS,
  CAPA_STATUS_META,
  CAPA_STATUS_ORDER,
  canApproveCapa,
  canReopenCapa,
  formatDateVn,
} from "@/components/mod011/constants";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import { isSimplifiedRole } from "@/lib/navigation";
import type {
  CapaIncidentDto,
  CapaRiskLevel,
  CapaSourceType,
  CapaStatus,
} from "@/lib/types";
import { cn } from "@/lib/utils";

type ViewMode = "table" | "kanban";
const VIEW_TABS: readonly ViewMode[] = ["table", "kanban"];
const EMPTY_ITEMS: CapaIncidentDto[] = [];

export function CapaPage() {
  const { me, isViewer, isSuperAdmin } = useAuth();
  const [searchParams, setSearchParams] = useSearchParams();

  const simplified = isSimplifiedRole(me?.role);
  const canApprove = canApproveCapa(me);
  const canReopen = canReopenCapa(me);

  const [viewMode, setViewMode] = React.useState<ViewMode>("table");
  const tabRefs = React.useRef<Record<ViewMode, HTMLButtonElement | null>>({
    table: null,
    kanban: null,
  });

  // Filters
  const [searchText, setSearchText] = React.useState("");
  const deferredSearch = React.useDeferredValue(searchText);
  const [statusFilter, setStatusFilter] = React.useState("");
  const [riskFilter, setRiskFilter] = React.useState("");
  const [sourceFilter, setSourceFilter] = React.useState("");
  const [overdueOnly, setOverdueOnly] = React.useState(
    () => searchParams.get("overdue") === "true",
  );

  // Drawers & Export Word BM.02
  const [quickOpen, setQuickOpen] = React.useState(false);
  const [selectedTicketId, setSelectedTicketId] = React.useState<string | null>(
    () => searchParams.get("id"),
  );
  const [docxConfigOpen, setDocxConfigOpen] = React.useState(false);
  const [docxConfig, setDocxConfig] = React.useState<CapaDocxTemplateConfig>(() =>
    loadCapaDocxConfig(me?.tenant.id),
  );
  const [exportingBm02, setExportingBm02] = React.useState(false);
  const [exportError, setExportError] = React.useState<string | null>(null);
  const exportingBm02Ref = React.useRef(false);
  const activeTenantIdRef = React.useRef<string | undefined>(me?.tenant.id);
  const mountedRef = React.useRef(true);
  activeTenantIdRef.current = me?.tenant.id;

  React.useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  React.useEffect(() => {
    setDocxConfig(loadCapaDocxConfig(me?.tenant.id));
  }, [me?.tenant.id]);

  const actionParam = searchParams.get("action");
  const overdueParam = searchParams.get("overdue");
  const idParam = searchParams.get("id");

  React.useEffect(() => {
    if (actionParam === "new" && !isViewer) {
      setQuickOpen(true);
    }
  }, [actionParam, isViewer]);

  React.useEffect(() => {
    setOverdueOnly(overdueParam === "true");
  }, [overdueParam]);

  React.useEffect(() => {
    if (idParam) {
      setSelectedTicketId(idParam);
    }
  }, [idParam]);

  const clearActionParam = () => {
    if (searchParams.get("action") === "new") {
      const next = new URLSearchParams(searchParams);
      next.delete("action");
      setSearchParams(next, { replace: true });
    }
  };

  const clearIdParam = () => {
    if (searchParams.has("id")) {
      const next = new URLSearchParams(searchParams);
      next.delete("id");
      setSearchParams(next, { replace: true });
    }
  };

  const handleToggleOverdueOnly = (checked: boolean) => {
    setOverdueOnly(checked);
    const next = new URLSearchParams(searchParams);
    if (checked) {
      next.set("overdue", "true");
    } else {
      next.delete("overdue");
    }
    setSearchParams(next, { replace: true });
  };

  const listQuery = useQuery({
    queryKey: [
      "mod011",
      "incidents",
      {
        statusFilter,
        riskFilter,
        sourceFilter,
        overdueOnly,
        q: deferredSearch.trim(),
      },
    ],
    queryFn: () =>
      apiClient.listCapaIncidents({
        status: statusFilter || undefined,
        risk_level: riskFilter || undefined,
        source_type: sourceFilter || undefined,
        overdue_only: overdueOnly || undefined,
        q: deferredSearch.trim() || undefined,
      }),
    enabled: Boolean(me) && !(isSuperAdmin && !me?.super_context),
  });

  const handleTabKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (
      e.key !== "ArrowLeft" &&
      e.key !== "ArrowRight" &&
      e.key !== "Home" &&
      e.key !== "End"
    ) {
      return;
    }
    e.preventDefault();
    const idx = VIEW_TABS.indexOf(viewMode);
    const nextIdx =
      e.key === "Home"
        ? 0
        : e.key === "End"
          ? VIEW_TABS.length - 1
          : e.key === "ArrowRight"
            ? (idx + 1) % VIEW_TABS.length
            : (idx - 1 + VIEW_TABS.length) % VIEW_TABS.length;
    const next = VIEW_TABS[nextIdx];
    setViewMode(next);
    tabRefs.current[next]?.focus();
  };

  if (isSuperAdmin && !me?.super_context) {
    return (
      <div className="mx-auto max-w-xl py-8">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <Building2 className="size-4 text-super" aria-hidden="true" />
              Cần chọn Phòng Xét nghiệm (Super Lab Switcher)
            </CardTitle>
            <CardDescription>
              Tài khoản Quản trị Toàn hệ thống phải chuyển vào ngữ cảnh một Lab cụ thể để xem và xử lý
              Sự cố, SKPH & CAPA theo cơ chế cô lập RLS.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Button asChild size="sm">
              <Link to="/super/labs">
                Mở danh sách Phòng Xét nghiệm
                <ArrowRight className="size-4" aria-hidden="true" />
              </Link>
            </Button>
          </CardContent>
        </Card>
      </div>
    );
  }

  const items = listQuery.data?.items ?? EMPTY_ITEMS;
  const summary = listQuery.data?.summary;

  const handleExportBm02 = async (overrideConfig?: CapaDocxTemplateConfig) => {
    if (exportingBm02Ref.current || listQuery.isLoading || listQuery.isError) return;
    exportingBm02Ref.current = true;
    const snapTenantId = me?.tenant.id;
    const snapTenant = me?.tenant;
    setExportError(null);
    setExportingBm02(true);
    try {
      const cfg = overrideConfig ?? loadCapaDocxConfig(snapTenantId);
      // Nạp chi tiết danh sách hành động cho các phiếu có hành động (tối đa 6 request song song/đợt)
      const rows: CapaBm02RowInput[] = items.map((incident) => ({
        incident,
        actions: [],
      }));
      const withActions = rows
        .map((row, index) => ({ row, index }))
        .filter(({ row }) => row.incident.actions_count > 0);

      let failedCount = 0;
      const BATCH_SIZE = 6;
      for (let i = 0; i < withActions.length; i += BATCH_SIZE) {
        if (!mountedRef.current || activeTenantIdRef.current !== snapTenantId) {
          return;
        }
        const batch = withActions.slice(i, i + BATCH_SIZE);
        const settled = await Promise.allSettled(
          batch.map(({ row }) => apiClient.getCapaIncident(row.incident.id)),
        );
        settled.forEach((res, offset) => {
          if (res.status === "fulfilled") {
            rows[batch[offset].index].actions = res.value.actions ?? [];
          } else {
            failedCount += 1;
          }
        });
      }

      if (!mountedRef.current || activeTenantIdRef.current !== snapTenantId) {
        return;
      }
      if (failedCount > 0) {
        setExportError(
          `Không thể tải đầy đủ chi tiết hành động cho ${failedCount} phiếu. Vui lòng thử xuất lại để đảm bảo Sổ BM.02 chính xác.`,
        );
        return;
      }

      await exportCapaBm02Docx({
        rows,
        tenant: snapTenant,
        config: cfg,
      });
    } catch (err) {
      if (mountedRef.current && activeTenantIdRef.current === snapTenantId) {
        setExportError(
          err instanceof ApiError
            ? err.detail
            : err instanceof Error && err.message
              ? err.message
              : "Không thể xuất Sổ theo dõi BM.02. Vui lòng thử lại.",
        );
      }
    } finally {
      exportingBm02Ref.current = false;
      if (mountedRef.current) {
        setExportingBm02(false);
      }
    }
  };

  return (
    <div className="space-y-4">
      {/* Đầu trang Clinical Compact gọn sạch — ẩn mã MOD-011 với LAB_STAFF & VIEWER */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <h1 className="text-lg font-bold tracking-tight text-foreground">
            Sự cố, SKPH & CAPA
          </h1>
          {!simplified && <Badge variant="outline">MOD-011</Badge>}
          {isViewer && (
            <Badge variant="secondary">
              <Eye className="size-3" aria-hidden="true" />
              Chỉ xem
            </Badge>
          )}
        </div>

        {!isViewer && (
          <Button
            type="button"
            size="default"
            className="h-9 gap-1.5 px-4 text-sm font-semibold"
            onClick={() => setQuickOpen(true)}
            data-testid="capa-quick-report-btn"
          >
            <Plus className="size-4" aria-hidden="true" />
            Báo sự cố mới
          </Button>
        )}
      </div>

      {listQuery.isError && (
        <Alert variant="destructive">
          <AlertCircle className="size-4" aria-hidden="true" />
          <AlertDescription>
            {listQuery.error instanceof ApiError
              ? listQuery.error.detail
              : "Không thể tải danh sách Sự cố & SKPH."}
          </AlertDescription>
        </Alert>
      )}

      {/* 4 Thẻ chỉ số gọn (tabular-nums) */}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Card>
          <CardContent className="p-3.5">
            <p className="text-xs font-medium text-muted-foreground">Đang mở</p>
            <p className="mt-1 text-2xl font-bold text-foreground tabular-nums">
              {summary?.total_open ?? 0}
            </p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-3.5">
            <p className="text-xs font-medium text-muted-foreground">Quá hạn xử lý</p>
            <p
              className={cn(
                "mt-1 text-2xl font-bold tabular-nums",
                (summary?.overdue_count ?? 0) > 0 ? "text-destructive" : "text-foreground",
              )}
            >
              {summary?.overdue_count ?? 0}
            </p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-3.5">
            <p className="text-xs font-medium text-muted-foreground">Chờ đánh giá hiệu quả</p>
            <p className="mt-1 text-2xl font-bold text-super tabular-nums">
              {summary?.waiting_verification ?? 0}
            </p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-3.5">
            <p className="text-xs font-medium text-muted-foreground">Đã đóng trong tháng</p>
            <p className="mt-1 text-2xl font-bold text-success tabular-nums">
              {summary?.closed_this_month ?? 0}
            </p>
          </CardContent>
        </Card>
      </div>

      {/* Thanh chuyển 2 chế độ Xem dàn đều 100% chiều ngang (50% / 50%) */}
      <div
        className="grid w-full grid-cols-2 gap-1 rounded-lg border border-border bg-card p-1"
        role="tablist"
        aria-label="Chế độ xem danh sách Sự cố và CAPA"
        onKeyDown={handleTabKeyDown}
      >
        <button
          ref={(el) => {
            tabRefs.current.table = el;
          }}
          id="tab-capa-table"
          type="button"
          role="tab"
          tabIndex={viewMode === "table" ? 0 : -1}
          aria-selected={viewMode === "table"}
          aria-controls="panel-capa-table"
          onClick={() => setViewMode("table")}
          className={cn(
            "inline-flex min-w-0 w-full items-center justify-center gap-1.5 overflow-hidden rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors sm:px-3 sm:text-sm",
            viewMode === "table"
              ? "bg-primary text-primary-foreground shadow-xs"
              : "text-muted-foreground hover:bg-muted hover:text-foreground",
          )}
        >
          <Table2 className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
          <span className="truncate">Bảng tổng hợp</span>
        </button>

        <button
          ref={(el) => {
            tabRefs.current.kanban = el;
          }}
          id="tab-capa-kanban"
          type="button"
          role="tab"
          tabIndex={viewMode === "kanban" ? 0 : -1}
          aria-selected={viewMode === "kanban"}
          aria-controls="panel-capa-kanban"
          onClick={() => setViewMode("kanban")}
          className={cn(
            "inline-flex min-w-0 w-full items-center justify-center gap-1.5 overflow-hidden rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors sm:px-3 sm:text-sm",
            viewMode === "kanban"
              ? "bg-primary text-primary-foreground shadow-xs"
              : "text-muted-foreground hover:bg-muted hover:text-foreground",
          )}
        >
          <Kanban className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
          <span className="truncate">Tiến độ xử lý</span>
        </button>
      </div>

      {/* Thanh tìm kiếm & lọc gọn */}
      <Card>
        <CardContent className="p-3">
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative min-w-[200px] flex-1 sm:max-w-xs">
              <Search
                className="pointer-events-none absolute left-2.5 top-2.5 size-4 text-muted-foreground"
                aria-hidden="true"
              />
              <Input
                value={searchText}
                onChange={(e) => setSearchText(e.target.value)}
                placeholder="Tìm mã SKPH, tiêu đề, mô tả…"
                className="h-9 pl-8 text-xs"
                aria-label="Tìm kiếm phiếu sự cố"
              />
            </div>

            <Select
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value)}
              className="h-9 w-auto min-w-[155px] text-xs"
              aria-label="Lọc theo trạng thái"
            >
              <option value="">Tất cả trạng thái</option>
              {CAPA_STATUS_ORDER.map((st: CapaStatus) => (
                <option key={st} value={st}>
                  {CAPA_STATUS_META[st].shortLabel}
                </option>
              ))}
            </Select>

            <Select
              value={riskFilter}
              onChange={(e) => setRiskFilter(e.target.value)}
              className="h-9 w-auto min-w-[140px] text-xs"
              aria-label="Lọc theo mức độ"
            >
              <option value="">Mọi mức độ</option>
              {(Object.keys(CAPA_RISK_META) as CapaRiskLevel[]).map((rk) => (
                <option key={rk} value={rk}>
                  {CAPA_RISK_META[rk].label}
                </option>
              ))}
            </Select>

            <Select
              value={sourceFilter}
              onChange={(e) => setSourceFilter(e.target.value)}
              className="h-9 w-auto min-w-[175px] text-xs"
              aria-label="Lọc theo nguồn phát sinh"
            >
              <option value="">Mọi nguồn phát sinh</option>
              {(Object.keys(CAPA_SOURCE_LABELS) as CapaSourceType[]).map((src) => (
                <option key={src} value={src}>
                  {CAPA_SOURCE_LABELS[src]}
                </option>
              ))}
            </Select>

            <label className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-md border border-input bg-card px-2.5 text-xs text-foreground focus-within:ring-2 focus-within:ring-ring">
              <input
                type="checkbox"
                checked={overdueOnly}
                onChange={(e) => handleToggleOverdueOnly(e.target.checked)}
                className="size-3.5 accent-primary"
              />
              <span>Chỉ quá hạn</span>
            </label>

            <div className="flex items-center gap-1.5 sm:ml-auto">
              {!isViewer && (
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-9 gap-1.5 px-3 text-xs font-medium"
                  disabled={listQuery.isLoading || listQuery.isError || exportingBm02}
                  onClick={() => void handleExportBm02()}
                  data-testid="capa-export-bm02-btn"
                >
                  {exportingBm02 ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <FileSpreadsheet className="size-3.5 text-primary" aria-hidden="true" />
                  )}
                  <span>{exportingBm02 ? "Đang xuất sổ…" : "Xuất Sổ BM.02"}</span>
                </Button>
              )}
              {canApprove && (
                <Button
                  type="button"
                  variant="outline"
                  size="icon"
                  className="h-9 w-9 shrink-0"
                  disabled={exportingBm02}
                  onClick={() => setDocxConfigOpen(true)}
                  aria-label="Cấu hình biểu mẫu Word"
                  title="Cấu hình Mã biểu mẫu, Phiên bản & Ngày hiệu lực"
                  data-testid="capa-docx-config-btn"
                >
                  <Settings2 className="size-4 text-muted-foreground" aria-hidden="true" />
                </Button>
              )}
            </div>
          </div>
          {exportError && (
            <Alert variant="destructive" className="mt-2.5">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>{exportError}</AlertDescription>
            </Alert>
          )}
        </CardContent>
      </Card>

      {/* Nội dung Tab */}
      {viewMode === "table" ? (
        <div id="panel-capa-table" role="tabpanel" aria-labelledby="tab-capa-table">
          <Card>
            <div
              className="overflow-x-auto rounded-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              tabIndex={0}
              role="region"
              aria-label="Bảng tổng hợp phiếu Sự cố, SKPH và CAPA"
            >
              <table className="w-full min-w-[880px] border-collapse text-[13px]">
                <thead>
                  <tr className="h-9 border-b border-border bg-muted/50 text-left text-xs font-semibold text-muted-foreground">
                    <th scope="col" className="px-3">Mã phiếu</th>
                    <th scope="col" className="px-3">Tiêu đề & Nguồn phát sinh</th>
                    <th scope="col" className="px-3">Mức độ</th>
                    <th scope="col" className="px-3">Trạng thái</th>
                    <th scope="col" className="px-3">Phụ trách</th>
                    <th scope="col" className="px-3 text-right">Hành động</th>
                    <th scope="col" className="px-3 text-right">Hạn xử lý</th>
                    {!isViewer && (
                      <th scope="col" className="px-3 text-right">Thao tác</th>
                    )}
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {listQuery.isLoading ? (
                    <tr>
                      <td
                        colSpan={isViewer ? 7 : 8}
                        className="py-10 text-center text-muted-foreground"
                      >
                        <Loader2 className="mr-2 inline size-4 animate-spin" aria-hidden="true" />
                        Đang tải danh sách phiếu Sự cố / SKPH…
                      </td>
                    </tr>
                  ) : items.length === 0 ? (
                    <tr>
                      <td
                        colSpan={isViewer ? 7 : 8}
                        className="py-10 text-center text-muted-foreground"
                      >
                        Chưa có phiếu Sự cố / SKPH nào phù hợp bộ lọc.
                      </td>
                    </tr>
                  ) : (
                    items.map((it) => {
                      const statusMeta = CAPA_STATUS_META[it.status];
                      const riskMeta = CAPA_RISK_META[it.risk_level];
                      return (
                        <tr
                          key={it.id}
                          onClick={() => setSelectedTicketId(it.id)}
                          onKeyDown={(event) => {
                            if (event.key === "Enter" || event.key === " ") {
                              event.preventDefault();
                              setSelectedTicketId(it.id);
                            }
                          }}
                          tabIndex={0}
                          role="button"
                          aria-label={`Mở phiếu ${it.ticket_code}: ${it.title}`}
                          className="h-10 cursor-pointer transition-colors hover:bg-muted/35 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
                        >
                          <td className="px-3 py-1.5 whitespace-nowrap">
                            <div className="inline-flex items-center gap-1 font-mono text-xs font-semibold text-primary tabular-nums">
                              {it.closed_at && (
                                <Lock className="size-3 text-super" aria-hidden="true" />
                              )}
                              <span>{it.ticket_code}</span>
                            </div>
                          </td>
                          <td className="px-3 py-1.5">
                            <button
                              type="button"
                              onClick={(e) => {
                                e.stopPropagation();
                                setSelectedTicketId(it.id);
                              }}
                              className="block max-w-[300px] truncate rounded-xs text-left font-medium text-foreground hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                            >
                              {it.title}
                            </button>
                            <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-muted-foreground">
                              <span>{CAPA_SOURCE_LABELS[it.source_type]}</span>
                              {it.equipment_code && <span>· {it.equipment_code}</span>}
                              {it.evidence_count > 0 && (
                                <span className="inline-flex items-center gap-0.5 tabular-nums">
                                  · <Paperclip className="size-3" aria-hidden="true" />
                                  {it.evidence_count}
                                </span>
                              )}
                            </div>
                          </td>
                          <td className="px-3 py-1.5 whitespace-nowrap">
                            <Badge variant={riskMeta.variant}>{riskMeta.label}</Badge>
                          </td>
                          <td className="px-3 py-1.5 whitespace-nowrap">
                            <Badge variant={statusMeta.variant}>{statusMeta.shortLabel}</Badge>
                          </td>
                          <td className="px-3 py-1.5 text-xs text-foreground whitespace-nowrap">
                            {it.assignee_name ?? (
                              <span className="text-muted-foreground">Chưa giao</span>
                            )}
                          </td>
                          <td className="px-3 py-1.5 text-right text-xs tabular-nums whitespace-nowrap">
                            {it.completed_actions_count}/{it.actions_count}
                          </td>
                          <td className="px-3 py-1.5 text-right text-xs tabular-nums whitespace-nowrap">
                            <span
                              className={cn(
                                it.is_overdue
                                  ? "font-semibold text-destructive"
                                  : "text-foreground",
                              )}
                            >
                              {formatDateVn(it.due_date)}
                            </span>
                          </td>
                          {!isViewer && (
                            <td
                              className="px-3 py-1.5 text-right whitespace-nowrap"
                              onClick={(e) => e.stopPropagation()}
                            >
                              <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                className="h-7 px-2 text-xs"
                                onClick={() => setSelectedTicketId(it.id)}
                              >
                                Xử lý
                              </Button>
                            </td>
                          )}
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          </Card>
        </div>
      ) : (
        <div id="panel-capa-kanban" role="tabpanel" aria-labelledby="tab-capa-kanban">
          <CapaKanbanBoard
            items={items}
            isLoading={listQuery.isLoading}
            onSelect={(it) => setSelectedTicketId(it.id)}
          />
        </div>
      )}

      {/* Drawers */}
      {!isViewer && (
        <QuickReportDrawer
          open={quickOpen}
          onClose={() => {
            setQuickOpen(false);
            clearActionParam();
          }}
          onCreated={(created) => {
            clearActionParam();
            setSelectedTicketId(created.id);
          }}
        />
      )}

      <CapaDetailDrawer
        ticketId={selectedTicketId}
        onClose={() => {
          setSelectedTicketId(null);
          clearIdParam();
        }}
        isViewer={isViewer}
        canApprove={canApprove}
        canReopen={canReopen}
        currentUserId={me?.user.id ?? ""}
      />

      {canApprove && (
        <CapaDocxConfigDialog
          open={docxConfigOpen}
          onClose={() => setDocxConfigOpen(false)}
          config={docxConfig}
          exporting={exportingBm02}
          exportDisabled={listQuery.isLoading || listQuery.isError}
          onSave={(next) => {
            const saved = saveCapaDocxConfig(me?.tenant.id, next);
            setDocxConfig(saved);
          }}
          onSaveAndExportBm02={(next) => {
            const saved = saveCapaDocxConfig(me?.tenant.id, next);
            setDocxConfig(saved);
            setDocxConfigOpen(false);
            void handleExportBm02(saved);
          }}
        />
      )}
    </div>
  );
}
