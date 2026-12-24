import * as React from "react";
import { Eye } from "lucide-react";

import { AccessDeniedCard } from "@/components/auth/AccessDeniedCard";
import { useAuth } from "@/contexts/auth-context";
import {
  canViewPage,
  getPageItemMeta,
  isPageForcedReadOnly,
  type PageKey,
} from "@/lib/page-permissions";

interface PagePermissionGuardProps {
  pageKey: PageKey;
  children: React.ReactNode;
}

export function PagePermissionGuard({ pageKey, children }: PagePermissionGuardProps) {
  const { me } = useAuth();
  const meta = getPageItemMeta(pageKey);

  if (me && !canViewPage(me, pageKey)) {
    return (
      <AccessDeniedCard
        moduleCode={`${meta?.moduleCode ?? pageKey} (${meta?.route ?? ""})`}
        requiredPermission={`Quyền truy cập trang ${meta?.label ?? pageKey}`}
        reason={`Quản trị Lab đã ẩn quyền truy cập trang “${meta?.label ?? pageKey}” đối với tài khoản này.`}
      />
    );
  }

  const readOnly = isPageForcedReadOnly(me, pageKey);

  return (
    <>
      {readOnly ? (
        <div
          role="status"
          aria-live="polite"
          data-testid="page-readonly-banner"
          className="mb-3 flex items-center gap-2 rounded-lg border border-sky-200 bg-sky-50/80 px-3 py-2 text-xs text-sky-900"
        >
          <Eye className="size-3.5 shrink-0 text-sky-700" aria-hidden="true" />
          <span>
            <strong>Chế độ Chỉ xem:</strong> Quản trị Lab đã giới hạn trang này ở mức Chỉ xem; các
            thao tác thêm, sửa hoặc xóa được khóa tự động.
          </span>
        </div>
      ) : null}
      {children}
    </>
  );
}
