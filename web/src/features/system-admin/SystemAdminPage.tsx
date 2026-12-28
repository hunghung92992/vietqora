import * as React from "react";
import { Link, useSearchParams } from "react-router-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  ArrowRight,
  Building2,
  CheckCircle2,
  Copy,
  DatabaseBackup,
  Image as ImageIcon,
  KeyRound,
  Loader2,
  Lock,
  Pencil,
  Plus,
  RefreshCw,
  Save,
  Settings2,
  ShieldCheck,
  Sparkles,
  Trash2,
  Unlock,
  Upload,
  Users,
} from "lucide-react";

import { AccessDeniedCard } from "@/components/auth/AccessDeniedCard";
import { TotpQrCode } from "@/components/auth/TotpQrCode";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import { uploadLabLogoTwoStep, validateLabLogoFile } from "@/lib/file-upload";
import { canAccessSystemAdmin } from "@/lib/navigation";
import {
  countCustomPagePermissions,
  sanitizePagePermissionsForRole,
} from "@/lib/page-permissions";
import {
  HIV_DOSSIER_DRAWERS,
  ISO_2429_CHAPTERS,
  KNOWLEDGE_MODULES,
  LAB_MEMBER_ROLES,
  PERMISSION_FLAG_METADATA,
  ROLE_METADATA,
  type AdminUserDto,
  type PermissionFlag,
  type RoleCode,
  type ScopedPermissions,
  type Setup2faResponse,
} from "@/lib/types";
import { cn } from "@/lib/utils";
import { AiSettingsTab } from "./AiSettingsTab";
import { PagePermissionsMatrix } from "./PagePermissionsMatrix";

type AdminTab = "users" | "settings" | "backup" | "super" | "ai";

type EditableLabRole = Exclude<RoleCode, "SUPER_ADMIN">;

const EMPTY_SCOPED: ScopedPermissions = {
  iso2429_chapters: [],
  hiv_drawers: [],
  knowledge_mods: [],
  documents_editor: false,
  validation_guide_editor: false,
  page_permissions: {},
};

