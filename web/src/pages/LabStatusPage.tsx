import * as React from "react";
import { Link, useSearchParams } from "react-router-dom";
import {
  AlertCircle,
  ArrowLeft,
  Building2,
  CheckCircle2,
  Clock,
  Loader2,
  Search,
  ShieldAlert,
  XCircle,
} from "lucide-react";

import { VietqoraLogo } from "@/components/brand/VietqoraLogo";
import { SiteComplianceFooter } from "@/components/layout/SiteComplianceFooter";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ApiError, apiClient, readLabStatusHint } from "@/lib/api";
import {
  LAB_STATUS_META,
  type LabStatus,
  type LabStatusSummary,
} from "@/lib/types";

function renderStatusIcon(status: LabStatus) {
  switch (status) {
    case "ACTIVE":
      return <CheckCircle2 className="size-5 text-success" aria-hidden="true" />;
    case "PENDING":
    case "APPROVED":
      return <Clock className="size-5 text-warning" aria-hidden="true" />;
    case "REJECTED":
      return <XCircle className="size-5 text-destructive" aria-hidden="true" />;
    case "SUSPENDED":
      return <ShieldAlert className="size-5 text-destructive" aria-hidden="true" />;
  }
}

export function LabStatusPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const initialCode = searchParams.get("code") ?? readLabStatusHint()?.code ?? "";

  const [codeInput, setCodeInput] = React.useState(initialCode);
  const [loading, setLoading] = React.useState(false);
  const [errorMessage, setErrorMessage] = React.useState<string | null>(null);
  const [summary, setSummary] = React.useState<LabStatusSummary | null>(() => {
    const hint = readLabStatusHint();
    const urlCode = searchParams.get("code")?.trim().toUpperCase();
    if (
      hint?.code &&
      hint.name &&
      hint.status &&
      hint.lab_code &&
      (!urlCode || hint.code.toUpperCase() === urlCode)
    ) {
      return {
        code: hint.code,
        name: hint.name,
        status: hint.status as LabStatus,
        lab_code: hint.lab_code,
        rejection_reason: hint.rejection_reason,
      };
    }
    return null;
  });

  const lookup = React.useCallback(async (targetCode: string) => {
    const normalized = targetCode.trim().toUpperCase();
    if (!normalized) return;
    setLoading(true);
    setErrorMessage(null);
    try {
      const data = await apiClient.getLabStatus(normalized);
      setSummary(data);
    } catch (err) {
      setSummary(null);
      setErrorMessage(
        err instanceof ApiError
          ? err.detail
          : "Không thể tra cứu trạng thái phòng xét nghiệm.",
      );
    } finally {
      setLoading(false);
    }
  }, []);

  React.useEffect(() => {
    const qCode = searchParams.get("code");
    if (qCode && qCode.trim().length > 0) {
      setCodeInput(qCode.trim().toUpperCase());
      void lookup(qCode);
    }
  }, [searchParams, lookup]);

  const handleSubmit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const clean = codeInput.trim().toUpperCase();
    if (!clean) return;
    if (searchParams.get("code")?.toUpperCase() === clean) {
      void lookup(clean);
    } else {
      setSearchParams({ code: clean });
    }
  };

  const statusMeta = summary ? LAB_STATUS_META[summary.status] : null;

  return (
    <div className="flex min-h-dvh flex-col bg-background">
      <main className="flex flex-1 flex-col items-center justify-center p-4 lg:p-8">
      <div className="w-full max-w-lg space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="space-y-1">
            <Link to="/login" className="inline-block focus-visible:rounded">
              <VietqoraLogo size="sm" />
            </Link>
            <h1 className="text-xs font-medium text-muted-foreground">
              Tra cứu trạng thái phê duyệt Lab
            </h1>
          </div>
          <Button asChild variant="outline" size="sm">
            <Link to="/login">
              <ArrowLeft className="size-3.5" aria-hidden="true" />
              <span>Đăng nhập</span>
            </Link>
          </Button>
        </div>

        <Card>
          <CardHeader className="border-b border-border bg-background/60">
            <CardTitle className="text-base">
              Kiểm tra trạng thái Phòng Xét nghiệm
            </CardTitle>
            <CardDescription>
              Nhập mã Lab đã đăng ký để xem tình trạng phê duyệt hiện tại (chỉ
              hiển thị thông tin tối giản, không lộ dữ liệu nội bộ).
            </CardDescription>
          </CardHeader>

          <CardContent className="space-y-4 pt-4">
            <div className="sr-only" role="status" aria-live="polite">
              {loading ? "Đang tra cứu trạng thái phòng xét nghiệm…" : ""}
            </div>
            <form
              onSubmit={handleSubmit}
              className="flex items-end gap-2"
              aria-busy={loading}
            >
              <div className="flex-1 space-y-1.5">
                <Label htmlFor="status-lab-code">Mã phòng xét nghiệm</Label>
                <Input
                  id="status-lab-code"
                  placeholder="Ví dụ: LAB-A"
                  value={codeInput}
                  onChange={(e) => setCodeInput(e.target.value.toUpperCase())}
                  className="font-mono uppercase"
                />
              </div>
              <Button type="submit" disabled={loading || !codeInput.trim()}>
                {loading ? (
                  <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                ) : (
                  <Search className="size-4" aria-hidden="true" />
                )}
                <span>Tra cứu</span>
              </Button>
            </form>

            {errorMessage ? (
              <Alert variant="destructive" aria-live="assertive">
                <AlertCircle aria-hidden="true" />
                <AlertTitle>Không tìm thấy hồ sơ</AlertTitle>
                <AlertDescription>{errorMessage}</AlertDescription>
              </Alert>
            ) : null}

            {summary && statusMeta ? (
              <div
                className="space-y-3 rounded-md border border-border bg-background p-4"
                data-testid="lab-status-result"
              >
                <div className="flex flex-wrap items-start justify-between gap-2.5">
                  <div className="flex min-w-0 flex-1 items-start gap-2.5">
                    {renderStatusIcon(summary.status)}
                    <div className="min-w-0">
                      <div className="truncate text-sm font-semibold text-foreground">
                        {summary.name}
                      </div>
                      <div className="font-mono text-xs text-muted-foreground">
                        Mã Lab: {summary.code}
                      </div>
                    </div>
                  </div>
                  <Badge variant={statusMeta.variant}>
                    {summary.lab_code} · {statusMeta.label}
                  </Badge>
                </div>

                <p className="text-xs leading-relaxed text-muted-foreground">
                  {statusMeta.description}
                </p>

                {summary.rejection_reason ? (
                  <Alert variant="destructive">
                    <AlertCircle aria-hidden="true" />
                    <AlertTitle>Lý do từ chối / Tạm ngưng</AlertTitle>
                    <AlertDescription>{summary.rejection_reason}</AlertDescription>
                  </Alert>
                ) : null}
              </div>
            ) : null}
          </CardContent>

          <CardFooter className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-3 text-xs">
            <Link
              to="/register-lab"
              className="inline-flex items-center gap-1 font-medium text-primary hover:underline"
            >
              <Building2 className="size-3.5" aria-hidden="true" />
              <span>Đăng ký Lab mới</span>
            </Link>
            <Link
              to="/login"
              className="font-medium text-muted-foreground hover:text-foreground hover:underline"
            >
              Đăng nhập hệ thống
            </Link>
          </CardFooter>
        </Card>
      </div>
      </main>
      <SiteComplianceFooter />
    </div>
  );
}
