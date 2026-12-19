import { isSimplifiedRole } from "@/lib/navigation";
import type { MeResponse, RoleCode } from "@/lib/types";
import type { DossierStatus, ValidationPermissions } from "./types";

const APPROVAL_ROLES = new Set<RoleCode>([
  "SUPER_ADMIN",
  "LAB_ADMIN",
  "TRUONG_KHOA",
  "QA",
]);

/**
 * Phân quyền 3 lớp đồng bộ tuyệt đối với `crates/vietqora-api/src/routes/validation/guard.rs`
 * và quy chuẩn tối giản giao diện `CLAUDE.md §2.5`:
 * - `canWrite`: mọi tài khoản hoạt động trừ `VIEWER`.
 * - `canApproveOrLock`: `!isViewer && hasFlag("APPROVE_VALIDATION_DOSSIER")`.
 * - `canReopen`: `!isViewer && mayApproveRole && hasFlag("REOPEN_LOCKED_PERIOD")`.
 */
export function getValidationPermissions(me: MeResponse | null): ValidationPermissions {
  const role: RoleCode = me?.role ?? "VIEWER";
  const isViewer = role === "VIEWER";
  const isSimplified = isSimplifiedRole(role);
  const active = Boolean(me?.user.is_active);
  const flags = me?.permission_flags ?? [];

  const canWrite = Boolean(me && !isViewer && active);
  const isAdmin = role === "SUPER_ADMIN" || role === "LAB_ADMIN";
  const canApproveOrLock = canWrite && (isAdmin || flags.includes("APPROVE_VALIDATION_DOSSIER"));
  const canReopen =
    canWrite && APPROVAL_ROLES.has(role) && (isAdmin || flags.includes("REOPEN_LOCKED_PERIOD"));
  const canEditGuides =
    canWrite &&
    (APPROVAL_ROLES.has(role) ||
      Boolean(me?.scoped_permissions?.validation_guide_editor));

  return {
    role,
    isViewer,
    isSimplified,
    canWrite,
    canApproveOrLock,
    canReopen,
    canEditGuides,
    flags,
  };
}

export function isDossierEditableStatus(status: DossierStatus | null | undefined): boolean {
  return status === "DRAFT" || status === "REVIEW";
}
