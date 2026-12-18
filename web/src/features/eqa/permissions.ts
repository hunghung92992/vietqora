import type { MeResponse, RoleCode } from "@/lib/types";
import type { EqaPermissions } from "./types";

const APPROVAL_ROLES = new Set<RoleCode>([
  "SUPER_ADMIN",
  "LAB_ADMIN",
  "TRUONG_KHOA",
  "QA",
]);

export function getEqaPermissions(me: MeResponse | null): EqaPermissions {
  const role = me?.role ?? "VIEWER";
  const isViewer = role === "VIEWER";
  const active = Boolean(me?.user.is_active);
  const canWrite = Boolean(me && !isViewer && active);
  const canApproveOrVoid = canWrite && APPROVAL_ROLES.has(role);
  const canReopen =
    canApproveOrVoid &&
    (role === "SUPER_ADMIN" ||
      role === "LAB_ADMIN" ||
      Boolean(me?.permission_flags.includes("REOPEN_LOCKED_PERIOD")));

  return {
    role,
    canManagePrograms: canWrite && APPROVAL_ROLES.has(role),
    canAssign: canWrite && APPROVAL_ROLES.has(role),
    canWriteResults: canWrite,
    canApproveOrVoid,
    canReopen,
    isViewer,
    flags: me?.permission_flags ?? [],
  };
}
