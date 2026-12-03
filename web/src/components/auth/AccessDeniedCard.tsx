import { Link } from "react-router-dom";
import { ArrowLeft, ShieldBan } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader } from "@/components/ui/card";

interface AccessDeniedCardProps {
  moduleCode: string;
  requiredPermission: string;
  reason?: string;
}

export function AccessDeniedCard({
  moduleCode,
  requiredPermission,
  reason = "Tài khoản hiện tại không có quyền truy cập phân hệ này (cưỡng chế phân quyền 2 lớp).",
}: AccessDeniedCardProps) {
  return (
    <div className="mx-auto max-w-xl py-8" data-testid="access-denied-card">
      <Card>
        <CardHeader>
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2.5">
              <div className="flex h-9 w-9 items-center justify-center rounded-md border border-destructive/25 bg-destructive/10 text-destructive">
                <ShieldBan className="size-5" aria-hidden="true" />
              </div>
              <div>
                <h1 className="text-base font-semibold leading-snug tracking-tight text-foreground">
                  403 — Không có quyền truy cập
                </h1>
                <CardDescription>Phân hệ {moduleCode}</CardDescription>
              </div>
            </div>
            <Badge variant="destructive">FORBIDDEN</Badge>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          <p className="text-sm text-foreground">{reason}</p>
          <div className="rounded-md border border-border bg-background px-3 py-2 text-xs text-muted-foreground">
            Yêu cầu quyền:{" "}
            <span className="font-mono font-semibold text-foreground">
              {requiredPermission}
            </span>
          </div>
          <Button asChild variant="outline" size="sm">
            <Link to="/dashboard">
              <ArrowLeft className="size-3.5" aria-hidden="true" />
              <span>Quay về Tổng quan</span>
            </Link>
          </Button>
        </CardContent>
      </Card>
    </div>
  );
}
