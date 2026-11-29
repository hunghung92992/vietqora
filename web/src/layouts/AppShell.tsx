import * as React from "react";
import { NavLink, Outlet, useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  Award,
  FlaskConical,
  LayoutDashboard,
  LogIn,
  LogOut,
  Menu,
  Package,
  RefreshCw,
  ShieldCheck,
  UserCircle2,
  X,
} from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import { cn } from "@/lib/utils";

interface NavItem {
  to: string;
  label: string;
  moduleCode: string;
  icon: React.ComponentType<{ className?: string }>;
  end?: boolean;
}

const CORE_NAV_ITEMS: NavItem[] = [
  {
    to: "/",
    label: "Tổng quan",
    moduleCode: "MOD-001",
    icon: LayoutDashboard,
    end: true,
  },
  {
    to: "/iqc",
    label: "Nội kiểm IQC",
    moduleCode: "MOD-003",
    icon: Activity,
  },
  {
    to: "/mv",
    label: "Thẩm định MV",
    moduleCode: "MOD-002",
    icon: FlaskConical,
  },
  {
    to: "/eqa",
    label: "Ngoại kiểm EQA",
    moduleCode: "MOD-011",
    icon: Award,
  },
  {
    to: "/inventory",
    label: "Thiết bị / Kho",
    moduleCode: "MOD-014",
    icon: Package,
  },
  {
    to: "/iam",
    label: "Quản trị IAM",
    moduleCode: "MOD-017",
    icon: ShieldCheck,
  },
];

