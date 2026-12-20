import { RefreshCw } from "lucide-react";
import { useQuery } from "@tanstack/react-query";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiRequest } from "@/lib/api";
import { DashboardCards } from "@/features/dashboard/DashboardCards";
import type { DashboardSummary } from "@/features/dashboard/types";

function errorText(error: unknown): string {
  return error instanceof ApiError ? error.detail : error instanceof Error ? error.message : "Không thể tải tổng quan.";
}

function organizationName(me: NonNullable<ReturnType<typeof useAuth>["me"]>): string {
  return me.tenant.organization_name?.trim() || me.tenant.name;
}

export function DashboardPage() {
  const { me } = useAuth();
  const tenantId = me?.tenant.id ?? "";
  const summary = useQuery({
    queryKey: ["dashboard", "summary", tenantId],
    queryFn: () => apiRequest<DashboardSummary>("/dashboard/summary"),
    enabled: Boolean(me && tenantId),
  });

  if (!me) return null;
  if (!me.tenant.enabled_modules.includes("MOD-001")) {
    return <Alert variant="destructive"><AlertDescription>Trang tổng quan chưa được bật cho phòng xét nghiệm này.</AlertDescription></Alert>;
  }
  if (summary.isPending) {
    return <Card><CardContent className="flex min-h-48 items-center justify-center text-sm text-muted-foreground" role="status" aria-live="polite">Đang tải tổng quan vận hành…</CardContent></Card>;
  }
  if (summary.isError || !summary.data) {
    return <Alert variant="destructive"><AlertDescription className="flex flex-wrap items-center justify-between gap-3"><span>{errorText(summary.error)}</span><Button type="button" variant="outline" size="sm" onClick={() => void summary.refetch()}><RefreshCw className="mr-1.5 size-3.5" aria-hidden="true" />Thử lại</Button></AlertDescription></Alert>;
  }

  return <div className="space-y-4"><div className="flex justify-end"><Button type="button" size="sm" variant="outline" onClick={() => void summary.refetch()} disabled={summary.isFetching}><RefreshCw className={`mr-1.5 size-3.5 ${summary.isFetching ? "animate-spin" : ""}`} aria-hidden="true" />{summary.isFetching ? "Đang cập nhật…" : "Làm mới"}</Button></div><DashboardCards summary={summary.data} roleGroup={summary.data.role_group} organization={organizationName(me)} /></div>;
}
