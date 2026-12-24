import { Ban, Eye, Pencil, RotateCcw, Shield } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import {
  ALL_PAGE_ITEMS,
  PAGE_PERMISSION_GROUPS,
  type PageKey,
} from "@/lib/page-permissions";
import type { PageAccessLevel } from "@/lib/types";
import { cn } from "@/lib/utils";

interface PagePermissionsMatrixProps {
  value: Record<string, PageAccessLevel>;
  onChange: (next: Record<string, PageAccessLevel>) => void;
  isViewer: boolean;
  isLabAdminRole: boolean;
  disabled?: boolean;
}

type CellChoice = "DEFAULT" | PageAccessLevel;

const CHOICE_META: {
  id: CellChoice;
  label: string;
  activeClass: string;
}[] = [
  {
    id: "DEFAULT",
    label: "Mặc định",
    activeClass: "border-slate-400 bg-slate-100 text-slate-900",
  },
  {
    id: "NONE",
    label: "Ẩn",
    activeClass: "border-rose-300 bg-rose-50 text-rose-800",
  },
  {
    id: "VIEW",
    label: "Xem",
    activeClass: "border-sky-300 bg-sky-50 text-sky-900",
  },
  {
    id: "EDIT",
    label: "Sửa",
    activeClass: "border-emerald-300 bg-emerald-50 text-emerald-900",
  },
];

