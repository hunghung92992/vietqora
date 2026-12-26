import * as React from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Loader2, ShieldCheck } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import { ApiError, apiClient } from "@/lib/api";
import { SITE_SETTINGS_QUERY_KEY, useSiteSettings } from "@/lib/use-site-settings";
import { cn } from "@/lib/utils";

export function SiteComplianceToggleCard() {
  const queryClient = useQueryClient();
  const { complianceFooterVisible, isLoading } = useSiteSettings();
  const [errorMessage, setErrorMessage] = React.useState<string | null>(null);

  const toggleMutation = useMutation({
    mutationFn: (nextVisible: boolean) =>
      apiClient.updateSuperSiteSettings({
        compliance_footer_visible: nextVisible,
      }),
    onSuccess: (saved) => {
      setErrorMessage(null);
      queryClient.setQueryData(SITE_SETTINGS_QUERY_KEY, saved);
      void queryClient.invalidateQueries({ queryKey: SITE_SETTINGS_QUERY_KEY });
    },
    onError: (err) => {
      setErrorMessage(
        err instanceof ApiError
          ? err.detail
          : "Không thể cập nhật hiển thị chân trang pháp lý.",
      );
    },
  });

  const handleToggle = () => {
    if (toggleMutation.isPending) return;
    toggleMutation.mutate(!complianceFooterVisible);
  };

  return (
    <Card data-testid="super-site-compliance-card">
      <CardContent className="flex flex-col gap-3 py-3.5 sm:flex-row sm:items-center sm:justify-between">
        <div className="flex items-start gap-2.5">
          <span
            className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border bg-muted/40 text-primary"
            aria-hidden="true"
          >
            <ShieldCheck className="size-4" />
          </span>
          <div className="min-w-0 space-y-0.5">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-sm font-semibold text-foreground">
                Chân trang pháp lý & Chứng chỉ hệ thống
              </span>
              <Badge variant={complianceFooterVisible ? "success" : "secondary"}>
                {complianceFooterVisible ? "Đang hiển thị" : "Đang ẩn"}
              </Badge>
            </div>
            <p className="text-xs text-muted-foreground">
              Bật hoặc tắt hiển thị khối bản quyền và các ô chứng chỉ (Bộ Công Thương, ATTT, chứng nhận khác) ở cuối toàn bộ trang Web.
            </p>
            {errorMessage ? (
              <p role="alert" className="text-xs font-medium text-destructive">
                {errorMessage}
              </p>
            ) : null}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-2.5 self-end sm:self-center">
          <span className="text-xs font-medium text-muted-foreground">
            {complianceFooterVisible ? "Đang bật" : "Đang tắt"}
          </span>
          <button
            type="button"
            role="switch"
            aria-checked={complianceFooterVisible}
            aria-label="Bật hoặc tắt hiển thị chân trang pháp lý và chứng chỉ"
            disabled={isLoading || toggleMutation.isPending}
            onClick={handleToggle}
            data-testid="super-toggle-compliance-footer"
            className={cn(
              "relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border-2 border-transparent transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 disabled:cursor-not-allowed disabled:opacity-60",
              complianceFooterVisible ? "bg-primary" : "bg-muted-foreground/30",
            )}
          >
            <span
              className={cn(
                "pointer-events-none flex h-5 w-5 items-center justify-center rounded-full bg-white shadow transition-transform",
                complianceFooterVisible ? "translate-x-5" : "translate-x-0",
              )}
            >
              {toggleMutation.isPending ? (
                <Loader2 className="size-3 animate-spin text-muted-foreground" aria-hidden="true" />
              ) : null}
            </span>
          </button>
        </div>
      </CardContent>
    </Card>
  );
}
