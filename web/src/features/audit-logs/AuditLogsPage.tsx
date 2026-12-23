import * as React from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import {
  AlertCircle,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Copy,
  Eye,
  Loader2,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
} from "lucide-react";

import { JsonDiffViewer } from "@/features/audit-logs/JsonDiffViewer";
import { AccessDeniedCard } from "@/components/auth/AccessDeniedCard";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import { canAccessAuditLogs } from "@/lib/navigation";
import type { AuditLogRecord, VerifyAuditChainResponse } from "@/lib/types";

function formatTimestamp(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("vi-VN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

function toIsoStartOfDay(dateStr: string): string | undefined {
  if (!dateStr) return undefined;
  const d = new Date(`${dateStr}T00:00:00`);
  return Number.isNaN(d.getTime()) ? undefined : d.toISOString();
}

function toIsoEndOfDay(dateStr: string): string | undefined {
  if (!dateStr) return undefined;
  const d = new Date(`${dateStr}T23:59:59.999`);
  return Number.isNaN(d.getTime()) ? undefined : d.toISOString();
}

export function AuditLogsPage() {
  const { me } = useAuth();
  const allowed = canAccessAuditLogs(me);

  // Filter form inputs
  const [moduleCode, setModuleCode] = React.useState("");
  const [actionFilter, setActionFilter] = React.useState("");
  const [highRiskFilter, setHighRiskFilter] = React.useState<
    "all" | "true" | "false"
  >("all");
  const [fromDate, setFromDate] = React.useState("");
  const [toDate, setToDate] = React.useState("");
  const [page, setPage] = React.useState(1);
  const perPage = 25;

  // Applied filter snapshot
  const [applied, setApplied] = React.useState({
    moduleCode: "",
    action: "",
    highRisk: "all" as "all" | "true" | "false",
    fromDate: "",
    toDate: "",
  });

  const [selectedRecord, setSelectedRecord] =
    React.useState<AuditLogRecord | null>(null);
  const [verifyResult, setVerifyResult] =
    React.useState<VerifyAuditChainResponse | null>(null);
  const [verifyError, setVerifyError] = React.useState<string | null>(null);
  const [copiedHash, setCopiedHash] = React.useState<string | null>(null);

  const logsQuery = useQuery({
    queryKey: ["audit-logs", me?.tenant.id, applied, page],
    queryFn: () =>
      apiClient.listAuditLogs({
        module_code: applied.moduleCode || undefined,
        action: applied.action || undefined,
        is_high_risk:
          applied.highRisk === "all"
            ? undefined
            : applied.highRisk === "true",
        from: toIsoStartOfDay(applied.fromDate),
        to: toIsoEndOfDay(applied.toDate),
        page,
        per_page: perPage,
      }),
    enabled: allowed,
  });

  const verifyMutation = useMutation({
    mutationFn: () => apiClient.verifyAuditChain(),
    onSuccess: (res) => {
      setVerifyError(null);
      setVerifyResult(res);
    },
    onError: (err) => {
      setVerifyResult(null);
      setVerifyError(
        err instanceof ApiError
          ? err.detail
          : "Không thể xác minh chuỗi băm kiểm toán.",
      );
    },
  });

  if (!allowed) {
    return (
      <AccessDeniedCard
        moduleCode="MOD-018 (/audit-logs)"
        requiredPermission="SUPER_ADMIN, LAB_ADMIN hoặc cờ VIEW_EXPORT_AUDIT_LOGS"
        reason="Tài khoản chỉ đọc (VIEWER) hoặc nhân sự không sở hữu cờ VIEW_EXPORT_AUDIT_LOGS bị chặn truy cập Nhật ký Kiểm toán."
      />
    );
  }

  const handleApplyFilters = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setPage(1);
    setApplied({
      moduleCode: moduleCode.trim().toUpperCase(),
      action: actionFilter.trim().toUpperCase(),
      highRisk: highRiskFilter,
      fromDate,
      toDate,
    });
  };

  const handleResetFilters = () => {
    setModuleCode("");
    setActionFilter("");
    setHighRiskFilter("all");
    setFromDate("");
    setToDate("");
    setPage(1);
    setApplied({
      moduleCode: "",
      action: "",
      highRisk: "all",
      fromDate: "",
      toDate: "",
    });
  };

  const handleCopyHash = async (label: string, val: string) => {
    try {
      await navigator.clipboard.writeText(val);
      setCopiedHash(label);
      window.setTimeout(() => setCopiedHash(null), 1500);
    } catch {
      // Ignore clipboard permission failure
    }
  };

  const items = logsQuery.data?.items ?? [];
  const total = logsQuery.data?.total ?? 0;
  const totalPages = Math.max(1, Math.ceil(total / perPage));

  return (
    <div className="space-y-4">
      {/* Header + Verify Hash Chain CTA */}
      <div className="flex flex-col gap-3 border-b border-border pb-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="text-lg font-bold tracking-tight text-foreground">
              Nhật ký Kiểm toán Bất biến
            </h1>
            <Badge variant="outline" className="font-mono text-[10px]">
              MOD-018
            </Badge>
            <Badge variant="super">APPEND-ONLY · SHA-256</Badge>
          </div>
          <p className="mt-1 text-xs text-muted-foreground">
            Bảo vệ 3 lớp bằng PostgreSQL RULE cấm UPDATE/DELETE và chuỗi băm mật
            mã SHA-256 cho Lab{" "}
            <strong className="font-mono text-foreground">
              {me?.tenant.code}
            </strong>
            .
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => void logsQuery.refetch()}
            disabled={logsQuery.isFetching}
          >
            <RefreshCw
              className={logsQuery.isFetching ? "size-3.5 animate-spin" : "size-3.5"}
              aria-hidden="true"
            />
            <span>Làm mới</span>
          </Button>
          <Button
            type="button"
            variant="default"
            size="sm"
            onClick={() => verifyMutation.mutate()}
            disabled={verifyMutation.isPending}
            data-testid="verify-chain-button"
          >
            {verifyMutation.isPending ? (
              <>
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                <span>Đang kiểm tra chuỗi băm…</span>
              </>
            ) : (
              <>
                <ShieldCheck className="size-3.5" aria-hidden="true" />
                <span>Kiểm tra lại chuỗi băm</span>
              </>
            )}
          </Button>
        </div>
      </div>

      {/* Live Hash Chain Verification Result */}
      {verifyResult ? (
        <Alert
          variant={verifyResult.valid ? "success" : "destructive"}
          aria-live="polite"
          data-testid="verify-chain-result"
        >
          {verifyResult.valid ? (
            <CheckCircle2 aria-hidden="true" />
          ) : (
            <ShieldAlert aria-hidden="true" />
          )}
          <AlertTitle className="flex flex-wrap items-center gap-2">
            <span>
              Kết quả xác minh chuỗi băm SHA-256:{" "}
              <strong className="font-mono">{verifyResult.status}</strong>
            </span>
            <Badge variant={verifyResult.valid ? "success" : "destructive"}>
              {verifyResult.status}
            </Badge>
          </AlertTitle>
          <AlertDescription>
            {verifyResult.valid ? (
              <>
                Toàn bộ{" "}
                <strong className="font-mono tabular-nums">
                  {verifyResult.checked_count}
                </strong>{" "}
                bản ghi kiểm toán khớp 100% từ Genesis Hash (kiểm tra lúc{" "}
                <span className="font-mono tabular-nums">
                  {formatTimestamp(verifyResult.verified_at)}
                </span>
                ).
              </>
            ) : (
              <>
                Phát hiện đứt chuỗi tại bản ghi{" "}
                <strong className="font-mono tabular-nums">
                  #{verifyResult.broken_at_id ?? "?"}
                </strong>
                : {verifyResult.reason ?? "Hash không khớp."}
              </>
            )}
          </AlertDescription>
        </Alert>
      ) : null}

      <div className="sr-only" role="status" aria-live="polite">
        {verifyMutation.isPending ? "Đang kiểm tra toàn vẹn chuỗi băm…" : ""}
      </div>

      {verifyError ? (
        <Alert variant="destructive" aria-live="assertive">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>Lỗi kiểm tra chuỗi băm</AlertTitle>
          <AlertDescription>{verifyError}</AlertDescription>
        </Alert>
      ) : null}

      {/* Filter Bar */}
      <Card>
        <CardContent className="pt-4">
          <form
            onSubmit={handleApplyFilters}
            className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-6"
          >
            <div className="space-y-1">
              <Label htmlFor="audit-module" className="text-xs">
                Phân hệ (module_code)
              </Label>
              <Select
                id="audit-module"
                value={moduleCode}
                onChange={(e) => setModuleCode(e.target.value)}
              >
                <option value="">Tất cả phân hệ</option>
                <option value="AUTH">AUTH</option>
                <option value="MOD-017">MOD-017 (Quản trị)</option>
                <option value="MOD-018">MOD-018 (Kiểm toán)</option>
                <option value="MOD-003">MOD-003 (IQC)</option>
                <option value="MOD-014">MOD-014 (Thiết bị/Kho)</option>
                <option value="MOD-002">MOD-002 (XNGTSD)</option>
                <option value="MOD-004">MOD-004 (2429-BYT)</option>
              </Select>
            </div>

            <div className="space-y-1">
              <Label htmlFor="audit-action" className="text-xs">
                Hành động (action)
              </Label>
              <Input
                id="audit-action"
                placeholder="VD: USER_UPDATE, LAB_SETTINGS_UPDATE"
                value={actionFilter}
                onChange={(e) => setActionFilter(e.target.value.toUpperCase())}
                className="font-mono text-xs uppercase"
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor="audit-risk" className="text-xs">
                Mức độ rủi ro
              </Label>
              <Select
                id="audit-risk"
                value={highRiskFilter}
                onChange={(e) =>
                  setHighRiskFilter(
                    e.target.value as "all" | "true" | "false",
                  )
                }
              >
                <option value="all">Tất cả mức độ</option>
                <option value="true">Chỉ hành động rủi ro cao</option>
                <option value="false">Hành động thường</option>
              </Select>
            </div>

            <div className="space-y-1">
              <Label htmlFor="audit-from" className="text-xs">
                Từ ngày
              </Label>
              <Input
                id="audit-from"
                type="date"
                value={fromDate}
                onChange={(e) => setFromDate(e.target.value)}
                className="tabular-nums"
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor="audit-to" className="text-xs">
                Đến ngày
              </Label>
              <Input
                id="audit-to"
                type="date"
                value={toDate}
                onChange={(e) => setToDate(e.target.value)}
                className="tabular-nums"
              />
            </div>

            <div className="flex items-end gap-1.5">
              <Button type="submit" size="sm" className="h-9 flex-1">
                Lọc
              </Button>
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-9"
                onClick={handleResetFilters}
              >
                Đặt lại
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>

      {logsQuery.isError ? (
        <Alert variant="destructive">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>Không tải được Nhật ký Kiểm toán</AlertTitle>
          <AlertDescription>
            {logsQuery.error instanceof ApiError
              ? logsQuery.error.detail
              : "Lỗi kết nối máy chủ."}
          </AlertDescription>
        </Alert>
      ) : null}

      {/* Audit Logs Table */}
      <div
        className="clinical-table-wrap"
        role="region"
        tabIndex={0}
        aria-label="Bảng Nhật ký Kiểm toán"
        aria-busy={logsQuery.isFetching}
      >
        <table className="clinical-table">
          <caption className="sr-only">Nhật ký kiểm toán bất biến của phòng xét nghiệm</caption>
          <thead>
            <tr>
              <th scope="col" className="num-col w-20">ID</th>
              <th scope="col">Thời gian</th>
              <th scope="col">Phân hệ</th>
              <th scope="col">Hành động</th>
              <th scope="col">Tác nhân</th>
              <th scope="col">Hash (SHA-256)</th>
              <th scope="col" className="num-col">Chi tiết</th>
            </tr>
          </thead>
          <tbody>
            {logsQuery.isPending ? (
              <tr>
                <td
                  colSpan={7}
                  className="py-8 text-center text-xs text-muted-foreground"
                >
                  Đang tải nhật ký kiểm toán…
                </td>
              </tr>
            ) : items.length === 0 ? (
              <tr>
                <td colSpan={7} className="py-8 text-center text-xs text-muted-foreground">
                  {applied.moduleCode ||
                  applied.action ||
                  applied.highRisk !== "all" ||
                  applied.fromDate ||
                  applied.toDate
                    ? "Không có bản ghi phù hợp bộ lọc. Hãy đặt lại bộ lọc để xem toàn bộ nhật ký."
                    : "Chưa có bản ghi kiểm toán nào."}
                </td>
              </tr>
            ) : (
              items.map((record) => (
                <tr
                  key={record.id}
                  onClick={() => setSelectedRecord(record)}
                  className="cursor-pointer"
                  data-testid={`audit-row-${record.id}`}
                >
                  <td className="num-col font-mono text-xs text-muted-foreground">
                    #{record.id}
                  </td>
                  <td className="whitespace-nowrap font-mono text-xs tabular-nums text-foreground">
                    {formatTimestamp(record.created_at)}
                  </td>
                  <td>
                    <Badge variant="outline" className="font-mono text-[10px]">
                      {record.module_code}
                    </Badge>
                  </td>
                  <td>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="font-mono text-xs font-semibold text-foreground">
                        {record.action}
                      </span>
                      {record.is_high_risk ? (
                        <Badge variant="destructive">Rủi ro cao</Badge>
                      ) : null}
                      {record.actor_is_super ? (
                        <Badge variant="super">SUPER</Badge>
                      ) : null}
                    </div>
                  </td>
                  <td className="font-mono text-[11px] text-muted-foreground">
                    {record.actor_id.slice(0, 8)}…
                    {record.ip_addr ? ` · ${record.ip_addr}` : ""}
                  </td>
                  <td className="font-mono text-[11px] text-muted-foreground">
                    {record.current_hash.slice(0, 14)}…
                  </td>
                  <td className="num-col">
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={(e) => {
                        e.stopPropagation();
                        setSelectedRecord(record);
                      }}
                      data-testid={`audit-diff-btn-${record.id}`}
                    >
                      <Eye className="size-3.5" aria-hidden="true" />
                      <span>JSON Diff</span>
                    </Button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>

      {/* Pagination footer */}
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
        <div>
          Tổng cộng{" "}
          <strong className="font-mono tabular-nums text-foreground">
            {total}
          </strong>{" "}
          bản ghi kiểm toán (Trang{" "}
          <span className="font-mono tabular-nums text-foreground">
            {page} / {totalPages}
          </span>
          )
        </div>
        <div className="flex items-center gap-1.5">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={page <= 1}
            onClick={() => setPage((p) => Math.max(1, p - 1))}
          >
            <ChevronLeft className="size-3.5" aria-hidden="true" />
            <span>Trước</span>
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={page >= totalPages}
            onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
          >
            <span>Sau</span>
            <ChevronRight className="size-3.5" aria-hidden="true" />
          </Button>
        </div>
      </div>

      {/* RightDrawer 720px: Chi tiết bản ghi kiểm toán + JSON Diff + Hash Chain */}
      <RightDrawer
        open={Boolean(selectedRecord)}
        onClose={() => setSelectedRecord(null)}
        size="lg"
        title={
          selectedRecord
            ? `Chi tiết Kiểm toán #${selectedRecord.id} — ${selectedRecord.action}`
            : "Chi tiết Kiểm toán"
        }
        description={
          selectedRecord
            ? `${selectedRecord.module_code} · ${formatTimestamp(selectedRecord.created_at)}`
            : undefined
        }
        badge={
          selectedRecord ? (
            <div className="flex items-center gap-1.5">
              {selectedRecord.is_high_risk ? (
                <Badge variant="destructive">Rủi ro cao</Badge>
              ) : null}
              {selectedRecord.actor_is_super ? (
                <Badge variant="super">actor_is_super</Badge>
              ) : null}
            </div>
          ) : null
        }
        footer={
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setSelectedRecord(null)}
          >
            Đóng
          </Button>
        }
      >
        {selectedRecord ? (
          <div className="space-y-4">
            {/* Metadata grid */}
            <dl className="grid grid-cols-1 gap-2.5 rounded-md border border-border bg-background p-3.5 text-xs sm:grid-cols-2">
              <div>
                <dt className="text-muted-foreground">Actor UUID</dt>
                <dd className="mt-0.5 font-mono text-foreground">
                  {selectedRecord.actor_id}
                </dd>
              </div>
              <div>
                <dt className="text-muted-foreground">Địa chỉ IP</dt>
                <dd className="mt-0.5 font-mono text-foreground">
                  {selectedRecord.ip_addr ?? "Không ghi nhận"}
                </dd>
              </div>
              {selectedRecord.reason ? (
                <div className="sm:col-span-2">
                  <dt className="text-muted-foreground">Lý do / Ghi chú</dt>
                  <dd className="mt-0.5 font-medium text-foreground">
                    {selectedRecord.reason}
                  </dd>
                </div>
              ) : null}
            </dl>

            {/* Hash chain links */}
            <div className="space-y-2 rounded-md border border-border bg-background p-3.5 text-xs">
              <div className="font-semibold text-foreground">
                Liên kết Chuỗi băm Mật mã (SHA-256 Hash Chain)
              </div>
              <div className="space-y-1.5">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-muted-foreground">prev_hash:</span>
                  <button
                    type="button"
                    onClick={() =>
                      void handleCopyHash("prev", selectedRecord.prev_hash)
                    }
                    className="inline-flex items-center gap-1 text-[11px] font-medium text-primary hover:underline"
                  >
                    <Copy className="size-3" aria-hidden="true" />
                    <span>
                      {copiedHash === "prev" ? "Đã sao chép" : "Sao chép"}
                    </span>
                  </button>
                </div>
                <div className="break-all rounded border border-border bg-card px-2.5 py-1.5 font-mono text-[11px] text-muted-foreground">
                  {selectedRecord.prev_hash}
                </div>
              </div>

              <div className="space-y-1.5">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-muted-foreground">current_hash:</span>
                  <button
                    type="button"
                    onClick={() =>
                      void handleCopyHash("curr", selectedRecord.current_hash)
                    }
                    className="inline-flex items-center gap-1 text-[11px] font-medium text-primary hover:underline"
                  >
                    <Copy className="size-3" aria-hidden="true" />
                    <span>
                      {copiedHash === "curr" ? "Đã sao chép" : "Sao chép"}
                    </span>
                  </button>
                </div>
                <div className="break-all rounded border border-super/30 bg-super/5 px-2.5 py-1.5 font-mono text-[11px] font-medium text-super">
                  {selectedRecord.current_hash}
                </div>
              </div>
            </div>

            {/* XSS-safe JSON Diff Viewer */}
            <JsonDiffViewer
              key={selectedRecord.id}
              beforeJson={selectedRecord.before_json}
              afterJson={selectedRecord.after_json}
            />
          </div>
        ) : null}
      </RightDrawer>
    </div>
  );
}