export function PagePermissionsMatrix({
  value,
  onChange,
  isViewer,
  isLabAdminRole,
  disabled = false,
}: PagePermissionsMatrixProps) {
  const customCount = Object.keys(value).length;

  const setOne = (key: PageKey, choice: CellChoice) => {
    if (disabled || isLabAdminRole) return;
    if (isViewer && choice === "EDIT") return;
    const next = { ...value };
    if (choice === "DEFAULT") {
      delete next[key];
    } else {
      next[key] = choice;
    }
    onChange(next);
  };

  const applyPreset = (choice: CellChoice, keys?: PageKey[]) => {
    if (disabled || isLabAdminRole) return;
    if (isViewer && choice === "EDIT") return;
    if (choice === "DEFAULT" && !keys) {
      onChange({});
      return;
    }
    const next = { ...value };
    const targets = keys ?? ALL_PAGE_ITEMS.map((item) => item.key);
    for (const key of targets) {
      const meta = ALL_PAGE_ITEMS.find((item) => item.key === key);
      if (choice === "DEFAULT") {
        delete next[key];
      } else if (isViewer && meta?.blockViewerView && choice === "VIEW") {
        delete next[key];
      } else {
        next[key] = choice;
      }
    }
    onChange(next);
  };

  return (
    <section
      className="space-y-3 border-t border-border pt-4"
      aria-label="Phân quyền chi tiết theo từng trang con"
      data-testid="page-permissions-matrix"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Shield className="size-3.5 text-primary" aria-hidden="true" />
          <span className="text-xs font-semibold text-foreground">
            Phân quyền chi tiết từng trang con (20 trang)
          </span>
          {customCount > 0 ? (
            <Badge variant="secondary" className="font-mono text-[10px] tabular-nums">
              {customCount} tùy chỉnh
            </Badge>
          ) : null}
        </div>

        {!isLabAdminRole ? (
          <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
            <button
              type="button"
              disabled={disabled}
              onClick={() => applyPreset("DEFAULT")}
              className="inline-flex items-center gap-1 rounded border border-border bg-card px-2 py-0.5 text-muted-foreground hover:bg-secondary hover:text-foreground disabled:opacity-50"
            >
              <RotateCcw className="size-3" aria-hidden="true" />
              <span>Mặc định vai trò</span>
            </button>
            <button
              type="button"
              disabled={disabled}
              onClick={() => applyPreset("VIEW")}
              className="inline-flex items-center gap-1 rounded border border-sky-200 bg-sky-50/70 px-2 py-0.5 text-sky-900 hover:bg-sky-100 disabled:opacity-50"
            >
              <Eye className="size-3" aria-hidden="true" />
              <span>Tất cả: Xem</span>
            </button>
            {!isViewer ? (
              <button
                type="button"
                disabled={disabled}
                onClick={() => applyPreset("EDIT")}
                className="inline-flex items-center gap-1 rounded border border-emerald-200 bg-emerald-50/70 px-2 py-0.5 text-emerald-900 hover:bg-emerald-100 disabled:opacity-50"
              >
                <Pencil className="size-3" aria-hidden="true" />
                <span>Tất cả: Sửa</span>
              </button>
            ) : null}
            <button
              type="button"
              disabled={disabled}
              onClick={() => applyPreset("NONE")}
              className="inline-flex items-center gap-1 rounded border border-rose-200 bg-rose-50/70 px-2 py-0.5 text-rose-800 hover:bg-rose-100 disabled:opacity-50"
            >
              <Ban className="size-3" aria-hidden="true" />
              <span>Ẩn tất cả</span>
            </button>
          </div>
        ) : null}
      </div>

      {isLabAdminRole ? (
        <p className="rounded-md border border-border bg-background px-3 py-2 text-[11px] text-muted-foreground">
          Vai trò <strong>Quản trị Lab (LAB_ADMIN)</strong> luôn có toàn quyền trên tất cả trang con
          và không bị giới hạn bởi ma trận này.
        </p>
      ) : (
        <>
          <p className="text-[11px] leading-relaxed text-muted-foreground">
            Chọn <strong>Ẩn</strong> để ẩn trang khỏi menu và chặn API, <strong>Xem</strong> để khóa
            chỉ đọc, hoặc <strong>Sửa</strong> để cho phép thao tác. Trang để{" "}
            <strong>Mặc định</strong> giữ nguyên quyền theo vai trò RBAC.
            {isViewer
              ? " Vai trò VIEWER có thể giới hạn Ẩn/Xem từng trang (mức Sửa bị khóa)."
              : ""}
          </p>

          <div className="space-y-2.5">
            {PAGE_PERMISSION_GROUPS.map((group) => {
              const groupKeys = group.items.map((item) => item.key);
              return (
                <div
                  key={group.id}
                  className="overflow-hidden rounded-md border border-border bg-background/60"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-muted/40 px-2.5 py-1.5">
                    <span className="text-[11px] font-semibold text-foreground">
                      {group.label}
                    </span>
                    <div className="flex items-center gap-2 text-[10px]">
                      <button
                        type="button"
                        disabled={disabled}
                        onClick={() => applyPreset("NONE", groupKeys)}
                        className="text-rose-700 hover:underline disabled:opacity-50"
                      >
                        Ẩn nhóm
                      </button>
                      <button
                        type="button"
                        disabled={disabled}
                        onClick={() => applyPreset("VIEW", groupKeys)}
                        className="text-sky-700 hover:underline disabled:opacity-50"
                      >
                        Chỉ xem
                      </button>
                      {!isViewer ? (
                        <button
                          type="button"
                          disabled={disabled}
                          onClick={() => applyPreset("EDIT", groupKeys)}
                          className="text-emerald-700 hover:underline disabled:opacity-50"
                        >
                          Xem &amp; Sửa
                        </button>
                      ) : null}
                      <button
                        type="button"
                        disabled={disabled}
                        onClick={() => applyPreset("DEFAULT", groupKeys)}
                        className="text-muted-foreground hover:text-foreground hover:underline disabled:opacity-50"
                      >
                        Mặc định
                      </button>
                    </div>
                  </div>

                  <div className="divide-y divide-border/70">
                    {group.items.map((item) => {
                      const current: CellChoice = value[item.key] ?? "DEFAULT";
                      return (
                        <div
                          key={item.key}
                          data-testid={`page-perm-row-${item.key}`}
                          className="flex flex-wrap items-center justify-between gap-2 px-2.5 py-1.5"
                        >
                          <div className="min-w-0">
                            <span className="block truncate text-xs font-medium text-foreground">
                              {item.label}
                            </span>
                            <span className="block font-mono text-[10px] text-muted-foreground">
                              {item.route}
                            </span>
                          </div>
                          <div
                            role="group"
                            aria-label={`Quyền trang ${item.label}`}
                            className="inline-flex shrink-0 items-center gap-1"
                          >
                            {CHOICE_META.map((opt) => {
                              const optDisabled =
                                disabled ||
                                (isViewer && opt.id === "EDIT") ||
                                (isViewer && item.blockViewerView && opt.id === "VIEW");
                              const active = current === opt.id;
                              return (
                                <button
                                  key={opt.id}
                                  type="button"
                                  disabled={optDisabled}
                                  aria-pressed={active}
                                  data-testid={`page-perm-${item.key}-${opt.id}`}
                                  onClick={() => setOne(item.key, opt.id)}
                                  className={cn(
                                    "rounded border px-2 py-0.5 text-[11px] font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-35",
                                    active
                                      ? opt.activeClass
                                      : "border-border bg-card text-muted-foreground hover:bg-secondary/70 hover:text-foreground",
                                  )}
                                >
                                  {opt.label}
                                </button>
                              );
                            })}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>
        </>
      )}
    </section>
  );
}
