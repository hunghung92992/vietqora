import type { MeResponse } from "@/lib/types";
import type { EdgeCommandType, LisBridgePermissions } from "./types";

const ADMIN_ROLES = new Set(["SUPER_ADMIN", "LAB_ADMIN", "QA", "TRUONG_KHOA"]);

export function getLisBridgePermissions(me: MeResponse | null): LisBridgePermissions {
  const role = me?.role ?? "VIEWER";
  const canAdminister = ADMIN_ROLES.has(role);
  const canOperate = canAdminister || role === "LAB_STAFF";
  const canManageSandbox =
    canAdminister || Boolean(me?.permission_flags.includes("MANAGE_LIS_BRIDGE_SANDBOX"));
  return {
    role,
    canAdminister,
    canOperate,
    canReplay: canOperate,
    canEditMappings: canManageSandbox,
    canProcessQuarantine: canOperate,
  };
}

export function canCreateCommand(
  permissions: LisBridgePermissions,
  command: EdgeCommandType,
): boolean {
  return permissions.canAdminister || (permissions.canReplay && command === "REPLAY_ARCHIVE");
}

export function statusLabel(status: string): string {
  const labels: Record<string, string> = {
    ACTIVE: "Đang hoạt động",
    OFFLINE: "Ngoại tuyến",
    REVOKED: "Đã thu hồi",
    PENDING: "Chờ xử lý",
    DISPATCHED: "Đã gửi",
    SUCCEEDED: "Thành công",
    FAILED: "Thất bại",
    CAPTURED: "Đã thu nhận",
    PARSED: "Đã giải mã",
    PARSE_FAILED: "Giải mã lỗi",
    SYNCED: "Đã đồng bộ",
  };
  return labels[status] ?? status;
}

export function errorMessage(error: unknown, fallback: string): string {
  if (error instanceof Error && error.message.trim()) return error.message;
  return fallback;
}
