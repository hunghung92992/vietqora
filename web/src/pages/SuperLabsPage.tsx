import * as React from "react";
import { useNavigate } from "react-router-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  ArrowRightLeft,
  Building2,
  Loader2,
  Plus,
  RefreshCw,
  Search,
  Settings,
} from "lucide-react";

import { AccessDeniedCard } from "@/components/auth/AccessDeniedCard";
import { SiteComplianceToggleCard } from "@/components/super/SiteComplianceToggleCard";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import { canAccessSuperLabs } from "@/lib/navigation";
import {
  LAB_STATUS_META,
  PLAN_OPTIONS,
  type LabStatus,
  type SuperLabItem,
} from "@/lib/types";

function formatDate(iso: string | null): string {
  if (!iso) return "Không giới hạn";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString("vi-VN");
}

export function SuperLabsPage() {
  const { me, switchLab } = useAuth();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const [statusFilter, setStatusFilter] = React.useState("");
  const [searchQuery, setSearchQuery] = React.useState("");
  const [appliedSearch, setAppliedSearch] = React.useState("");

  // Drawers
  const [createOpen, setCreateOpen] = React.useState(false);
  const [manageLab, setManageLab] = React.useState<SuperLabItem | null>(null);
  const [switchTarget, setSwitchTarget] = React.useState<SuperLabItem | null>(
    null,
  );

  // Create form state
  const [newCode, setNewCode] = React.useState("");
  const [newName, setNewName] = React.useState("");
  const [newAdminName, setNewAdminName] = React.useState("");
  const [newAdminEmail, setNewAdminEmail] = React.useState("");
  const [newAdminEmp, setNewAdminEmp] = React.useState("");
  const [newAdminPassword, setNewAdminPassword] = React.useState("");
  const [newStatus, setNewStatus] = React.useState<LabStatus>("ACTIVE");
  const [newPlan, setNewPlan] = React.useState("TRIAL_6M");
  const [newMaxUsers, setNewMaxUsers] = React.useState("50");
  const [newStorageGb, setNewStorageGb] = React.useState("50");
  const [createError, setCreateError] = React.useState<string | null>(null);

  // Manage form state
  const [editStatus, setEditStatus] = React.useState<LabStatus>("ACTIVE");
  const [editPlan, setEditPlan] = React.useState("TRIAL_6M");
  const [editMaxUsers, setEditMaxUsers] = React.useState("50");
  const [editStorageGb, setEditStorageGb] = React.useState("50");
  const [editRejectionReason, setEditRejectionReason] = React.useState("");
  const [manageError, setManageError] = React.useState<string | null>(null);

  // Switch Lab form state
  const [switchReason, setSwitchReason] = React.useState("");
  const [switchError, setSwitchError] = React.useState<string | null>(null);
  const [switching, setSwitching] = React.useState(false);

  const [feedbackBanner, setFeedbackBanner] = React.useState<string | null>(null);

  const allowed = canAccessSuperLabs(me);

  const labsQuery = useQuery({
    queryKey: ["super-labs", statusFilter, appliedSearch],
    queryFn: () =>
      apiClient.listSuperLabs({
        status: statusFilter || undefined,
        q: appliedSearch || undefined,
      }),
    enabled: allowed,
  });

  const createMutation = useMutation({
    mutationFn: () =>
      apiClient.createSuperLab({
        code: newCode.trim().toUpperCase(),
        name: newName.trim(),
        admin_full_name: newAdminName.trim(),
        admin_email: newAdminEmail.trim().toLowerCase(),
        admin_password: newAdminPassword,
        admin_employee_code: newAdminEmp.trim()
          ? newAdminEmp.trim().toUpperCase()
          : undefined,
        status: newStatus,
        plan_code: newPlan,
        max_users: Number.parseInt(newMaxUsers, 10) || 50,
        storage_quota_gb: Number.parseInt(newStorageGb, 10) || 50,
      }),
    onSuccess: (res) => {
      setCreateOpen(false);
      setNewCode("");
      setNewName("");
      setNewAdminName("");
      setNewAdminEmail("");
      setNewAdminEmp("");
      setNewAdminPassword("");
      setCreateError(null);
      setFeedbackBanner(
        `Đã khởi tạo phòng xét nghiệm ${res.lab.code} (${res.lab.name}) thành công.`,
      );
      void queryClient.invalidateQueries({ queryKey: ["super-labs"] });
    },
    onError: (err) => {
      setCreateError(
        err instanceof ApiError
          ? err.detail
          : "Không thể khởi tạo phòng xét nghiệm mới.",
      );
    },
  });

  const updateStatusMutation = useMutation({
    mutationFn: (labId: string) =>
      apiClient.updateSuperLabStatus(labId, {
        status: editStatus,
        plan_code: editPlan,
        max_users: Number.parseInt(editMaxUsers, 10) || 50,
        storage_quota_gb: Number.parseInt(editStorageGb, 10) || 50,
        rejection_reason:
          editStatus === "REJECTED" ? editRejectionReason.trim() : undefined,
      }),
    onSuccess: (updated) => {
      setManageLab(null);
      setManageError(null);
      setFeedbackBanner(
        `Đã cập nhật Lab ${updated.code} sang trạng thái ${LAB_STATUS_META[updated.status].label}.`,
      );
      void queryClient.invalidateQueries({ queryKey: ["super-labs"] });
    },
    onError: (err) => {
      setManageError(
        err instanceof ApiError
          ? err.detail
          : "Không thể cập nhật trạng thái phòng xét nghiệm.",
      );
    },
  });

  if (!allowed) {
    return (
      <AccessDeniedCard
        moduleCode="ACC-001 (/super/labs)"
        requiredPermission="SUPER_ADMIN"
        reason="Cổng Quản trị Thương mại & Đa Lab chỉ dành riêng cho tài khoản Quản trị Hệ thống (SUPER_ADMIN)."
      />
    );
  }

  const openManageDrawer = (lab: SuperLabItem) => {
    setManageLab(lab);
    setEditStatus(lab.status === "PENDING" ? "ACTIVE" : lab.status);
    setEditPlan(lab.plan_code);
    setEditMaxUsers(String(lab.max_users));
    setEditStorageGb(String(lab.storage_quota_gb));
    setEditRejectionReason(lab.rejection_reason ?? "");
    setManageError(null);
  };

  const openSwitchDrawer = (lab: SuperLabItem) => {
    setSwitchTarget(lab);
    setSwitchReason("Hỗ trợ kỹ thuật & kiểm định cấu hình Lab");
    setSwitchError(null);
  };

  const resetFilters = () => {
    setStatusFilter("");
    setSearchQuery("");
    setAppliedSearch("");
  };

  const handleConfirmSwitch = async (
    event: React.FormEvent<HTMLFormElement>,
  ) => {
    event.preventDefault();
    if (!switchTarget) return;
    if (switchReason.trim().length < 3) {
      setSwitchError("Vui lòng nhập lý do chuyển Lab tối thiểu 3 ký tự.");
      return;
    }
    setSwitching(true);
    setSwitchError(null);
    try {
      await switchLab(switchTarget.id, switchReason.trim());
      setSwitchTarget(null);
      navigate("/dashboard");
    } catch (err) {
      setSwitchError(
        err instanceof ApiError
          ? err.detail
          : "Không thể chuyển ngữ cảnh vào Lab.",
      );
    } finally {
      setSwitching(false);
    }
  };

  const labs = labsQuery.data?.labs ?? [];
  const activeCount = labs.filter((l) => l.status === "ACTIVE").length;
  const pendingCount = labs.filter((l) => l.status === "PENDING").length;
  const suspendedCount = labs.filter((l) => l.status === "SUSPENDED").length;
  const totalUsers = labs.reduce((acc, l) => acc + l.active_users_count, 0);

  return (
    <div className="space-y-4">
      {/* Page header */}
      <div className="flex flex-col gap-3 border-b border-border pb-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-lg font-bold tracking-tight text-foreground">
              Quản trị Đa Lab & Cổng Thương mại
            </h1>
            <Badge variant="super">SUPER_ADMIN · ACC-001</Badge>
          </div>
          <p className="mt-1 text-xs text-muted-foreground">
            Phê duyệt vòng đời Lab (LAB-01..05), giới hạn tài khoản/lưu trữ S3 và
            chuyển ngữ cảnh kiểm toán qua Super Lab Switcher.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => void labsQuery.refetch()}
            disabled={labsQuery.isFetching}
          >
            <RefreshCw
              className={labsQuery.isFetching ? "size-3.5 animate-spin" : "size-3.5"}
              aria-hidden="true"
            />
            <span>Làm mới</span>
          </Button>
          <Button
            type="button"
            size="sm"
            onClick={() => {
              setCreateError(null);
              setCreateOpen(true);
            }}
            data-testid="super-create-lab-btn"
          >
            <Plus className="size-3.5" aria-hidden="true" />
            <span>Tạo Lab mới</span>
          </Button>
        </div>
      </div>

      {feedbackBanner ? (
        <Alert variant="success" role="status" aria-live="polite">
          <Building2 aria-hidden="true" />
          <AlertTitle>Cập nhật thành công</AlertTitle>
          <AlertDescription>{feedbackBanner}</AlertDescription>
        </Alert>
      ) : null}

      <SiteComplianceToggleCard />

      {/* Compact KPI bar */}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-5">
        <Card>
          <CardHeader className="py-3">
            <div className="text-[11px] font-medium text-muted-foreground">
              Tổng số Lab
            </div>
            <CardTitle className="font-mono text-xl tabular-nums">
              {labs.length}
            </CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader className="py-3">
            <div className="text-[11px] font-medium text-muted-foreground">
              Đang hoạt động (LAB-04)
            </div>
            <CardTitle className="font-mono text-xl tabular-nums text-success">
              {activeCount}
            </CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader className="py-3">
            <div className="text-[11px] font-medium text-muted-foreground">
              Chờ duyệt (LAB-01)
            </div>
            <CardTitle className="font-mono text-xl tabular-nums text-warning">
              {pendingCount}
            </CardTitle>
          </CardHeader>
        </Card>
        <Card>
          <CardHeader className="py-3">
            <div className="text-[11px] font-medium text-muted-foreground">
              Tạm ngưng (LAB-05)
            </div>
            <CardTitle className="font-mono text-xl tabular-nums text-destructive">
              {suspendedCount}
            </CardTitle>
          </CardHeader>
        </Card>
        <Card className="col-span-2 lg:col-span-1">
          <CardHeader className="py-3">
            <div className="text-[11px] font-medium text-muted-foreground">
              Nhân sự hoạt động
            </div>
            <CardTitle className="font-mono text-xl tabular-nums text-primary">
              {totalUsers}
            </CardTitle>
          </CardHeader>
        </Card>
      </div>

      {/* Filter bar */}
      <Card>
        <CardContent className="pt-4">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              setAppliedSearch(searchQuery.trim());
            }}
            className="flex flex-col gap-2.5 sm:flex-row sm:items-end"
          >
            <div className="flex-1 space-y-1">
              <Label htmlFor="super-search" className="text-xs">
                Tìm theo mã Lab hoặc tên phòng xét nghiệm
              </Label>
              <div className="relative">
                <Search
                  className="pointer-events-none absolute left-2.5 top-2.5 size-4 text-muted-foreground"
                  aria-hidden="true"
                />
                <Input
                  id="super-search"
                  placeholder="Ví dụ: LAB-A, BV Da khoa…"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  className="pl-8"
                />
              </div>
            </div>
            <div className="w-full space-y-1 sm:w-48">
              <Label htmlFor="super-status-filter" className="text-xs">
                Trạng thái Lab
              </Label>
              <Select
                id="super-status-filter"
                value={statusFilter}
                onChange={(e) => setStatusFilter(e.target.value)}
              >
                <option value="">Tất cả trạng thái</option>
                <option value="PENDING">LAB-01 · Chờ duyệt</option>
                <option value="APPROVED">LAB-02 · Đã duyệt</option>
                <option value="ACTIVE">LAB-04 · Hoạt động</option>
                <option value="SUSPENDED">LAB-05 · Tạm ngưng</option>
                <option value="REJECTED">LAB-03 · Từ chối</option>
              </Select>
            </div>
            <Button type="submit" size="sm" variant="outline" className="h-9">
              Lọc danh sách
            </Button>
          </form>
        </CardContent>
      </Card>

      {/* Labs table */}
      <div className="sr-only" role="status" aria-live="polite">
        {labsQuery.isFetching ? "Đang tải danh sách phòng xét nghiệm…" : ""}
      </div>

      {labsQuery.isError ? (
        <Alert variant="destructive">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>Không tải được danh sách Lab</AlertTitle>
          <AlertDescription>
            {labsQuery.error instanceof ApiError
              ? labsQuery.error.detail
              : "Lỗi kết nối máy chủ."}
          </AlertDescription>
        </Alert>
      ) : null}

      <div
        className="clinical-table-wrap"
        role="region"
        tabIndex={0}
        aria-label="Bảng danh sách phòng xét nghiệm"
        aria-busy={labsQuery.isFetching}
      >
        <table className="clinical-table">
          <caption className="sr-only">Danh sách các phòng xét nghiệm và trạng thái vận hành</caption>
          <thead>
            <tr>
              <th scope="col">Mã Lab</th>
              <th scope="col">Tên Phòng Xét nghiệm</th>
              <th scope="col">Trạng thái</th>
              <th scope="col">Gói thuê bao</th>
              <th scope="col" className="num-col">Nhân sự</th>
              <th scope="col" className="num-col">Hạn mức S3</th>
              <th scope="col" className="num-col">Hết hạn</th>
              <th scope="col" className="num-col">Thao tác</th>
            </tr>
          </thead>
          <tbody>
            {labsQuery.isPending ? (
              <tr>
                <td
                  colSpan={8}
                  className="py-8 text-center text-xs text-muted-foreground"
                >
                  Đang tải danh sách phòng xét nghiệm…
                </td>
              </tr>
            ) : labs.length === 0 ? (
              <tr>
                <td
                  colSpan={8}
                  className="py-8 text-center text-xs text-muted-foreground"
                >
                  {statusFilter || appliedSearch ? (
                    <span className="inline-flex flex-col items-center gap-2">
                      <span>Không có phòng xét nghiệm nào khớp điều kiện lọc.</span>
                      <Button type="button" variant="outline" size="sm" onClick={resetFilters}>
                        Đặt lại bộ lọc
                      </Button>
                    </span>
                  ) : (
                    "Chưa có phòng xét nghiệm nào trong hệ thống."
                  )}
                </td>
              </tr>
            ) : (
              labs.map((lab) => {
                const stMeta = LAB_STATUS_META[lab.status];
                const isSystem = lab.code === "SYSTEM";
                return (
                  <tr key={lab.id} data-testid={`super-lab-row-${lab.code}`}>
                    <td className="font-mono font-semibold text-foreground">
                      {lab.code}
                    </td>
                    <td>
                      <div className="font-medium text-foreground">
                        {lab.name}
                      </div>
                      {lab.rejection_reason ? (
                        <div className="text-[11px] text-destructive">
                          Lý do: {lab.rejection_reason}
                        </div>
                      ) : null}
                    </td>
                    <td>
                      <Badge variant={stMeta.variant}>
                        {lab.lab_code} · {stMeta.label}
                      </Badge>
                    </td>
                    <td className="font-mono text-xs text-muted-foreground">
                      {lab.plan_code}
                    </td>
                    <td className="num-col">
                      <span className="font-semibold text-foreground">
                        {lab.active_users_count}
                      </span>
                      <span className="text-muted-foreground">
                        {" "}
                        / {lab.max_users}
                      </span>
                    </td>
                    <td className="num-col">{lab.storage_quota_gb} GB</td>
                    <td className="num-col text-muted-foreground">
                      {formatDate(lab.expires_at)}
                    </td>
                    <td className="num-col">
                      <div className="inline-flex items-center justify-end gap-1.5">
                        {!isSystem ? (
                          <>
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              onClick={() => openManageDrawer(lab)}
                              data-testid={`manage-lab-${lab.code}`}
                            >
                              <Settings className="size-3.5" aria-hidden="true" />
                              <span>Quản lý</span>
                            </Button>
                            <Button
                              type="button"
                              variant="super"
                              size="sm"
                              onClick={() => openSwitchDrawer(lab)}
                              data-testid={`switch-lab-${lab.code}`}
                            >
                              <ArrowRightLeft
                                className="size-3.5"
                                aria-hidden="true"
                              />
                              <span>Vào Lab</span>
                            </Button>
                          </>
                        ) : (
                          <Badge variant="super">Platform Root</Badge>
                        )}
                      </div>
                    </td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>

      {/* RightDrawer 720px: Tạo Lab mới */}
      <RightDrawer
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        size="lg"
        title="Khởi tạo Phòng Xét nghiệm mới"
        description="Tạo đồng bộ Lab và tài khoản Quản trị Lab (ACC-002) trên Supabase Auth + PostgreSQL."
        badge={<Badge variant="super">POST /super/labs</Badge>}
        footer={
          <>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setCreateOpen(false)}
              disabled={createMutation.isPending}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              form="super-create-lab-form"
              size="sm"
              disabled={createMutation.isPending}
              data-testid="super-create-lab-submit"
            >
              {createMutation.isPending ? (
                <>
                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  <span>Đang khởi tạo…</span>
                </>
              ) : (
                <span>Khởi tạo Lab</span>
              )}
            </Button>
          </>
        }
      >
        <form
          id="super-create-lab-form"
          onSubmit={(e) => {
            e.preventDefault();
            setCreateError(null);
            createMutation.mutate();
          }}
          className="space-y-4"
        >
          {createError ? (
            <Alert variant="destructive" aria-live="assertive">
              <AlertCircle aria-hidden="true" />
              <AlertDescription>{createError}</AlertDescription>
            </Alert>
          ) : null}

          <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-3">
            <div className="space-y-1.5">
              <Label htmlFor="create-lab-code">Mã Lab *</Label>
              <Input
                id="create-lab-code"
                required
                placeholder="LAB-C"
                value={newCode}
                onChange={(e) => setNewCode(e.target.value.toUpperCase())}
                className="font-mono uppercase"
              />
            </div>
            <div className="space-y-1.5 sm:col-span-2">
              <Label htmlFor="create-lab-name">Tên Phòng Xét nghiệm *</Label>
              <Input
                id="create-lab-name"
                required
                placeholder="Khoa Xét nghiệm — BV Đa khoa C"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-4">
            <div className="space-y-1.5">
              <Label htmlFor="create-lab-status">Trạng thái ban đầu</Label>
              <Select
                id="create-lab-status"
                value={newStatus}
                onChange={(e) => setNewStatus(e.target.value as LabStatus)}
              >
                <option value="ACTIVE">LAB-04 · ACTIVE</option>
                <option value="PENDING">LAB-01 · PENDING</option>
                <option value="APPROVED">LAB-02 · APPROVED</option>
              </Select>
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="create-lab-plan">Gói thuê bao</Label>
              <Select
                id="create-lab-plan"
                value={newPlan}
                onChange={(e) => setNewPlan(e.target.value)}
              >
                {PLAN_OPTIONS.map((p) => (
                  <option key={p.code} value={p.code}>
                    {p.label}
                  </option>
                ))}
              </Select>
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="create-lab-max-users">Tối đa tài khoản</Label>
              <Input
                id="create-lab-max-users"
                type="number"
                min={1}
                max={1000}
                value={newMaxUsers}
                onChange={(e) => setNewMaxUsers(e.target.value)}
                className="tabular-nums"
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="create-lab-quota">Hạn mức S3 (GB)</Label>
              <Input
                id="create-lab-quota"
                type="number"
                min={1}
                max={10000}
                value={newStorageGb}
                onChange={(e) => setNewStorageGb(e.target.value)}
                className="tabular-nums"
              />
            </div>
          </div>

          <div className="border-t border-border pt-3.5">
            <p className="mb-3 text-xs font-semibold text-foreground">
              Tài khoản Quản trị Lab chủ sở hữu (LAB_ADMIN · 1-to-1)
            </p>
            <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="create-owner-name">Họ tên Quản trị Lab *</Label>
                <Input
                  id="create-owner-name"
                  required
                  placeholder="Quản trị Lab C"
                  value={newAdminName}
                  onChange={(e) => setNewAdminName(e.target.value)}
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="create-owner-emp">Mã nhân viên</Label>
                <Input
                  id="create-owner-emp"
                  placeholder="LABC-ADM (tự sinh nếu trống)"
                  value={newAdminEmp}
                  onChange={(e) => setNewAdminEmp(e.target.value.toUpperCase())}
                  className="font-mono uppercase"
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="create-owner-email">Email đăng nhập *</Label>
                <Input
                  id="create-owner-email"
                  type="email"
                  required
                  placeholder="admin.c@vietqora.local"
                  value={newAdminEmail}
                  onChange={(e) => setNewAdminEmail(e.target.value)}
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="create-owner-pwd">Mật khẩu khởi tạo *</Label>
                <Input
                  id="create-owner-pwd"
                  type="password"
                  required
                  minLength={8}
                  placeholder="Tối thiểu 8 ký tự"
                  value={newAdminPassword}
                  onChange={(e) => setNewAdminPassword(e.target.value)}
                />
              </div>
            </div>
          </div>
        </form>
      </RightDrawer>

      {/* RightDrawer 480px: Duyệt / Đổi trạng thái & Gói thuê bao */}
      <RightDrawer
        open={Boolean(manageLab)}
        onClose={() => setManageLab(null)}
        size="sm"
        title={
          manageLab ? `Quản lý Lab ${manageLab.code}` : "Quản lý trạng thái Lab"
        }
        description={manageLab?.name}
        badge={
          manageLab ? (
            <Badge variant={LAB_STATUS_META[manageLab.status].variant}>
              {manageLab.lab_code}
            </Badge>
          ) : null
        }
        footer={
          <>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setManageLab(null)}
              disabled={updateStatusMutation.isPending}
            >
              Đóng
            </Button>
            <Button
              type="submit"
              form="super-manage-lab-form"
              size="sm"
              disabled={updateStatusMutation.isPending || !manageLab}
              data-testid="super-manage-lab-submit"
            >
              {updateStatusMutation.isPending ? (
                <>
                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  <span>Đang lưu…</span>
                </>
              ) : (
                <span>Lưu thay đổi</span>
              )}
            </Button>
          </>
        }
      >
        {manageLab ? (
          <form
            id="super-manage-lab-form"
            onSubmit={(e) => {
              e.preventDefault();
              setManageError(null);
              updateStatusMutation.mutate(manageLab.id);
            }}
            className="space-y-4"
          >
            {manageError ? (
              <Alert variant="destructive" aria-live="assertive">
                <AlertCircle aria-hidden="true" />
                <AlertDescription>{manageError}</AlertDescription>
              </Alert>
            ) : null}

            <div className="space-y-1.5">
              <Label htmlFor="edit-lab-status">Trạng thái vòng đời Lab</Label>
              <Select
                id="edit-lab-status"
                value={editStatus}
                onChange={(e) => setEditStatus(e.target.value as LabStatus)}
              >
                <option value="PENDING">LAB-01 · PENDING (Chờ duyệt)</option>
                <option value="APPROVED">LAB-02 · APPROVED (Đã duyệt)</option>
                <option value="ACTIVE">LAB-04 · ACTIVE (Hoạt động)</option>
                <option value="SUSPENDED">LAB-05 · SUSPENDED (Tạm ngưng)</option>
                <option value="REJECTED">LAB-03 · REJECTED (Từ chối)</option>
              </Select>
            </div>

            {editStatus === "REJECTED" ? (
              <div className="space-y-1.5">
                <Label htmlFor="edit-rejection-reason">
                  Lý do từ chối hồ sơ *
                </Label>
                <Textarea
                  id="edit-rejection-reason"
                  required
                  placeholder="Nhập lý do từ chối phê duyệt Lab…"
                  value={editRejectionReason}
                  onChange={(e) => setEditRejectionReason(e.target.value)}
                />
              </div>
            ) : null}

            <div className="space-y-1.5">
              <Label htmlFor="edit-lab-plan">Gói thuê bao</Label>
              <Select
                id="edit-lab-plan"
                value={editPlan}
                onChange={(e) => setEditPlan(e.target.value)}
              >
                {PLAN_OPTIONS.map((p) => (
                  <option key={p.code} value={p.code}>
                    {p.label}
                  </option>
                ))}
              </Select>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <Label htmlFor="edit-max-users">Tối đa tài khoản</Label>
                <Input
                  id="edit-max-users"
                  type="number"
                  min={1}
                  value={editMaxUsers}
                  onChange={(e) => setEditMaxUsers(e.target.value)}
                  className="tabular-nums"
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="edit-storage-gb">Hạn mức S3 (GB)</Label>
                <Input
                  id="edit-storage-gb"
                  type="number"
                  min={1}
                  value={editStorageGb}
                  onChange={(e) => setEditStorageGb(e.target.value)}
                  className="tabular-nums"
                />
              </div>
            </div>
          </form>
        ) : null}
      </RightDrawer>

      {/* RightDrawer 480px: Super Lab Switcher (ghi vết super_lab_sessions) */}
      <RightDrawer
        open={Boolean(switchTarget)}
        onClose={() => setSwitchTarget(null)}
        size="sm"
        title={
          switchTarget
            ? `Vào ngữ cảnh Lab ${switchTarget.code}`
            : "Chuyển ngữ cảnh Lab"
        }
        description={switchTarget?.name}
        badge={<Badge variant="super">Super Lab Switcher</Badge>}
        footer={
          <>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setSwitchTarget(null)}
              disabled={switching}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              form="super-switch-lab-form"
              variant="super"
              size="sm"
              disabled={switching}
              data-testid="confirm-switch-lab-btn"
            >
              {switching ? (
                <>
                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  <span>Đang chuyển ngữ cảnh…</span>
                </>
              ) : (
                <>
                  <ArrowRightLeft className="size-3.5" aria-hidden="true" />
                  <span>Xác nhận vào Lab</span>
                </>
              )}
            </Button>
          </>
        }
      >
        <form
          id="super-switch-lab-form"
          onSubmit={handleConfirmSwitch}
          className="space-y-4"
        >
          <Alert variant="super">
            <AlertCircle aria-hidden="true" />
            <AlertTitle>Phiên kiểm toán Super Admin</AlertTitle>
            <AlertDescription>
              Mọi thao tác sau khi vào Lab sẽ được gắn cờ{" "}
              <code className="font-mono">actor_is_super = true</code> trong Nhật
              ký Kiểm toán và hiển thị thanh tím ghim trên cùng.
            </AlertDescription>
          </Alert>

          {switchError ? (
            <Alert variant="destructive" aria-live="assertive">
              <AlertCircle aria-hidden="true" />
              <AlertDescription>{switchError}</AlertDescription>
            </Alert>
          ) : null}

          <div className="space-y-1.5">
            <Label htmlFor="switch-lab-reason">
              Lý do truy cập kiểm toán (bắt buộc) *
            </Label>
            <Textarea
              id="switch-lab-reason"
              required
              minLength={3}
              placeholder="Ví dụ: Hỗ trợ cấu hình phân quyền nhân sự theo yêu cầu Lab…"
              value={switchReason}
              onChange={(e) => setSwitchReason(e.target.value)}
            />
          </div>
        </form>
      </RightDrawer>
    </div>
  );
}
