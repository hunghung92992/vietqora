import * as React from "react";
import { NavLink, Outlet, useLocation, useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  Bell,
  Building2,
  ChevronDown,
  ChevronRight,
  Loader2,
  Lock,
  LogOut,
  Menu,
  Search,
  ShieldAlert,
  ShieldCheck,
  UserCircle2,
  X,
} from "lucide-react";

import { AutoLockOverlay } from "@/components/auth/AutoLockOverlay";
import { VietqoraLogo } from "@/components/brand/VietqoraLogo";
import { QuickSearchDialog } from "@/components/layout/QuickSearchDialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useAuth } from "@/contexts/auth-context";
import { AssistantLauncher } from "@/features/assistant/AssistantLauncher";
import { apiClient, subscribeAuthEvents } from "@/lib/api";
import { filterNavGroups, isSimplifiedRole } from "@/lib/navigation";
import { ROLE_METADATA } from "@/lib/types";
import { cn } from "@/lib/utils";

function computeOrgInitials(label: string, fallbackCode: string): string {
  const words = label
    .trim()
    .split(/\s+/)
    .map((w) => w.replace(/^[^A-Za-zÀ-ỹ0-9]+/, ""))
    .filter((w) => w.length > 0);
  if (words.length >= 2) {
    return `${words[0][0]}${words[1][0]}`.toUpperCase();
  }
  if (words.length === 1 && words[0].length >= 2) {
    return words[0].slice(0, 2).toUpperCase();
  }
  const cleanCode = fallbackCode.replace(/[^A-Za-z0-9]/g, "");
  return (cleanCode.slice(0, 2) || "VQ").toUpperCase();
}