export function SystemAdminPage() {
  const { me, isViewer, isSuperAdmin, refreshMe } = useAuth();
  const queryClient = useQueryClient();
  const [searchParams, setSearchParams] = useSearchParams();
  const isAiTabRequested =
    searchParams.get("tab") === "ai" || Boolean(searchParams.get("code"));
  const initialTab: AdminTab = isAiTabRequested ? "ai" : "users";

  const allowed = canAccessSystemAdmin(me);

  const [activeTab, setActiveTab] = React.useState<AdminTab>(initialTab);

  React.useEffect(() => {
    const requestedAi =
      searchParams.get("tab") === "ai" || Boolean(searchParams.get("code"));
    setActiveTab(requestedAi ? "ai" : "users");
  }, [searchParams]);

  const selectTab = (tab: AdminTab) => {
    setActiveTab(tab);
    const next = new URLSearchParams(searchParams);
    if (tab === "ai") next.set("tab", "ai");
    else next.delete("tab");
    setSearchParams(next, { replace: true });
  };
  const [bannerSuccess, setBannerSuccess] = React.useState<string | null>(null);
  const [usersError, setUsersError] = React.useState<string | null>(null);

  // --- Tab 1: Users Drawer state ---
  const [userDrawerOpen, setUserDrawerOpen] = React.useState(false);
  const [editingUser, setEditingUser] = React.useState<AdminUserDto | null>(null);
  const [uEmail, setUEmail] = React.useState("");
  const [uPassword, setUPassword] = React.useState("");
  const [uFullName, setUFullName] = React.useState("");
  const [uEmpCode, setUEmpCode] = React.useState("");
  const [uRole, setURole] = React.useState<EditableLabRole>("LAB_STAFF");
  const [uFlags, setUFlags] = React.useState<PermissionFlag[]>([]);
  const [uScoped, setUScoped] = React.useState<ScopedPermissions>(EMPTY_SCOPED);
  const [userFormError, setUserFormError] = React.useState<string | null>(null);

  const [softLockTarget, setSoftLockTarget] = React.useState<AdminUserDto | null>(
    null,
  );

  // --- Tab 2: Lab Settings state ---
  const [organizationName, setOrganizationName] = React.useState("");
  const [labName, setLabName] = React.useState("");
  const [sopFooter, setSopFooter] = React.useState("");
  const [autoLockMinutes, setAutoLockMinutes] = React.useState("30");
  const [require2fa, setRequire2fa] = React.useState(false);
  const [quietEnabled, setQuietEnabled] = React.useState(false);
  const [quietStart, setQuietStart] = React.useState("22:00");
  const [quietEnd, setQuietEnd] = React.useState("06:30");
  const [settingsError, setSettingsError] = React.useState<string | null>(null);
  const [logoUploading, setLogoUploading] = React.useState(false);
  const [logoRemoving, setLogoRemoving] = React.useState(false);
  const [logoError, setLogoError] = React.useState<string | null>(null);
  const [logoPreviewFailed, setLogoPreviewFailed] = React.useState(false);
  const logoFileInputRef = React.useRef<HTMLInputElement | null>(null);
  const hydratedSettingsTenantRef = React.useRef<string | null>(null);

  // --- Tab 2: TOTP 2FA setup state ---
  const [totpSetup, setTotpSetup] = React.useState<Setup2faResponse | null>(null);
  const [totpCode, setTotpCode] = React.useState("");
  const [totpError, setTotpError] = React.useState<string | null>(null);
  const [totpCopied, setTotpCopied] = React.useState(false);

  const usersQuery = useQuery({
    queryKey: ["system-admin-users", me?.tenant.id],
    queryFn: () => apiClient.listLabUsers(),
    enabled: allowed,
  });

  const settingsQuery = useQuery({
    queryKey: ["system-admin-settings", me?.tenant.id],
    queryFn: () => apiClient.getLabSettings(),
    enabled: allowed,
  });

  // Xóa thông báo cục bộ khi chuyển đổi ngữ cảnh Lab (ví dụ Super Lab Switcher)
  React.useEffect(() => {
    setBannerSuccess(null);
    setUsersError(null);
    setSettingsError(null);
    setLogoError(null);
  }, [me?.tenant.id]);

  // Chỉ khởi nạp trường văn bản lần đầu theo tenant (hoặc sau khi lưu), tránh tải/xóa logo làm mất nội dung đang sửa dở
  React.useEffect(() => {
    const data = settingsQuery.data;
    if (!data) return;
    setLogoPreviewFailed(false);
    if (hydratedSettingsTenantRef.current === data.id) {
      return;
    }
    hydratedSettingsTenantRef.current = data.id;
    setOrganizationName(
      data.organization_name ?? data.settings_json.hospital_name ?? "",
    );
    setLabName(data.name);
    setSopFooter(data.settings_json.sop_footer ?? "");
    setAutoLockMinutes(String(data.settings_json.auto_lock_minutes ?? 30));
    setRequire2fa(Boolean(data.settings_json.require_2fa));
    setQuietEnabled(Boolean(data.settings_json.quiet_hours?.enabled));
    setQuietStart(data.settings_json.quiet_hours?.start ?? "22:00");
    setQuietEnd(data.settings_json.quiet_hours?.end ?? "06:30");
  }, [settingsQuery.data]);

  const buildScopedPayload = (role: EditableLabRole, scoped: ScopedPermissions): ScopedPermissions => {
    const cleanPages = sanitizePagePermissionsForRole(role, scoped.page_permissions);
    if (role === "VIEWER") {
      return {
        ...EMPTY_SCOPED,
        page_permissions: cleanPages,
      };
    }
    return {
      ...scoped,
      page_permissions: cleanPages,
    };
  };

  const createUserMutation = useMutation({
    mutationFn: () =>
      apiClient.createLabUser({
        email: uEmail.trim().toLowerCase(),
        password: uPassword,
        full_name: uFullName.trim(),
        employee_code: uEmpCode.trim()
          ? uEmpCode.trim().toUpperCase()
          : undefined,
        role: uRole,
        permission_flags: uRole === "VIEWER" ? [] : uFlags,
        scoped_permissions: buildScopedPayload(uRole, uScoped),
      }),
    onSuccess: (created) => {
      setUserDrawerOpen(false);
      setUPassword("");
      setUserFormError(null);
      setBannerSuccess(
        `Đã thêm nhân sự ${created.full_name} (${created.email}) vào phòng xét nghiệm.`,
      );
      void queryClient.invalidateQueries({ queryKey: ["system-admin-users"] });
    },
    onError: (err) => {
      setUserFormError(
        err instanceof ApiError
          ? err.detail
          : "Không thể tạo tài khoản nhân sự.",
      );
    },
  });

  const updateUserMutation = useMutation({
    mutationFn: (userId: string) =>
      apiClient.updateLabUser(userId, {
        full_name: uFullName.trim(),
        employee_code: uEmpCode.trim()
          ? uEmpCode.trim().toUpperCase()
          : editingUser?.employee_code
            ? ""
            : undefined,
        role: uRole,
        permission_flags: uRole === "VIEWER" ? [] : uFlags,
        scoped_permissions: buildScopedPayload(uRole, uScoped),
      }),
    onSuccess: async (updated) => {
      setUserDrawerOpen(false);
      setEditingUser(null);
      setUserFormError(null);
      setBannerSuccess(
        `Đã cập nhật phân quyền cho ${updated.full_name} (${updated.role}).`,
      );
      void queryClient.invalidateQueries({ queryKey: ["system-admin-users"] });
      if (updated.id === me?.user.id) {
        await refreshMe();
      }
    },
    onError: (err) => {
      setUserFormError(
        err instanceof ApiError
          ? err.detail
          : "Không thể cập nhật thông tin nhân sự.",
      );
    },
  });

  const toggleActiveMutation = useMutation({
    mutationFn: ({ userId, isActive }: { userId: string; isActive: boolean }) =>
      apiClient.updateLabUser(userId, { is_active: isActive }),
    onSuccess: (updated) => {
      setSoftLockTarget(null);
      setUsersError(null);
      setBannerSuccess(
        updated.is_active
          ? `Đã kích hoạt lại tài khoản ${updated.full_name}.`
          : `Đã khóa mềm (Soft Lock) tài khoản ${updated.full_name} và thu hồi phiên ngay lập tức.`,
      );
      void queryClient.invalidateQueries({ queryKey: ["system-admin-users"] });
    },
    onError: (err) => {
      setSoftLockTarget(null);
      setUsersError(
        err instanceof ApiError ? err.detail : "Không thể thay đổi trạng thái nhân sự.",
      );
    },
  });

  const saveSettingsMutation = useMutation({
    mutationFn: () =>
      apiClient.updateLabSettings({
        organization_name: organizationName.trim(),
        name: labName.trim(),
        department_name: labName.trim(),
        sop_footer: sopFooter.trim(),
        auto_lock_minutes: Number.parseInt(autoLockMinutes, 10) || 30,
        require_2fa: require2fa,
        quiet_hours: {
          enabled: quietEnabled,
          start: quietEnabled ? quietStart : undefined,
          end: quietEnabled ? quietEnd : undefined,
        },
      }),
    onSuccess: async (updated) => {
      setSettingsError(null);
      setBannerSuccess("Đã lưu thông tin nhận diện và cấu hình phòng xét nghiệm.");
      hydratedSettingsTenantRef.current = null;
      queryClient.setQueryData(["system-admin-settings", me?.tenant.id], updated);
      await refreshMe();
    },
    onError: (err) => {
      setSettingsError(
        err instanceof ApiError
          ? err.detail
          : "Không thể lưu cấu hình phòng xét nghiệm.",
      );
    },
  });

  const handleLogoFileSelected = async (
    event: React.ChangeEvent<HTMLInputElement>,
  ) => {
    const file = event.target.files?.[0];
    // Reset input để có thể chọn lại cùng 1 tệp nếu cần
    event.target.value = "";
    if (!file || !me?.tenant.id) return;

    const validationError = validateLabLogoFile(file);
    if (validationError) {
      setLogoError(validationError);
      return;
    }

    setLogoError(null);
    setLogoUploading(true);
    try {
      const committed = await uploadLabLogoTwoStep(me.tenant.id, file);
      const updated = await apiClient.updateLabSettings({
        logo_s3_key: committed.s3_key,
      });
      setLogoPreviewFailed(false);
      queryClient.setQueryData(["system-admin-settings", me.tenant.id], updated);
      await refreshMe();
      setBannerSuccess("Đã cập nhật Logo cơ quan và đồng bộ lên Thanh tiêu đề.");
    } catch (err) {
      setLogoError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể tải lên Logo cơ quan. Vui lòng thử lại.",
      );
    } finally {
      setLogoUploading(false);
    }
  };

  const handleRemoveLogo = async () => {
    setLogoError(null);
    setLogoRemoving(true);
    try {
      const updated = await apiClient.updateLabSettings({ logo_s3_key: null });
      setLogoPreviewFailed(false);
      queryClient.setQueryData(["system-admin-settings", me?.tenant.id], updated);
      await refreshMe();
      setBannerSuccess("Đã xóa Logo cơ quan khỏi cấu hình Phòng Xét nghiệm.");
    } catch (err) {
      setLogoError(
        err instanceof ApiError
          ? err.detail
          : "Không thể xóa Logo cơ quan. Vui lòng thử lại.",
      );
    } finally {
      setLogoRemoving(false);
    }
  };

  const setup2faMutation = useMutation({
    mutationFn: () => apiClient.setup2fa(),
    onSuccess: (res) => {
      setTotpError(null);
      setTotpSetup(res);
      setTotpCode("");
    },
    onError: (err) => {
      setTotpError(
        err instanceof ApiError
          ? err.detail
          : "Không thể khởi tạo khóa TOTP 2FA.",
      );
    },
  });

  const activate2faMutation = useMutation({
    mutationFn: (code: string) => apiClient.activate2fa(code),
    onSuccess: async () => {
      setTotpError(null);
      setTotpSetup(null);
      setTotpCode("");
      setBannerSuccess("Đã kích hoạt xác thực 2 lớp (TOTP 2FA) cho tài khoản của bạn.");
      await refreshMe();
    },
    onError: (err) => {
      setTotpError(
        err instanceof ApiError
          ? err.detail
          : "Mã OTP 6 số không chính xác hoặc đã hết hạn.",
      );
    },
  });

  if (!allowed) {
    if (isSuperAdmin && !me?.super_context) {
      return (
        <div className="mx-auto max-w-xl py-8">
          <Card>
            <CardHeader>
              <CardTitle>Chọn Lab trước khi mở Quản trị Hệ thống (MOD-017)</CardTitle>
              <CardDescription>
                Bạn đang ở chế độ nền tảng Super Admin. Hãy chọn 1 Lab mục tiêu qua
                Super Lab Switcher để quản trị nhân sự và cấu hình của Lab đó.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <Button asChild variant="super" size="sm">
                <Link to="/super/labs">
                  <Building2 className="size-3.5" aria-hidden="true" />
                  <span>Mở danh sách Đa Lab (/super/labs)</span>
                </Link>
              </Button>
            </CardContent>
          </Card>
        </div>
      );
    }

    return (
      <AccessDeniedCard
        moduleCode="MOD-017 (/system-admin)"
        requiredPermission="LAB_ADMIN (ACC-002) hoặc SUPER_ADMIN trong phiên Lab"
        reason="Chỉ Quản trị Lab (LAB_ADMIN) hoặc Super Admin đang làm việc trong Lab mới có quyền quản trị nhân sự, phân quyền 2 lớp và cấu hình hệ thống."
      />
    );
  }

  const openCreateUser = () => {
    setEditingUser(null);
    setUEmail("");
    setUPassword("");
    setUFullName("");
    setUEmpCode("");
    setURole("LAB_STAFF");
    setUFlags([]);
    setUScoped({ ...EMPTY_SCOPED });
    setUserFormError(null);
    setUserDrawerOpen(true);
  };

  const openEditUser = (u: AdminUserDto) => {
    setEditingUser(u);
    setUEmail(u.email);
    setUPassword("");
    setUFullName(u.full_name);
    setUEmpCode(u.employee_code ?? "");
    const safeRole: EditableLabRole =
      u.role === "SUPER_ADMIN" ? "LAB_ADMIN" : u.role;
    setURole(safeRole);
    setUFlags(u.role === "VIEWER" ? [] : [...u.permission_flags]);
    const cleanPages = sanitizePagePermissionsForRole(
      safeRole,
      u.scoped_permissions.page_permissions,
    );
    setUScoped(
      u.role === "VIEWER"
        ? { ...EMPTY_SCOPED, page_permissions: cleanPages }
        : {
            iso2429_chapters: [...u.scoped_permissions.iso2429_chapters],
            hiv_drawers: [...(u.scoped_permissions.hiv_drawers ?? [])],
            knowledge_mods: [...u.scoped_permissions.knowledge_mods],
            documents_editor: Boolean(u.scoped_permissions.documents_editor),
            validation_guide_editor: Boolean(
              u.scoped_permissions.validation_guide_editor,
            ),
            page_permissions: cleanPages,
          },
    );
    setUserFormError(null);
    setUserDrawerOpen(true);
  };

  const handleRoleChange = (nextRole: EditableLabRole) => {
    setURole(nextRole);
    if (nextRole === "VIEWER") {
      setUFlags([]);
      setUScoped((prev) => ({
        ...EMPTY_SCOPED,
        page_permissions: sanitizePagePermissionsForRole("VIEWER", prev.page_permissions),
      }));
    }
  };

  const toggleFlag = (flag: PermissionFlag) => {
    if (uRole === "VIEWER") return;
    setUFlags((prev) =>
      prev.includes(flag) ? prev.filter((f) => f !== flag) : [...prev, flag],
    );
  };

  const toggleChapter = (ch: number) => {
    if (uRole === "VIEWER") return;
    setUScoped((prev) => ({
      ...prev,
      iso2429_chapters: prev.iso2429_chapters.includes(ch)
        ? prev.iso2429_chapters.filter((c) => c !== ch)
        : [...prev.iso2429_chapters, ch].sort((a, b) => a - b),
    }));
  };

  const toggleHivDrawer = (drawerNo: number) => {
    if (uRole === "VIEWER") return;
    setUScoped((prev) => {
      const cur = prev.hiv_drawers ?? [];
      return {
        ...prev,
        hiv_drawers: cur.includes(drawerNo)
          ? cur.filter((d) => d !== drawerNo)
          : [...cur, drawerNo].sort((a, b) => a - b),
      };
    });
  };

  const toggleKnowledgeMod = (code: string) => {
    if (uRole === "VIEWER") return;
    setUScoped((prev) => ({
      ...prev,
      knowledge_mods: prev.knowledge_mods.includes(code)
        ? prev.knowledge_mods.filter((m) => m !== code)
        : [...prev.knowledge_mods, code].sort(),
    }));
  };

  const handleUserFormSubmit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setUserFormError(null);
    if (editingUser) {
      updateUserMutation.mutate(editingUser.id);
    } else {
      if (uPassword.length < 8) {
        setUserFormError("Mật khẩu nhân sự phải dài tối thiểu 8 ký tự.");
        return;
      }
      createUserMutation.mutate();
    }
  };

  const users = usersQuery.data?.users ?? [];
  const isViewerSelected = uRole === "VIEWER";
  const userMutating =
    createUserMutation.isPending || updateUserMutation.isPending;

  return (
    <div className="space-y-4">
      {/* Header */}
      <div className="flex flex-col gap-2 border-b border-border pb-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="text-lg font-bold tracking-tight text-foreground">
              Quản trị Hệ thống & Phân quyền 2 lớp
            </h1>
            <Badge variant="outline" className="font-mono text-[10px]">
              MOD-017
            </Badge>
            <Badge variant="secondary" className="font-mono text-[10px]">
              {me?.tenant.code}
            </Badge>
          </div>
          <p className="mt-1 text-xs text-muted-foreground">
            Quản lý nhân sự, 6 vai trò RBAC, 7 cờ quyền nhạy cảm, phạm vi 12
            ngăn 2429-BYT, cấu hình bảo mật và TOTP 2FA.
          </p>
        </div>

        <Button asChild variant="outline" size="sm">
          <Link to="/audit-logs">
            <ShieldCheck className="size-3.5" aria-hidden="true" />
            <span>Xem Nhật ký Kiểm toán</span>
          </Link>
        </Button>
      </div>

      {bannerSuccess ? (
        <Alert
          variant="success"
          role="status"
          aria-live="polite"
          data-testid="admin-success-banner"
        >
          <CheckCircle2 aria-hidden="true" />
          <AlertTitle>Đã ghi nhận thay đổi</AlertTitle>
          <AlertDescription>{bannerSuccess}</AlertDescription>
        </Alert>
      ) : null}

      {/* 4 Tabs bar (WEB_SPEC.md §3.14) */}
      <div
        role="tablist"
        aria-label="Các phân mục quản trị hệ thống"
        className="flex flex-wrap gap-1 border-b border-border"
      >
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "users"}
          onClick={() => selectTab("users")}
          data-testid="tab-admin-users"
          className={cn(
            "inline-flex items-center gap-1.5 border-b-2 px-3.5 py-2 text-xs font-semibold transition-colors",
            activeTab === "users"
              ? "border-primary text-primary"
              : "border-transparent text-muted-foreground hover:text-foreground",
          )}
        >
          <Users className="size-3.5" aria-hidden="true" />
          <span>1. Nhân sự & Phân quyền 2 lớp</span>
        </button>

        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "settings"}
          onClick={() => selectTab("settings")}
          data-testid="tab-admin-settings"
          className={cn(
            "inline-flex items-center gap-1.5 border-b-2 px-3.5 py-2 text-xs font-semibold transition-colors",
            activeTab === "settings"
              ? "border-primary text-primary"
              : "border-transparent text-muted-foreground hover:text-foreground",
          )}
        >
          <Settings2 className="size-3.5" aria-hidden="true" />
          <span>2. Cấu hình Lab & Bảo mật</span>
        </button>

        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "backup"}
          onClick={() => selectTab("backup")}
          className={cn(
            "inline-flex items-center gap-1.5 border-b-2 px-3.5 py-2 text-xs font-semibold transition-colors",
            activeTab === "backup"
              ? "border-primary text-primary"
              : "border-transparent text-muted-foreground hover:text-foreground",
          )}
        >
          <DatabaseBackup className="size-3.5" aria-hidden="true" />
          <span>3. Sao lưu & Khôi phục</span>
        </button>

        {isSuperAdmin ? (
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "super"}
            onClick={() => selectTab("super")}
            className={cn(
              "inline-flex items-center gap-1.5 border-b-2 px-3.5 py-2 text-xs font-semibold transition-colors",
              activeTab === "super"
                ? "border-super text-super"
                : "border-transparent text-muted-foreground hover:text-foreground",
            )}
          >
            <Building2 className="size-3.5" aria-hidden="true" />
            <span>4. Quản trị Đa Lab (Super)</span>
          </button>
        ) : null}

        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "ai"}
          onClick={() => selectTab("ai")}
          data-testid="tab-admin-ai"
          className={cn(
            "inline-flex items-center gap-1.5 border-b-2 px-3.5 py-2 text-xs font-semibold transition-colors",
            activeTab === "ai"
              ? "border-primary text-primary"
              : "border-transparent text-muted-foreground hover:text-foreground",
          )}
        >
          <Sparkles className="size-3.5" aria-hidden="true" />
          <span>Trợ lý AI</span>
        </button>
      </div>

      {activeTab === "ai" ? <AiSettingsTab /> : null}

      {/* TAB 1: Nhân sự & Phân quyền 2 lớp */}
      {activeTab === "users" ? (
        <section className="space-y-3" aria-label="Danh sách nhân sự Lab">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="text-xs text-muted-foreground">
              Tổng số nhân sự thuộc Lab:{" "}
              <strong className="font-mono tabular-nums text-foreground">
                {users.length}
              </strong>
              {settingsQuery.data ? (
                <>
                  {" "}
                  / hạn mức{" "}
                  <strong className="font-mono tabular-nums text-foreground">
                    {settingsQuery.data.max_users}
                  </strong>
                </>
              ) : null}
            </div>
            <div className="flex items-center gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => void usersQuery.refetch()}
                disabled={usersQuery.isFetching}
              >
                <RefreshCw
                  className={usersQuery.isFetching ? "size-3.5 animate-spin" : "size-3.5"}
                  aria-hidden="true"
                />
                <span>Làm mới</span>
              </Button>
              {!isViewer ? (
                <Button
                  type="button"
                  size="sm"
                  onClick={openCreateUser}
                  data-testid="add-user-btn"
                >
                  <Plus className="size-3.5" aria-hidden="true" />
                  <span>Thêm nhân sự</span>
                </Button>
              ) : null}
            </div>
          </div>

          {usersError ? (
            <Alert variant="destructive">
              <AlertCircle aria-hidden="true" />
              <AlertDescription>{usersError}</AlertDescription>
            </Alert>
          ) : null}

          <div className="sr-only" role="status" aria-live="polite">
            {usersQuery.isFetching ? "Đang tải danh sách nhân sự…" : ""}
          </div>

          {usersQuery.isError ? (
            <Alert variant="destructive">
              <AlertCircle aria-hidden="true" />
              <AlertDescription>
                {usersQuery.error instanceof ApiError
                  ? usersQuery.error.detail
                  : "Không tải được danh sách nhân sự."}
              </AlertDescription>
            </Alert>
          ) : null}

          <div
            className="clinical-table-wrap"
            role="region"
            tabIndex={0}
            aria-label="Bảng nhân sự phòng xét nghiệm"
            aria-busy={usersQuery.isFetching}
          >
            <table className="clinical-table">
              <caption className="sr-only">Danh sách nhân sự và trạng thái tài khoản trong phòng xét nghiệm</caption>
              <thead>
                <tr>
                  <th scope="col">Mã NV</th>
                  <th scope="col">Họ tên & Email</th>
                  <th scope="col">Vai trò</th>
                  <th scope="col">Quyền và phạm vi</th>
                  <th scope="col">2FA</th>
                  <th scope="col">Trạng thái</th>
                  <th scope="col" className="num-col">Thao tác</th>
                </tr>
              </thead>
              <tbody>
                {usersQuery.isPending ? (
                  <tr>
                    <td
                      colSpan={7}
                      className="py-8 text-center text-xs text-muted-foreground"
                    >
                      Đang tải danh sách nhân sự…
                    </td>
                  </tr>
                ) : users.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="py-8 text-center text-xs text-muted-foreground">
                      Chưa có tài khoản nhân sự nào. Hãy chọn “Thêm nhân sự” để bắt đầu.
                    </td>
                  </tr>
                ) : (
                  users.map((u) => {
                    const rMeta = ROLE_METADATA[u.role];
                    const isSelf = u.id === me?.user.id;
                    return (
                      <tr key={u.id} data-testid={`user-row-${u.employee_code ?? u.email}`}>
                        <td className="font-mono text-xs font-semibold text-foreground">
                          {u.employee_code ?? "—"}
                        </td>
                        <td>
                          <div className="font-medium text-foreground">
                            {u.full_name}
                            {isSelf ? (
                              <span className="ml-1.5 text-[11px] font-normal text-primary">
                                (Bạn)
                              </span>
                            ) : null}
                          </div>
                          <div className="text-[11px] text-muted-foreground">
                            {u.email}
                          </div>
                        </td>
                        <td>
                          <Badge
                            variant={
                              u.role === "LAB_ADMIN"
                                ? "default"
                                : u.role === "VIEWER"
                                  ? "warning"
                                  : "outline"
                            }
                          >
                            {rMeta.short}
                          </Badge>
                        </td>
                        <td className="text-xs text-muted-foreground">
                          {(() => {
                            const customPages = countCustomPagePermissions(
                              u.scoped_permissions.page_permissions,
                            );
                            if (u.role === "VIEWER") {
                              return (
                                <span className="text-amber-800">
                                  Chỉ xem (khóa 2 lớp)
                                  {customPages > 0 ? ` · ${customPages} trang tùy chỉnh` : ""}
                                </span>
                              );
                            }
                            return (
                              <span className="tabular-nums">
                                {u.permission_flags.length}/7 cờ ·{" "}
                                {u.scoped_permissions.iso2429_chapters.length}/12 ngăn
                                2429 · {(u.scoped_permissions.hiv_drawers ?? []).length}/8 ngăn HIV ·{" "}
                                {u.scoped_permissions.knowledge_mods.length} Tri thức
                                {customPages > 0 ? ` · ${customPages} trang tùy chỉnh` : ""}
                              </span>
                            );
                          })()}
                        </td>
                        <td>
                          <Badge
                            variant={u.totp_enabled ? "success" : "secondary"}
                          >
                            {u.totp_enabled ? "Bật" : "Tắt"}
                          </Badge>
                        </td>
                        <td>
                          <Badge
                            variant={u.is_active ? "success" : "destructive"}
                          >
                            {u.is_active ? "Hoạt động" : "Soft Lock"}
                          </Badge>
                        </td>
                        <td className="num-col">
                          {!isViewer ? (
                            <div className="inline-flex items-center justify-end gap-1.5">
                              <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                onClick={() => openEditUser(u)}
                                data-testid={`edit-user-${u.employee_code ?? u.id}`}
                              >
                                <Pencil className="size-3.5" aria-hidden="true" />
                                <span>Sửa</span>
                              </Button>
                              {!isSelf ? (
                                <Button
                                  type="button"
                                  variant={u.is_active ? "ghost" : "outline"}
                                  size="sm"
                                  onClick={() => setSoftLockTarget(u)}
                                  className={
                                    u.is_active
                                      ? "text-destructive hover:bg-destructive/10 hover:text-destructive"
                                      : undefined
                                  }
                                  data-testid={`soft-lock-${u.employee_code ?? u.id}`}
                                >
                                  {u.is_active ? (
                                    <>
                                      <Lock className="size-3.5" aria-hidden="true" />
                                      <span>Khóa</span>
                                    </>
                                  ) : (
                                    <>
                                      <Unlock
                                        className="size-3.5"
                                        aria-hidden="true"
                                      />
                                      <span>Mở lại</span>
                                    </>
                                  )}
                                </Button>
                              ) : null}
                            </div>
                          ) : null}
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </section>
      ) : null}

      {/* TAB 2: Cấu hình Lab & Bảo mật + TOTP 2FA */}
      {activeTab === "settings" ? (
        <section className="grid grid-cols-1 gap-4 lg:grid-cols-3">
          <Card className="lg:col-span-2">
            <CardHeader className="border-b border-border bg-background/60">
              <CardTitle>Nhận diện Cơ quan & Chính sách Bảo mật Lab</CardTitle>
              <CardDescription>
                Cấu hình Logo, Tên cơ quan hiển thị trên Thanh tiêu đề, tên
                Phòng/Khoa Xét nghiệm, chân trang SOP và chính sách Auto-Lock.
              </CardDescription>
            </CardHeader>
            <CardContent className="pt-4">
              {settingsError ? (
                <Alert variant="destructive" className="mb-4" aria-live="assertive">
                  <AlertCircle aria-hidden="true" />
                  <AlertDescription>{settingsError}</AlertDescription>
                </Alert>
              ) : null}

              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  setSettingsError(null);
                  saveSettingsMutation.mutate();
                }}
                className="space-y-5"
              >
                {/* Nhóm 1: Nhận diện Cơ quan & Phòng Xét nghiệm */}
                <div className="space-y-4">
                  <div className="text-xs font-semibold text-foreground">
                    Nhận diện Cơ quan & Phòng Xét nghiệm
                  </div>

                  {/* Logo cơ quan (upload 2 bước presign -> PUT -> commit SHA-256) */}
                  <div className="flex flex-col gap-3 rounded-md border border-border bg-background/60 p-3.5 sm:flex-row sm:items-center sm:justify-between">
                    <div className="flex items-center gap-3">
                      <div className="flex h-14 w-14 shrink-0 items-center justify-center overflow-hidden rounded-md border border-border bg-white p-1">
                        {settingsQuery.data?.logo_url && !logoPreviewFailed ? (
                          <img
                            src={settingsQuery.data.logo_url}
                            alt="Logo cơ quan hiện tại"
                            referrerPolicy="no-referrer"
                            onError={() => setLogoPreviewFailed(true)}
                            className="h-full w-full object-contain"
                            data-testid="settings-logo-preview"
                          />
                        ) : (
                          <ImageIcon
                            className="size-6 text-muted-foreground/60"
                            aria-hidden="true"
                          />
                        )}
                      </div>
                      <div className="min-w-0 space-y-0.5">
                        <div className="text-xs font-semibold text-foreground">
                          Logo cơ quan / Bệnh viện
                        </div>
                        <p className="text-[11px] leading-relaxed text-muted-foreground">
                          Định dạng PNG, JPEG hoặc WebP, dung lượng tối đa 2 MB.
                          Tự động xác thực toàn vẹn SHA-256 và cập nhật ngay lên
                          Thanh tiêu đề.
                        </p>
                      </div>
                    </div>

                    <div className="flex shrink-0 flex-wrap items-center gap-2">
                      <input
                        ref={logoFileInputRef}
                        type="file"
                        accept="image/png,image/jpeg,image/webp"
                        onChange={(e) => void handleLogoFileSelected(e)}
                        disabled={logoUploading || logoRemoving || isViewer}
                        className="sr-only"
                        aria-label="Chọn tệp ảnh Logo cơ quan"
                        data-testid="lab-logo-file-input"
                      />
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        onClick={() => logoFileInputRef.current?.click()}
                        disabled={logoUploading || logoRemoving || isViewer}
                        data-testid="upload-lab-logo-btn"
                      >
                        {logoUploading ? (
                          <>
                            <Loader2
                              className="size-3.5 animate-spin"
                              aria-hidden="true"
                            />
                            <span>Đang tải lên…</span>
                          </>
                        ) : (
                          <>
                            <Upload className="size-3.5" aria-hidden="true" />
                            <span>
                              {settingsQuery.data?.logo_s3_key
                                ? "Thay đổi Logo"
                                : "Tải lên Logo"}
                            </span>
                          </>
                        )}
                      </Button>
                      {settingsQuery.data?.logo_s3_key ? (
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          onClick={() => void handleRemoveLogo()}
                          disabled={logoUploading || logoRemoving || isViewer}
                          className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                          data-testid="remove-lab-logo-btn"
                        >
                          {logoRemoving ? (
                            <Loader2
                              className="size-3.5 animate-spin"
                              aria-hidden="true"
                            />
                          ) : (
                            <Trash2 className="size-3.5" aria-hidden="true" />
                          )}
                          <span>Xóa Logo</span>
                        </Button>
                      ) : null}
                    </div>
                  </div>

                  {logoError ? (
                    <Alert
                      variant="destructive"
                      aria-live="assertive"
                      data-testid="lab-logo-error"
                    >
                      <AlertCircle aria-hidden="true" />
                      <AlertDescription>{logoError}</AlertDescription>
                    </Alert>
                  ) : null}

                  <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
                    <div className="space-y-1.5">
                      <Label htmlFor="set-org-name">
                        Tên cơ quan / Bệnh viện / Cơ sở y tế
                      </Label>
                      <Input
                        id="set-org-name"
                        placeholder="Ví dụ: Bệnh viện Đa khoa Trung tâm"
                        value={organizationName}
                        onChange={(e) => setOrganizationName(e.target.value)}
                        disabled={saveSettingsMutation.isPending}
                        data-testid="input-organization-name"
                      />
                    </div>
                    <div className="space-y-1.5">
                      <Label htmlFor="set-lab-name">
                        Tên Phòng / Khoa Xét nghiệm *
                      </Label>
                      <Input
                        id="set-lab-name"
                        required
                        placeholder="Ví dụ: Khoa Xét nghiệm"
                        value={labName}
                        onChange={(e) => setLabName(e.target.value)}
                        disabled={saveSettingsMutation.isPending}
                        data-testid="input-lab-name"
                      />
                    </div>
                    <div className="space-y-1.5 sm:col-span-2">
                      <Label htmlFor="set-sop-footer">
                        Chân trang Mã biểu mẫu SOP (in trên báo cáo PDF)
                      </Label>
                      <Input
                        id="set-sop-footer"
                        placeholder="XN.QTQL — Phiên bản kiểm soát ISO 15189"
                        value={sopFooter}
                        onChange={(e) => setSopFooter(e.target.value)}
                        disabled={saveSettingsMutation.isPending}
                      />
                    </div>
                  </div>
                </div>

                <div className="grid grid-cols-1 gap-3.5 border-t border-border pt-3.5 sm:grid-cols-2">
                  <div className="space-y-1.5">
                    <Label htmlFor="set-autolock">
                      Thời gian Auto-Lock (phút, 5–120)
                    </Label>
                    <Input
                      id="set-autolock"
                      type="number"
                      required
                      min={5}
                      max={120}
                      value={autoLockMinutes}
                      onChange={(e) => setAutoLockMinutes(e.target.value)}
                      disabled={saveSettingsMutation.isPending}
                      className="tabular-nums"
                    />
                  </div>

                  <div className="flex items-end pb-1">
                    <label className="inline-flex cursor-pointer items-center gap-2 text-xs font-medium text-foreground">
                      <input
                        type="checkbox"
                        checked={require2fa}
                        onChange={(e) => setRequire2fa(e.target.checked)}
                        disabled={saveSettingsMutation.isPending}
                        className="h-4 w-4 rounded border-input accent-primary"
                      />
                      <span>Khuyến nghị / Bắt buộc bật TOTP 2FA cho nhân sự</span>
                    </label>
                  </div>
                </div>

                <div className="space-y-3 border-t border-border pt-3.5">
                  <label className="inline-flex cursor-pointer items-center gap-2 text-xs font-semibold text-foreground">
                    <input
                      type="checkbox"
                      checked={quietEnabled}
                      onChange={(e) => setQuietEnabled(e.target.checked)}
                      disabled={saveSettingsMutation.isPending}
                      className="h-4 w-4 rounded border-input accent-primary"
                    />
                    <span>Bật giờ yên tĩnh (Quiet Hours — cảnh báo Đỏ vẫn gửi tức thời)</span>
                  </label>
                  {quietEnabled ? (
                    <div className="grid grid-cols-2 gap-3 sm:max-w-xs">
                      <div className="space-y-1">
                        <Label htmlFor="set-quiet-start" className="text-xs">
                          Bắt đầu (HH:MM)
                        </Label>
                        <Input
                          id="set-quiet-start"
                          type="time"
                          value={quietStart}
                          onChange={(e) => setQuietStart(e.target.value)}
                          disabled={saveSettingsMutation.isPending}
                          className="tabular-nums"
                        />
                      </div>
                      <div className="space-y-1">
                        <Label htmlFor="set-quiet-end" className="text-xs">
                          Kết thúc (HH:MM)
                        </Label>
                        <Input
                          id="set-quiet-end"
                          type="time"
                          value={quietEnd}
                          onChange={(e) => setQuietEnd(e.target.value)}
                          disabled={saveSettingsMutation.isPending}
                          className="tabular-nums"
                        />
                      </div>
                    </div>
                  ) : null}
                </div>

                <div className="flex justify-end pt-2">
                  <Button
                    type="submit"
                    size="sm"
                    disabled={saveSettingsMutation.isPending || settingsQuery.isPending}
                    data-testid="save-lab-settings-btn"
                  >
                    {saveSettingsMutation.isPending ? (
                      <>
                        <Loader2
                          className="size-3.5 animate-spin"
                          aria-hidden="true"
                        />
                        <span>Đang lưu cấu hình…</span>
                      </>
                    ) : (
                      <>
                        <Save className="size-3.5" aria-hidden="true" />
                        <span>Lưu cấu hình Lab</span>
                      </>
                    )}
                  </Button>
                </div>
              </form>
            </CardContent>
          </Card>

          {/* TOTP 2FA Setup Card */}
          <Card>
            <CardHeader className="border-b border-border bg-background/60">
              <div className="flex items-center justify-between gap-2">
                <CardTitle className="flex items-center gap-1.5">
                  <KeyRound className="size-4 text-primary" aria-hidden="true" />
                  <span>Xác thực 2 lớp (TOTP 2FA)</span>
                </CardTitle>
                <Badge variant={me?.user.totp_enabled ? "success" : "secondary"}>
                  {me?.user.totp_enabled ? "Đã bật" : "Chưa bật"}
                </Badge>
              </div>
              <CardDescription>
                Bảo vệ tài khoản cá nhân bằng chuẩn RFC 6238 (mã hóa bí mật
                AES-256-GCM trên máy chủ).
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3 pt-4">
              {totpError ? (
                <Alert variant="destructive" aria-live="assertive">
                  <AlertCircle aria-hidden="true" />
                  <AlertDescription>{totpError}</AlertDescription>
                </Alert>
              ) : null}

              {me?.user.totp_enabled ? (
                <Alert variant="success">
                  <ShieldCheck aria-hidden="true" />
                  <AlertTitle>2FA đang bảo vệ tài khoản này</AlertTitle>
                  <AlertDescription>
                    Mọi lần đăng nhập mới sẽ yêu cầu nhập mã OTP 6 chữ số từ ứng
                    dụng xác thực.
                  </AlertDescription>
                </Alert>
              ) : totpSetup ? (
                <div className="space-y-3">
                  <TotpQrCode otpauthUri={totpSetup.otpauth_uri} />

                  <div className="space-y-1">
                    <div className="flex items-center justify-between">
                      <span className="text-xs font-medium text-foreground">
                        Hoặc nhập thủ công khóa bí mật (Base32)
                      </span>
                      <button
                        type="button"
                        onClick={async () => {
                          try {
                            await navigator.clipboard.writeText(
                              totpSetup.secret_base32,
                            );
                            setTotpCopied(true);
                            window.setTimeout(() => setTotpCopied(false), 1500);
                          } catch {
                            // Ignore clipboard restriction
                          }
                        }}
                        className="inline-flex items-center gap-1 text-[11px] font-medium text-primary hover:underline"
                      >
                        <Copy className="size-3" aria-hidden="true" />
                        <span>{totpCopied ? "Đã sao chép" : "Sao chép"}</span>
                      </button>
                    </div>
                    <div className="break-all rounded border border-border bg-background p-2 font-mono text-xs font-semibold text-foreground">
                      {totpSetup.secret_base32}
                    </div>
                  </div>

                  <div className="space-y-1">
                    <span className="text-[11px] text-muted-foreground">
                      Đường dẫn otpauth:// (nhập thủ công vào ứng dụng OTP)
                    </span>
                    <div className="break-all rounded border border-border bg-background p-2 font-mono text-[10px] text-muted-foreground">
                      {totpSetup.otpauth_uri}
                    </div>
                  </div>

                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      setTotpError(null);
                      activate2faMutation.mutate(totpCode);
                    }}
                    className="space-y-2.5 border-t border-border pt-3"
                  >
                    <Label htmlFor="activate-totp-code" className="text-xs">
                      Nhập mã 6 số để kích hoạt *
                    </Label>
                    <Input
                      id="activate-totp-code"
                      inputMode="numeric"
                      maxLength={6}
                      required
                      placeholder="123456"
                      value={totpCode}
                      onChange={(e) =>
                        setTotpCode(e.target.value.replace(/\D/g, "").slice(0, 6))
                      }
                      className="font-mono text-center tracking-[0.3em] tabular-nums"
                    />
                    <Button
                      type="submit"
                      size="sm"
                      className="w-full"
                      disabled={
                        activate2faMutation.isPending || totpCode.length !== 6
                      }
                    >
                      {activate2faMutation.isPending ? (
                        <Loader2
                          className="size-3.5 animate-spin"
                          aria-hidden="true"
                        />
                      ) : null}
                      <span>Xác nhận & Kích hoạt 2FA</span>
                    </Button>
                  </form>
                </div>
              ) : (
                <div className="space-y-3">
                  <p className="text-xs leading-relaxed text-muted-foreground">
                    Nhấn nút bên dưới để sinh khóa bí mật 160-bit mới cho tài
                    khoản <strong className="text-foreground">{me?.user.email}</strong>.
                  </p>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="w-full"
                    onClick={() => setup2faMutation.mutate()}
                    disabled={setup2faMutation.isPending}
                    data-testid="setup-2fa-btn"
                  >
                    {setup2faMutation.isPending ? (
                      <Loader2
                        className="size-3.5 animate-spin"
                        aria-hidden="true"
                      />
                    ) : (
                      <KeyRound className="size-3.5" aria-hidden="true" />
                    )}
                    <span>Khởi tạo khóa TOTP 2FA</span>
                  </Button>
                </div>
              )}
            </CardContent>
          </Card>
        </section>
      ) : null}

      {/* TAB 3: Sao lưu & Khôi phục */}
      {activeTab === "backup" ? (
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between gap-2">
              <CardTitle>Chính sách Sao lưu Tự động & Restore Drill</CardTitle>
              <Badge variant="secondary">Tự động 02:00 hằng ngày</Badge>
            </div>
            <CardDescription>
              Lịch trình sao lưu mã hóa AES-256-GCM + kiểm chứng SHA-256 toàn bộ
              PostgreSQL & S3 Vault theo chuẩn ISO 15189.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <dl className="grid grid-cols-1 gap-3 text-xs sm:grid-cols-3">
              <div className="rounded-md border border-border bg-background p-3">
                <dt className="text-muted-foreground">Khung giờ tự động</dt>
                <dd className="mt-1 font-mono text-sm font-semibold text-foreground tabular-nums">
                  02:00 hằng đêm
                </dd>
              </div>
              <div className="rounded-md border border-border bg-background p-3">
                <dt className="text-muted-foreground">Chuẩn mã hóa & toàn vẹn</dt>
                <dd className="mt-1 font-mono text-sm font-semibold text-foreground">
                  AES-256-GCM + SHA-256
                </dd>
              </div>
              <div className="rounded-md border border-border bg-background p-3">
                <dt className="text-muted-foreground">Chính sách lưu giữ</dt>
                <dd className="mt-1 font-semibold text-foreground">
                  30 ngày / 12 tháng / 05 năm
                </dd>
              </div>
            </dl>
          </CardContent>
        </Card>
      ) : null}

      {/* TAB 4: Quản trị Đa Lab (SUPER_ADMIN) */}
      {activeTab === "super" && isSuperAdmin ? (
        <Card>
          <CardHeader>
            <CardTitle>Cổng Quản trị Đa Lab (ACC-001)</CardTitle>
            <CardDescription>
              Chuyển về bảng điều khiển thương mại để quản lý tất cả Lab, hạn mức
              S3 và chuyển đổi ngữ cảnh kiểm toán.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Button asChild variant="super" size="sm">
              <Link to="/super/labs">
                <span>Mở Cổng Quản trị Đa Lab (/super/labs)</span>
                <ArrowRight className="size-3.5" aria-hidden="true" />
              </Link>
            </Button>
          </CardContent>
        </Card>
      ) : null}

      {/* RightDrawer 720px: Tạo / Sửa Nhân sự & Phân quyền 2 lớp */}
      <RightDrawer
        open={userDrawerOpen}
        onClose={() => setUserDrawerOpen(false)}
        size="lg"
        title={
          editingUser
            ? `Phân quyền & Sửa nhân sự — ${editingUser.full_name}`
            : "Thêm nhân sự mới vào Lab"
        }
        description={
          editingUser
            ? `${editingUser.email} · Điều chỉnh vai trò RBAC, 7 cờ nhạy cảm và phạm vi chuyên biệt.`
            : "Tạo đồng bộ tài khoản trên Supabase Auth và gán phân quyền 2 lớp."
        }
        badge={
          editingUser ? (
            <Badge variant="outline" className="font-mono text-[10px]">
              {editingUser.employee_code ?? editingUser.role}
            </Badge>
          ) : null
        }
        footer={
          <>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setUserDrawerOpen(false)}
              disabled={userMutating}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              form="admin-user-form"
              size="sm"
              disabled={userMutating}
              data-testid="save-user-btn"
            >
              {userMutating ? (
                <>
                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  <span>Đang lưu…</span>
                </>
              ) : (
                <span>{editingUser ? "Lưu phân quyền" : "Tạo nhân sự"}</span>
              )}
            </Button>
          </>
        }
      >
        <form
          id="admin-user-form"
          onSubmit={handleUserFormSubmit}
          className="space-y-5"
        >
          {userFormError ? (
            <Alert variant="destructive" aria-live="assertive">
              <AlertCircle aria-hidden="true" />
              <AlertDescription>{userFormError}</AlertDescription>
            </Alert>
          ) : null}

          {/* Cơ bản */}
          <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="u-fullname">Họ và tên *</Label>
              <Input
                id="u-fullname"
                required
                placeholder="Nguyễn Thị B"
                value={uFullName}
                onChange={(e) => setUFullName(e.target.value)}
                disabled={userMutating}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="u-empcode">Mã nhân viên</Label>
              <Input
                id="u-empcode"
                placeholder="LABA-KTV02"
                value={uEmpCode}
                onChange={(e) => setUEmpCode(e.target.value.toUpperCase())}
                disabled={userMutating}
                className="font-mono uppercase"
              />
            </div>

            {!editingUser ? (
              <>
                <div className="space-y-1.5">
                  <Label htmlFor="u-email">Email đăng nhập *</Label>
                  <Input
                    id="u-email"
                    type="email"
                    required
                    placeholder="ktv2@lab.vn"
                    value={uEmail}
                    onChange={(e) => setUEmail(e.target.value)}
                    disabled={userMutating}
                  />
                </div>
                <div className="space-y-1.5">
                  <Label htmlFor="u-password">Mật khẩu ban đầu *</Label>
                  <Input
                    id="u-password"
                    type="password"
                    required
                    minLength={8}
                    placeholder="Tối thiểu 8 ký tự"
                    value={uPassword}
                    onChange={(e) => setUPassword(e.target.value)}
                    disabled={userMutating}
                  />
                </div>
              </>
            ) : null}

            <div className="space-y-1.5 sm:col-span-2">
              <Label htmlFor="u-role">Vai trò RBAC (Lớp 1) *</Label>
              <Select
                id="u-role"
                value={uRole}
                onChange={(e) =>
                  handleRoleChange(e.target.value as EditableLabRole)
                }
                disabled={
                  userMutating ||
                  (editingUser?.id === me?.user.id && me?.role === "LAB_ADMIN")
                }
              >
                {LAB_MEMBER_ROLES.map((r) => (
                  <option key={r} value={r}>
                    {ROLE_METADATA[r].label} ({r})
                  </option>
                ))}
              </Select>
              <p className="text-[11px] text-muted-foreground">
                {ROLE_METADATA[uRole].description}
              </p>
            </div>
          </div>

          {isViewerSelected ? (
            <Alert variant="warning">
              <Lock aria-hidden="true" />
              <AlertTitle>Khóa chỉ đọc 2 lớp cho vai trò VIEWER</AlertTitle>
              <AlertDescription>
                Vai trò VIEWER tự động khóa toàn bộ 7 cờ quyền nhạy cảm và quyền
                soạn thảo; bạn vẫn có thể chọn Ẩn hoặc Chỉ xem cho từng trang con
                bên dưới.
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Ma trận phân quyền chi tiết 20 trang con (hỗ trợ cả VIEWER cho Ẩn/Xem) */}
          <PagePermissionsMatrix
            value={uScoped.page_permissions ?? {}}
            onChange={(nextPages) =>
              setUScoped((prev) => ({ ...prev, page_permissions: nextPages }))
            }
            isViewer={isViewerSelected}
            isLabAdminRole={uRole === "LAB_ADMIN"}
            disabled={userMutating}
          />

          {/* Lớp 2: 7 Cờ Quyền Nhạy cảm */}
          <fieldset
            disabled={isViewerSelected || userMutating}
            className="space-y-2.5 border-t border-border pt-4 disabled:opacity-50"
          >
            <legend className="text-xs font-semibold text-foreground">
              Lớp 2 — 7 Cờ quyền nhạy cảm (Permission Flags)
            </legend>
            <div className="grid grid-cols-1 gap-2">
              {PERMISSION_FLAG_METADATA.map((flag) => {
                const checked = uFlags.includes(flag.code);
                return (
                  <label
                    key={flag.code}
                    className={cn(
                      "flex cursor-pointer items-start gap-2.5 rounded-md border p-2.5 text-xs transition-colors",
                      checked
                        ? "border-primary/40 bg-accent/60"
                        : "border-border bg-background hover:bg-secondary/60",
                    )}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => toggleFlag(flag.code)}
                      className="mt-0.5 h-4 w-4 rounded border-input accent-primary"
                    />
                    <span className="min-w-0">
                      <span className="block font-semibold text-foreground">
                        {flag.label}
                      </span>
                      <span className="block text-[11px] text-muted-foreground">
                        <code className="font-mono text-[10px]">{flag.code}</code>{" "}
                        · {flag.description}
                      </span>
                    </span>
                  </label>
                );
              })}
            </div>
          </fieldset>

          {/* Phạm vi: 12 ngăn 2429, documents_editor, 6 phân hệ Tri thức */}
          <fieldset
            disabled={isViewerSelected || userMutating}
            className="space-y-4 border-t border-border pt-4 disabled:opacity-50"
          >
            <legend className="text-xs font-semibold text-foreground">
              Phân quyền theo phạm vi (Scoped Permissions)
            </legend>

            {/* 12 ngăn 2429-BYT */}
            <div className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-medium text-foreground">
                  Tủ Hồ sơ 2429-BYT (Cấp 1 — Cập nhật 12 ngăn chương)
                </span>
                <div className="flex items-center gap-2 text-[11px]">
                  <button
                    type="button"
                    onClick={() =>
                      setUScoped((prev) => ({
                        ...prev,
                        iso2429_chapters: [...ISO_2429_CHAPTERS],
                      }))
                    }
                    className="font-medium text-primary hover:underline"
                  >
                    Chọn cả 12
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      setUScoped((prev) => ({ ...prev, iso2429_chapters: [] }))
                    }
                    className="text-muted-foreground hover:text-foreground hover:underline"
                  >
                    Bỏ chọn
                  </button>
                </div>
              </div>
              <div className="grid grid-cols-6 gap-1.5 sm:grid-cols-12">
                {ISO_2429_CHAPTERS.map((ch) => {
                  const active = uScoped.iso2429_chapters.includes(ch);
                  return (
                    <button
                      key={ch}
                      type="button"
                      onClick={() => toggleChapter(ch)}
                      aria-pressed={active}
                      className={cn(
                        "h-8 rounded border font-mono text-xs font-semibold tabular-nums transition-colors",
                        active
                          ? "border-primary bg-primary text-primary-foreground"
                          : "border-border bg-card text-muted-foreground hover:bg-secondary",
                      )}
                    >
                      C{ch}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* 8 ngăn Tủ Hồ sơ Khẳng định HIV */}
            <div className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-medium text-foreground">
                  Tủ Hồ sơ Khẳng định HIV (Cấp 1 — Cập nhật 8 ngăn hồ sơ)
                </span>
                <div className="flex items-center gap-2 text-[11px]">
                  <button
                    type="button"
                    onClick={() =>
                      setUScoped((prev) => ({
                        ...prev,
                        hiv_drawers: HIV_DOSSIER_DRAWERS.map((d) => d.no),
                      }))
                    }
                    className="font-medium text-primary hover:underline"
                  >
                    Chọn cả 8
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      setUScoped((prev) => ({ ...prev, hiv_drawers: [] }))
                    }
                    className="text-muted-foreground hover:text-foreground hover:underline"
                  >
                    Bỏ chọn
                  </button>
                </div>
              </div>
              <div className="grid grid-cols-4 gap-1.5 sm:grid-cols-8">
                {HIV_DOSSIER_DRAWERS.map((dr) => {
                  const active = (uScoped.hiv_drawers ?? []).includes(dr.no);
                  return (
                    <button
                      key={dr.no}
                      type="button"
                      title={dr.label}
                      data-testid={`hiv-drawer-perm-${dr.no}`}
                      onClick={() => toggleHivDrawer(dr.no)}
                      aria-pressed={active}
                      className={cn(
                        "h-8 rounded border font-mono text-xs font-semibold tabular-nums transition-colors",
                        active
                          ? "border-primary bg-primary text-primary-foreground"
                          : "border-border bg-card text-muted-foreground hover:bg-secondary",
                      )}
                    >
                      N{dr.no}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* /documents editor */}
            <label className="flex cursor-pointer items-center gap-2.5 rounded-md border border-border bg-background p-2.5 text-xs">
              <input
                type="checkbox"
                checked={uScoped.documents_editor}
                onChange={(e) =>
                  setUScoped((prev) => ({
                    ...prev,
                    documents_editor: e.target.checked,
                  }))
                }
                className="h-4 w-4 rounded border-input accent-primary"
              />
              <span>
                <strong className="font-semibold text-foreground">
                  Quản lý & Soạn thảo SOP / Biểu mẫu (/documents)
                </strong>{" "}
                — Cấp 1 (tải lên, chỉnh sửa, đồng bộ 2429-BYT)
              </span>
            </label>

            <label className="flex cursor-pointer items-center gap-2.5 rounded-md border border-border bg-background p-2.5 text-xs">
              <input
                type="checkbox"
                checked={Boolean(uScoped.validation_guide_editor)}
                onChange={(event) =>
                  setUScoped((prev) => ({
                    ...prev,
                    validation_guide_editor: event.target.checked,
                  }))
                }
                className="h-4 w-4 rounded border-input accent-primary"
              />
              <span className="font-semibold text-foreground">
                Biên tập Hướng dẫn &amp; Video XNGTSD (MOD-002)
              </span>
            </label>

            {/* 6 phân hệ Tri thức Content Studio */}
            <div className="space-y-2">
              <span className="block text-xs font-medium text-foreground">
                Xưởng Biên tập Tri thức (Content Studio — MOD-005..010)
              </span>
              <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                {KNOWLEDGE_MODULES.map((mod) => {
                  const checked = uScoped.knowledge_mods.includes(mod.code);
                  return (
                    <label
                      key={mod.code}
                      className={cn(
                        "flex cursor-pointer items-center gap-2 rounded border px-2.5 py-2 text-xs",
                        checked
                          ? "border-primary/40 bg-accent/60 font-medium text-foreground"
                          : "border-border bg-card text-muted-foreground hover:bg-secondary/60",
                      )}
                    >
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={() => toggleKnowledgeMod(mod.code)}
                        className="h-3.5 w-3.5 rounded border-input accent-primary"
                      />
                      <span>{mod.label}</span>
                    </label>
                  );
                })}
              </div>
            </div>
          </fieldset>
        </form>
      </RightDrawer>

      {/* ConfirmDialog: Soft Lock / Kích hoạt lại nhân sự */}
      <ConfirmDialog
        open={Boolean(softLockTarget)}
        onClose={() => setSoftLockTarget(null)}
        onConfirm={() => {
          if (!softLockTarget) return;
          toggleActiveMutation.mutate({
            userId: softLockTarget.id,
            isActive: !softLockTarget.is_active,
          });
        }}
        title={
          softLockTarget?.is_active
            ? "Xác nhận khóa mềm (Soft Lock) nhân sự?"
            : "Kích hoạt lại tài khoản nhân sự?"
        }
        description={
          softLockTarget
            ? `${softLockTarget.full_name} (${softLockTarget.email})`
            : ""
        }
        confirmLabel={
          softLockTarget?.is_active ? "Khóa mềm ngay" : "Kích hoạt lại"
        }
        destructive={Boolean(softLockTarget?.is_active)}
        busy={toggleActiveMutation.isPending}
      >
        <p className="text-xs leading-relaxed text-muted-foreground">
          {softLockTarget?.is_active
            ? "Tài khoản bị khóa mềm sẽ bị thu hồi quyền truy cập ngay lập tức trên mọi phiên đang mở, nhưng toàn bộ lịch sử chữ ký và Nhật ký Kiểm toán vẫn được giữ nguyên vẹn."
            : "Tài khoản sẽ được mở lại quyền đăng nhập vào phòng xét nghiệm theo phân quyền đã thiết lập."}
        </p>
      </ConfirmDialog>
    </div>
  );
}
