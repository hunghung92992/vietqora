import { canEditPage } from "../../lib/page-permissions.ts";
import type { MeResponse, RoleCode } from "@/lib/types";
import type { CalendarPermissions } from "./types";

const CONFIG_ROLES = new Set<RoleCode>(["SUPER_ADMIN", "LAB_ADMIN", "TRUONG_KHOA", "QA"]);
const APPROVAL_ROLES = new Set<RoleCode>(["SUPER_ADMIN", "LAB_ADMIN", "TRUONG_KHOA"]);

export function getCalendarPermissions(me: MeResponse | null): CalendarPermissions {
  const role = me?.role ?? "VIEWER";
  const active = Boolean(me?.user.is_active);
  const isViewer = role === "VIEWER";
  const canWrite = Boolean(me && active && !isViewer && canEditPage(me, "calendar"));
  return {
    role,
    canWrite,
    canConfigure: canWrite && CONFIG_ROLES.has(role),
    canApprovePlan: canWrite && APPROVAL_ROLES.has(role),
    isViewer,
  };
}