export function AppShell() {
  const { user, session, signOut } = useAuth();
  const navigate = useNavigate();
  const [mobileMenuOpen, setMobileMenuOpen] = React.useState(false);

  const healthQuery = useQuery({
    queryKey: ["rust-api-health"],
    queryFn: () => apiClient.getHealth(),
    refetchInterval: 30_000,
    retry: 0,
  });

  const meQuery = useQuery({
    queryKey: ["api-me", session?.access_token ?? "anon"],
    queryFn: () => apiClient.getMe(),
    enabled: Boolean(session?.access_token),
    retry: 0,
  });

  React.useEffect(() => {
    if (!mobileMenuOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setMobileMenuOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mobileMenuOpen]);

  const handleSignOut = async () => {
    await signOut();
    navigate("/login");
  };

  const apiConnected = healthQuery.isSuccess && healthQuery.data.status === "ok";
  const meData = meQuery.data;
  const meError = meQuery.error instanceof ApiError ? meQuery.error : null;

  const displayName =
    meData?.full_name ||
    meData?.email ||
    (typeof user?.user_metadata?.full_name === "string"
      ? user.user_metadata.full_name
      : undefined) ||
    user?.email ||
    "Chưa đăng nhập";

  const roleLabel = meData?.role ?? (user ? "SUPABASE USER" : "KHÁCH");

  return (
    <div className="min-h-dvh bg-background text-foreground flex">
      {/* Mobile backdrop */}
      {mobileMenuOpen ? (
        <div
          className="fixed inset-0 z-30 bg-slate-950/40 backdrop-blur-[1px] lg:hidden"
          onClick={() => setMobileMenuOpen(false)}
          aria-hidden="true"
        />
      ) : null}

      {/* Sidebar */}
      <aside
        className={cn(
          "fixed inset-y-0 left-0 z-40 flex w-64 flex-col border-r bg-card transition-transform duration-200 ease-out lg:static lg:translate-x-0",
          mobileMenuOpen ? "translate-x-0" : "-translate-x-full",
        )}
      >
        <div className="flex h-16 items-center justify-between border-b px-5">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary text-primary-foreground shadow-sm">
              <FlaskConical className="size-5" aria-hidden="true" />
            </div>
            <div className="leading-tight">
              <div className="text-sm font-bold tracking-tight text-foreground">
                VIETQORA
              </div>
              <div className="text-[11px] font-medium text-muted-foreground">
                ISO 15189 Lab QMS
              </div>
            </div>
          </div>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="lg:hidden"
            onClick={() => setMobileMenuOpen(false)}
            aria-label="Đóng thanh điều hướng"
          >
            <X className="size-4" aria-hidden="true" />
          </Button>
        </div>

        <nav
          aria-label="Điều hướng phân hệ chính"
          className="flex-1 overflow-y-auto px-3 py-4"
        >
          <p className="mb-2 px-3 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
            Phân hệ lõi
          </p>
          <ul className="space-y-1">
            {CORE_NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              return (
                <li key={item.to}>
                  <NavLink
                    to={item.to}
                    end={item.end}
                    onClick={() => setMobileMenuOpen(false)}
                    className={({ isActive }) =>
                      cn(
                        "group relative flex items-center justify-between rounded-md px-3 py-2.5 text-sm transition-colors",
                        isActive
                          ? "bg-accent text-accent-foreground font-semibold before:absolute before:inset-y-1.5 before:left-0 before:w-1 before:rounded-r before:bg-primary"
                          : "text-muted-foreground font-medium hover:bg-secondary/70 hover:text-foreground",
                      )
                    }
                  >
                    <span className="flex items-center gap-2.5">
                      <Icon className="size-4 shrink-0" aria-hidden="true" />
                      <span>{item.label}</span>
                    </span>
                    <span className="font-mono text-[10px] opacity-70">
                      {item.moduleCode}
                    </span>
                  </NavLink>
                </li>
              );
            })}
          </ul>
        </nav>

        <div className="border-t p-4">
          <div className="rounded-md bg-muted/70 px-3 py-2.5 text-xs text-muted-foreground">
            <div className="flex items-center justify-between font-medium text-foreground">
              <span>Kiến trúc lõi</span>
              <span className="font-mono text-[11px] text-primary">v2.1</span>
            </div>
            <p className="mt-1 leading-relaxed">
              Rust Axum + Supabase RLS + Apache ECharts
            </p>
          </div>
        </div>
      </aside>

      {/* Main Content Area */}
      <div className="flex min-w-0 flex-1 flex-col">
        {/* Topbar */}
        <header className="sticky top-0 z-20 flex h-16 items-center justify-between gap-3 border-b bg-card/95 px-4 backdrop-blur lg:px-6">
          <div className="flex items-center gap-3 min-w-0">
            <Button
              type="button"
              variant="outline"
              size="icon"
              className="lg:hidden shrink-0"
              onClick={() => setMobileMenuOpen(true)}
              aria-label="Mở thanh điều hướng"
              aria-expanded={mobileMenuOpen}
            >
              <Menu className="size-4" aria-hidden="true" />
            </Button>

            {/* Rust API Health Status */}
            <div
              className="flex items-center gap-2 rounded-full border bg-muted/40 px-3 py-1.5 text-xs"
              title="Trạng thái kết nối máy chủ Rust API (GET /health)"
            >
              <span
                className={cn(
                  "h-2 w-2 rounded-full shrink-0",
                  healthQuery.isPending
                    ? "bg-amber-400 animate-pulse"
                    : apiConnected
                      ? "bg-emerald-500"
                      : "bg-destructive",
                )}
                aria-hidden="true"
              />
              <span className="font-medium text-foreground whitespace-nowrap">
                Rust API:
              </span>
              {healthQuery.isPending ? (
                <span className="text-muted-foreground">Đang kiểm tra…</span>
              ) : apiConnected ? (
                <span className="text-emerald-700 font-medium tabular-nums whitespace-nowrap">
                  Kết nối OK • DB {healthQuery.data.database.latency_ms}ms
                </span>
              ) : (
                <span className="text-destructive font-medium whitespace-nowrap">
                  Mất kết nối (127.0.0.1:3000)
                </span>
              )}
              <button
                type="button"
                onClick={() => healthQuery.refetch()}
                className="ml-1 rounded p-0.5 text-muted-foreground hover:bg-secondary hover:text-foreground"
                aria-label="Kiểm tra lại kết nối Rust API"
              >
                <RefreshCw
                  className={cn(
                    "size-3.5",
                    healthQuery.isFetching && "animate-spin",
                  )}
                  aria-hidden="true"
                />
              </button>
            </div>
          </div>

          {/* Right side: User info from GET /api/v1/me + Auth actions */}
          <div className="flex items-center gap-3">
            <div className="hidden sm:flex items-center gap-2.5 rounded-md border bg-background px-3 py-1.5">
              <UserCircle2
                className="size-4 text-primary shrink-0"
                aria-hidden="true"
              />
              <div className="leading-tight">
                <div className="flex items-center gap-2">
                  <span className="max-w-[180px] truncate text-xs font-semibold text-foreground">
                    {displayName}
                  </span>
                  <Badge
                    variant={meData ? "success" : user ? "secondary" : "outline"}
                    className="px-1.5 py-0 text-[10px]"
                  >
                    {roleLabel}
                  </Badge>
                </div>
                <div className="text-[11px] text-muted-foreground">
                  {meData
                    ? `${meData.lab_name ?? meData.lab_code ?? "Lab"} (${meData.lab_status})`
                    : user
                      ? meQuery.isPending
                        ? "Đang đồng bộ /api/v1/me…"
                        : meError
                          ? `/api/v1/me: ${meError.code}`
                          : "Phiên Supabase Auth"
                      : "Chưa có phiên JWT"}
                </div>
              </div>
            </div>

            {user ? (
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={handleSignOut}
              >
                <LogOut className="size-3.5" aria-hidden="true" />
                <span>Đăng xuất</span>
              </Button>
            ) : (
              <Button
                type="button"
                variant="default"
                size="sm"
                onClick={() => navigate("/login")}
              >
                <LogIn className="size-3.5" aria-hidden="true" />
                <span>Đăng nhập</span>
              </Button>
            )}
          </div>
        </header>

        {/* Page Container */}
        <main className="flex-1 p-4 lg:p-6">
          <div className="mx-auto w-full max-w-7xl">
            <Outlet />
          </div>
        </main>
      </div>
    </div>
  );
}