export function AppShell() {
  const {
    me,
    isLoading,
    isAuthenticated,
    isLocked,
    isSuperAdmin,
    isViewer,
    lockNow,
    lockWarningSeconds,
    logout,
    exitLab,
    refreshMe,
    sessionEpoch,
  } = useAuth();
  const navigate = useNavigate();
  const location = useLocation();

  const [mobileMenuOpen, setMobileMenuOpen] = React.useState(false);
  const [searchOpen, setSearchOpen] = React.useState(false);
  const [alertsOpen, setAlertsOpen] = React.useState(false);
  const [exitingLab, setExitingLab] = React.useState(false);
  const [shellError, setShellError] = React.useState<string | null>(null);
  const [logoLoadFailed, setLogoLoadFailed] = React.useState(false);
  const retriedLogoUrlRef = React.useRef<string | null>(null);
  const alertsContainerRef = React.useRef<HTMLDivElement | null>(null);

  const visibleGroups = React.useMemo(() => filterNavGroups(me), [me]);

  // Reset fallback logo mỗi khi URL presigned thay đổi (sau khi tải lên / xóa logo hoặc chuyển Lab)
  React.useEffect(() => {
    setLogoLoadFailed(false);
  }, [me?.tenant.logo_url, me?.tenant.id]);

  // Đóng popover chuông cảnh báo khi click ra ngoài
  React.useEffect(() => {
    if (!alertsOpen) return;
    const handleOutside = (event: PointerEvent) => {
      if (
        alertsContainerRef.current &&
        !alertsContainerRef.current.contains(event.target as Node)
      ) {
        setAlertsOpen(false);
      }
    };
    window.addEventListener("pointerdown", handleOutside);
    return () => window.removeEventListener("pointerdown", handleOutside);
  }, [alertsOpen]);

  // Trạng thái mở/đóng 6 nhóm Accordion (mặc định mở tất cả nhóm chính để thao tác nhanh)
  const [expandedGroups, setExpandedGroups] = React.useState<Record<string, boolean>>(
    () => ({
      overview: true,
      qc: true,
      qms: true,
      operations: true,
      admin: true,
      knowledge: false,
    }),
  );

  // Tự động mở nhóm chứa route đang hoạt động
  React.useEffect(() => {
    const activeGroup = visibleGroups.find((g) =>
      g.items.some((item) =>
        item.end
          ? location.pathname === item.to
          : location.pathname.startsWith(item.to),
      ),
    );
    if (activeGroup) {
      setExpandedGroups((prev) =>
        prev[activeGroup.id] ? prev : { ...prev, [activeGroup.id]: true },
      );
    }
  }, [location.pathname, visibleGroups]);

  // Chuyển hướng theo sự kiện lỗi auth toàn cục (401 -> /login, 403 LAB_NOT_ACTIVE -> /lab-status)
  React.useEffect(() => {
    return subscribeAuthEvents((ev) => {
      if (ev.type === "UNAUTHORIZED") {
        navigate("/login", { replace: true, state: { from: location.pathname } });
      } else if (ev.type === "LAB_NOT_ACTIVE") {
        const code = ev.payload?.tenant_code;
        navigate(code ? `/lab-status?code=${encodeURIComponent(code)}` : "/lab-status", {
          replace: true,
        });
      }
    });
  }, [navigate, location.pathname]);

  // Guard phiên chưa đăng nhập hoặc Lab chưa ACTIVE
  React.useEffect(() => {
    if (isLoading) return;
    if (!isAuthenticated) {
      navigate("/login", { replace: true, state: { from: location.pathname } });
      return;
    }
    if (me && me.role !== "SUPER_ADMIN" && me.tenant.status !== "ACTIVE") {
      navigate(`/lab-status?code=${encodeURIComponent(me.tenant.code)}`, {
        replace: true,
      });
    }
  }, [isLoading, isAuthenticated, me, navigate, location.pathname]);

  // Đóng mọi popover/drawer điều hướng phụ ngay khi Auto-Lock kích hoạt (chống chồng lên AutoLockOverlay)
  React.useEffect(() => {
    if (isLocked) {
      setSearchOpen(false);
      setAlertsOpen(false);
      setMobileMenuOpen(false);
    }
  }, [isLocked]);

  // Phím tắt toàn cục: Ctrl+K mở tìm kiếm điều hướng nhanh (vô hiệu khi đang Auto-Lock), Esc đóng menu mobile / popover chuông
  React.useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (isLocked) return;
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setSearchOpen((prev) => !prev);
      } else if (event.key === "Escape") {
        setMobileMenuOpen(false);
        setAlertsOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isLocked]);

  const simplified = isSimplifiedRole(me?.role);

  const healthQuery = useQuery({
    queryKey: ["rust-api-health"],
    queryFn: () => apiClient.getHealth(),
    refetchInterval: 30_000,
    retry: 0,
    enabled: isAuthenticated && !simplified,
  });

  if (isLoading) {
    return (
      <div
        className="flex min-h-dvh items-center justify-center gap-2.5 bg-background text-sm text-muted-foreground"
        role="status"
        aria-live="polite"
      >
        <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
        <span>Đang xác thực phiên làm việc…</span>
      </div>
    );
  }

  if (!me) {
    return null;
  }

  const apiConnected = healthQuery.isSuccess && healthQuery.data.status === "ok";
  const roleMeta = ROLE_METADATA[me.role];
  const accountRoleLabel = simplified
    ? me.role === "LAB_STAFF"
      ? "Kỹ thuật viên"
      : "Chỉ xem"
    : roleMeta.short;
  const accountChipTitle = simplified
    ? `${me.user.full_name} · ${accountRoleLabel}`
    : `${me.user.full_name} · ${roleMeta.label} (${me.user.employee_code ?? me.user.email})`;
  const superCtx = me.super_context;
  const isSuperPlatform = isSuperAdmin && !superCtx;

  const orgName = (
    me.tenant.organization_name ??
    me.tenant.settings_json?.hospital_name ??
    ""
  ).trim();
  const departmentName = (me.tenant.settings_json?.department_name ?? "").trim();
  const headerPrimaryTitle = isSuperPlatform
    ? "Cổng Quản trị Hệ thống"
    : orgName || me.tenant.name;
  const headerLabSubtitle = isSuperPlatform
    ? "Quản trị Đa Lab"
    : orgName
      ? me.tenant.name
      : departmentName && departmentName !== me.tenant.name
        ? departmentName
        : "Phòng Xét nghiệm";
  const showLabLogoImage =
    !isSuperPlatform && Boolean(me.tenant.logo_url) && !logoLoadFailed;
  const orgInitials = computeOrgInitials(headerPrimaryTitle, me.tenant.code);
  const apiStatusTitle = healthQuery.isPending
    ? "Đang kiểm tra kết nối máy chủ API…"
    : apiConnected
      ? `API hoạt động bình thường · DB ${healthQuery.data.database.latency_ms}ms (nhấn để kiểm tra lại)`
      : "Mất kết nối máy chủ API (nhấn để thử lại)";

  const toggleGroup = (id: string) => {
    setExpandedGroups((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const handleExitSuperLab = async () => {
    setExitingLab(true);
    setShellError(null);
    try {
      await exitLab();
      navigate("/super/labs", { replace: true });
    } catch (err) {
      setShellError(
        err instanceof Error
          ? err.message
          : "Không thể thoát khỏi phiên Lab. Vui lòng thử lại.",
      );
    } finally {
      setExitingLab(false);
    }
  };

  const handleLogout = async () => {
    await logout();
    navigate("/login", { replace: true });
  };

  return (
    <div
      key={sessionEpoch}
      className="flex min-h-dvh min-w-0 flex-col overflow-x-hidden bg-background text-foreground"
    >
      <a
        href="#main-content"
        className="fixed left-4 top-2 z-[60] -translate-y-24 rounded-md bg-primary px-3 py-2 text-sm font-semibold text-primary-foreground shadow-dialog transition-transform motion-reduce:transition-none focus:translate-y-0"
      >
        Đến nội dung chính
      </a>
      {/* Super Context Banner tím đậm 32px ghim trên cùng khi SUPER_ADMIN đang vào Lab */}
      {superCtx ? (
        <div
          role="region"
          aria-label="Ngữ cảnh Super Admin đang vào Lab"
          data-testid="super-context-banner"
          className="sticky top-0 z-40 flex h-8 shrink-0 items-center justify-between gap-3 bg-super px-4 text-xs font-medium text-super-foreground"
        >
          <div className="flex min-w-0 items-center gap-2">
            <ShieldCheck className="size-3.5 shrink-0" aria-hidden="true" />
            <span className="truncate">
              CHẾ ĐỘ SUPER ADMIN · Đang làm việc trong Lab:{" "}
              <strong className="font-semibold">
                {superCtx.target_tenant_code} — {superCtx.target_tenant_name}
              </strong>
            </span>
            <span className="hidden truncate opacity-85 md:inline">
              (Lý do: {superCtx.reason})
            </span>
          </div>
          <button
            type="button"
            onClick={() => void handleExitSuperLab()}
            disabled={exitingLab}
            className="inline-flex h-6 shrink-0 items-center gap-1 rounded border border-white/30 bg-white/10 px-2.5 text-[11px] font-semibold text-white transition-colors hover:bg-white/20 focus-visible:outline-white disabled:opacity-60"
          >
            {exitingLab ? (
              <Loader2 className="size-3 animate-spin" aria-hidden="true" />
            ) : null}
            <span>Thoát về Super</span>
          </button>
        </div>
      ) : null}

      <div className="flex min-h-0 min-w-0 flex-1">
        {/* Mobile drawer backdrop */}
        {mobileMenuOpen ? (
          <div
            className="fixed inset-0 z-30 bg-slate-950/40 lg:hidden"
            onClick={() => setMobileMenuOpen(false)}
            aria-hidden="true"
          />
        ) : null}

        {/* Left Accordion Navigation Drawer (6 nhóm cố định) */}
        <aside
          aria-label="Thanh điều hướng chính"
          className={cn(
            "fixed inset-y-0 left-0 z-40 flex w-[252px] shrink-0 flex-col border-r border-border bg-card shadow-[4px_0_18px_rgb(15_23_42/0.04)] transition-transform duration-150 lg:visible lg:static lg:translate-x-0",
            superCtx ? "top-8 lg:top-0" : "top-0",
            mobileMenuOpen ? "visible translate-x-0" : "invisible -translate-x-full",
          )}
        >
          {/* Brand header — logo.svg gốc trên nền trắng Sidebar */}
          <div className="flex h-14 shrink-0 items-center justify-between border-b border-border px-4">
            <NavLink
              to={isSuperPlatform ? "/super/labs" : "/dashboard"}
              className="inline-flex min-w-0 items-center focus-visible:rounded"
              onClick={() => setMobileMenuOpen(false)}
              data-testid="sidebar-brand-logo"
            >
              <VietqoraLogo size="sm" className="h-[30px] max-w-[180px]" />
            </NavLink>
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

          {/* Dải nhắc chế độ chỉ xem cho VIEWER */}
          {isViewer ? (
            <div className="border-b border-amber-200 bg-amber-50/80 px-3.5 py-1.5 text-[11px] font-medium text-amber-900">
              Chế độ Chỉ xem — Chỉ tra cứu dữ liệu
            </div>
          ) : null}

          {/* 6-group Accordion Menu */}
          <nav
            aria-label="Danh mục 6 nhóm phân hệ"
            className="flex-1 overflow-y-auto overscroll-contain px-2.5 py-3"
          >
            <div className="space-y-1.5">
              {visibleGroups.map((group) => {
                const isOpen = Boolean(expandedGroups[group.id]);
                return (
                  <div key={group.id}>
                    <button
                      type="button"
                      onClick={() => toggleGroup(group.id)}
                      aria-expanded={isOpen}
                      className="flex min-h-9 w-full items-center justify-between rounded px-2 py-1.5 text-left text-[11px] font-semibold tracking-wide text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground active:scale-[0.99] motion-reduce:transform-none"
                    >
                      <span>{group.label}</span>
                      {isOpen ? (
                        <ChevronDown className="size-3.5" aria-hidden="true" />
                      ) : (
                        <ChevronRight className="size-3.5" aria-hidden="true" />
                      )}
                    </button>

                    {isOpen ? (
                      <ul className="mt-0.5 space-y-0.5 pl-1">
                        {group.items.map((item) => {
                          const Icon = item.icon;
                          return (
                            <li key={item.to}>
                              <NavLink
                                to={item.to}
                                end={item.end}
                                onClick={() => setMobileMenuOpen(false)}
                                className={({ isActive }) =>
                                  cn(
                                    "group relative flex min-h-9 items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-[13px] transition-[background-color,color,transform] duration-150 active:scale-[0.985] motion-reduce:transform-none motion-reduce:transition-colors",
                                    isActive
                                      ? "bg-accent font-semibold text-primary before:absolute before:inset-y-1 before:left-0 before:w-0.5 before:rounded-r before:bg-primary"
                                      : "font-medium text-foreground/80 hover:bg-secondary hover:text-foreground",
                                  )
                                }
                              >
                                <span className="flex min-w-0 items-center gap-2">
                                  <Icon
                                    className="size-3.5 shrink-0"
                                    aria-hidden="true"
                                  />
                                  <span className="truncate">{item.label}</span>
                                </span>
                                {item.phase ? (
                                  <span className="shrink-0 font-mono text-[10px] text-muted-foreground">
                                    {item.phase}
                                  </span>
                                ) : null}
                              </NavLink>
                            </li>
                          );
                        })}
                      </ul>
                    ) : null}
                  </div>
                );
              })}
            </div>
          </nav>

          {/* Compact footer — chỉ hiển thị cho vai trò quản trị / kỹ thuật */}
          {!simplified ? (
            <div className="border-t border-border bg-background px-3.5 py-2.5 text-[11px] text-muted-foreground">
              <div className="flex items-center justify-between">
                <span>Zero-PII · RLS 43 bảng</span>
                <span className="font-mono text-primary">GĐ 1</span>
              </div>
            </div>
          ) : null}
        </aside>

        {/* Main workspace column */}
        <div className="flex min-w-0 flex-1 flex-col overflow-x-hidden">
          {/* Responsive Top Header: Left = Lab/Org Identity, Right = Compact Utility Cluster */}
          <header
            className={cn(
              "sticky z-20 flex shrink-0 flex-col border-b border-border bg-card lg:h-14 lg:flex-row lg:items-center lg:justify-between lg:gap-4 lg:px-5",
              superCtx ? "top-8" : "top-0",
            )}
          >
            {/* Left zone: Mobile menu + Organization Logo + Organization Name & Lab Subtitle */}
            <div
              className="flex min-w-0 flex-1 items-center gap-2.5 px-3 py-2 lg:px-0 lg:py-0"
              data-testid="header-lab-identity"
            >
              <Button
                type="button"
                variant="outline"
                size="icon"
                className="h-9 w-9 shrink-0 lg:hidden"
                onClick={() => setMobileMenuOpen(true)}
                aria-label="Mở thanh điều hướng"
                aria-expanded={mobileMenuOpen}
              >
                <Menu className="size-4" aria-hidden="true" />
              </Button>

              {/* Organization Logo / Monogram (36–40px) */}
              <div
                className={cn(
                  "flex h-9 w-9 shrink-0 items-center justify-center overflow-hidden rounded-md border sm:h-10 sm:w-10",
                  isSuperPlatform
                    ? "border-super/25 bg-super/10 text-super"
                    : showLabLogoImage
                      ? "border-border bg-white p-0.5"
                      : "border-primary/20 bg-primary/10 text-primary",
                )}
              >
                {showLabLogoImage && me.tenant.logo_url ? (
                  <img
                    src={me.tenant.logo_url}
                    alt={`Logo ${headerPrimaryTitle}`}
                    referrerPolicy="no-referrer"
                    onError={() => {
                      const currentUrl = me.tenant.logo_url;
                      if (currentUrl && retriedLogoUrlRef.current !== currentUrl) {
                        retriedLogoUrlRef.current = currentUrl;
                        void refreshMe();
                      } else {
                        setLogoLoadFailed(true);
                      }
                    }}
                    className="h-full w-full object-contain"
                    data-testid="header-lab-logo"
                  />
                ) : isSuperPlatform ? (
                  <ShieldCheck className="size-4 sm:size-5" aria-hidden="true" />
                ) : (
                  <span
                    className="font-mono text-xs font-bold tracking-tight"
                    data-testid="header-lab-initials"
                  >
                    {orgInitials}
                  </span>
                )}
              </div>

              {/* Organization Name (bold top) + Lab Name & Code (compact bottom) */}
              <div className="min-w-0 flex-1 leading-tight">
                <div
                  className="truncate text-sm font-bold tracking-tight text-foreground"
                  title={headerPrimaryTitle}
                  data-testid="header-org-name"
                >
                  {headerPrimaryTitle}
                </div>
                <div className="mt-0.5 flex min-w-0 items-center gap-1.5 text-[11px] text-muted-foreground">
                  <span
                    className="truncate"
                    title={headerLabSubtitle}
                    data-testid="header-lab-name"
                  >
                    {headerLabSubtitle}
                  </span>
                  {!simplified ? (
                    <span
                      className={cn(
                        "shrink-0 rounded border px-1.5 py-px font-mono text-[10px] font-semibold",
                        isSuperPlatform
                          ? "border-super/30 bg-super/10 text-super"
                          : "border-border bg-background text-foreground",
                      )}
                      data-testid="header-lab-code"
                    >
                      {me.tenant.code}
                    </span>
                  ) : null}
                </div>
              </div>
            </div>

            {/* Right zone: Compact utilities cluster (drops to a clean sub-row below 1024px) */}
            <div className="flex min-w-0 flex-wrap items-center justify-end gap-1 border-t border-border/70 bg-background/50 px-3 py-1.5 sm:gap-1.5 lg:shrink-0 lg:flex-nowrap lg:border-t-0 lg:bg-transparent lg:px-0 lg:py-0">
              {/* Quick Lab Switcher shortcut for SUPER_ADMIN */}
              {isSuperAdmin ? (
                <Button
                  type="button"
                  variant={superCtx ? "super" : "outline"}
                  size="sm"
                  onClick={() => navigate("/super/labs")}
                  className="h-8 gap-1 px-2 text-xs"
                  title="Chuyển Lab (Super Lab Switcher)"
                >
                  <Building2 className="size-3.5 shrink-0" aria-hidden="true" />
                  <span className="hidden xl:inline">
                    {superCtx ? "Đổi Lab" : "Đa Lab"}
                  </span>
                </Button>
              ) : null}

              {/* Compact Ctrl+K Quick Search button — ẩn với LAB_STAFF & VIEWER */}
              {!simplified ? (
                <button
                  type="button"
                  onClick={() => setSearchOpen(true)}
                  className="inline-flex h-8 items-center gap-1.5 rounded-md border border-input bg-card px-2 text-xs text-muted-foreground transition-colors hover:border-primary/40 hover:text-foreground"
                  aria-label="Tìm kiếm điều hướng nhanh (Ctrl+K)"
                  title="Tìm nhanh phân hệ (Ctrl+K)"
                >
                  <Search className="size-3.5 shrink-0" aria-hidden="true" />
                  <kbd className="hidden font-mono text-[10px] font-medium text-muted-foreground sm:inline">
                    Ctrl K
                  </kbd>
                </button>
              ) : null}

              {/* Ultra-compact API status dot + tooltip — ẩn với LAB_STAFF & VIEWER */}
              {!simplified ? (
                <button
                  type="button"
                  onClick={() => void healthQuery.refetch()}
                  className="inline-flex h-8 items-center gap-1.5 rounded-md border border-border bg-card px-2 text-[11px] font-medium text-foreground transition-colors hover:bg-secondary"
                  title={apiStatusTitle}
                  aria-label={apiStatusTitle}
                >
                  <span
                    className={cn(
                      "h-2 w-2 shrink-0 rounded-full",
                      healthQuery.isPending
                        ? "bg-warning"
                        : apiConnected
                          ? "bg-success"
                          : "bg-destructive",
                    )}
                    aria-hidden="true"
                  />
                  <span>API</span>
                </button>
              ) : null}

              {/* Alert Bell */}
              <div className="relative" ref={alertsContainerRef}>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="h-8 w-8"
                  onClick={() => setAlertsOpen((prev) => !prev)}
                  aria-label="Trung tâm cảnh báo"
                  aria-expanded={alertsOpen}
                  title="Trung tâm cảnh báo"
                >
                  <Bell className="size-4" aria-hidden="true" />
                </Button>
                {alertsOpen ? (
                  <div
                    role="region"
                    aria-label="Tóm tắt cảnh báo hệ thống"
                    className="absolute right-0 top-9 z-30 w-72 max-w-[calc(100vw-1.5rem)] rounded-md border border-border bg-card p-3 text-xs"
                  >
                    <div className="flex items-center justify-between border-b border-border pb-2">
                      <span className="font-semibold text-foreground">
                        {simplified ? "Thông báo ca trực" : "Cảnh báo 6 nguồn (MOD-015)"}
                      </span>
                      <Badge variant="success">{simplified ? "Ổn định" : "0 đỏ"}</Badge>
                    </div>
                    <p className="mt-2 text-muted-foreground">
                      {simplified
                        ? "Hiện chưa có cảnh báo khẩn cấp mới trong ca làm việc."
                        : "Chưa có cảnh báo khẩn cấp. Dòng sự kiện SSE thời gian thực sẽ được kết nối đầy đủ ở Giai đoạn 4."}
                    </p>
                  </div>
                ) : null}
              </div>

              {/* Lock Screen Immediately (compact icon button with tooltip) */}
              <Button
                type="button"
                variant="outline"
                size="icon"
                className="h-8 w-8"
                onClick={() => void lockNow()}
                title="Khóa màn hình ngay (giữ nguyên dữ liệu đang nhập dở)"
                aria-label="Khóa màn hình"
                data-testid="lock-now-button"
              >
                <Lock className="size-3.5" aria-hidden="true" />
              </Button>

              {/* Compact Account Chip */}
              <div
                className="flex h-8 min-w-0 items-center gap-1.5 rounded-md border border-border bg-card px-2"
                title={accountChipTitle}
              >
                <UserCircle2
                  className="size-3.5 shrink-0 text-primary"
                  aria-hidden="true"
                />
                <span className="max-w-[76px] truncate text-xs font-semibold text-foreground sm:max-w-[130px]">
                  {me.user.full_name}
                </span>
                <Badge
                  variant={
                    me.role === "SUPER_ADMIN"
                      ? "super"
                      : me.role === "VIEWER"
                        ? "warning"
                        : "outline"
                  }
                  className="hidden px-1.5 py-0 text-[10px] sm:inline-flex"
                >
                  {accountRoleLabel}
                </Badge>
              </div>

              {/* Compact Logout button */}
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="h-8 w-8 text-muted-foreground hover:bg-destructive/10 hover:text-destructive"
                onClick={() => void handleLogout()}
                aria-label="Đăng xuất"
                title="Đăng xuất"
                data-testid="logout-button"
              >
                <LogOut className="size-3.5" aria-hidden="true" />
              </Button>
            </div>
          </header>

          {/* 10-second Auto-Lock Countdown Warning Toast */}
          {lockWarningSeconds !== null ? (
            <div
              role="status"
              aria-live="polite"
              aria-atomic="false"
              className="fixed bottom-4 right-4 z-40 flex items-center gap-2.5 rounded-md border border-warning bg-card px-4 py-2.5 text-xs text-foreground"
            >
              <ShieldAlert className="size-4 shrink-0 text-warning" aria-hidden="true" />
              <span>
                Phiên sẽ tự động khóa sau{" "}
                <strong
                  aria-hidden="true"
                  className="font-mono text-sm font-bold tabular-nums text-destructive"
                >
                  {lockWarningSeconds}s
                </strong>{" "}
                do không thao tác. Nhấp chuột, cuộn trang hoặc nhấn phím bất kỳ để tiếp tục.
              </span>
            </div>
          ) : null}

          {shellError ? (
            <div
              role="alert"
              className="mx-4 mt-3 flex items-center justify-between gap-2 rounded-md border border-destructive/30 bg-destructive/5 px-3.5 py-2 text-xs text-destructive lg:mx-5"
            >
              <span>{shellError}</span>
              <button
                type="button"
                onClick={() => setShellError(null)}
                className="font-semibold underline"
              >
                Đóng
              </button>
            </div>
          ) : null}

          {/* Page Content Container */}
          <main id="main-content" tabIndex={-1} className="min-w-0 flex-1 p-4 lg:p-5">
            <div className="mx-auto w-full max-w-[1400px]">
              <Outlet />
            </div>
          </main>
        </div>
      </div>

      {/* Native <dialog> Quick Search (Ctrl+K) */}
      <QuickSearchDialog
        open={searchOpen && !isLocked}
        onClose={() => setSearchOpen(false)}
        groups={visibleGroups}
        simplified={simplified}
      />

      {/* Trợ lý AI VIETQORA (Right Drawer 480px, tự ẩn khi Auto-Lock hoặc chưa bật AI) */}
      <AssistantLauncher
        currentRoute={location.pathname}
        isLocked={isLocked}
        hasLockWarning={lockWarningSeconds !== null}
      />

      {/* Native <dialog> Auto-Lock Overlay (nằm trên top layer phía trên mọi RightDrawer) */}
      <AutoLockOverlay />
    </div>
  );
}
