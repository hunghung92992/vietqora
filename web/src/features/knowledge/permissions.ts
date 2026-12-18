import type { MeResponse, RoleCode } from "@/lib/types";
import type { ModuleCode } from "./types";
export function canEditModule(me: MeResponse | null, moduleCode: ModuleCode): boolean {
  if (!me || me.role === "VIEWER") return false;
  if (me.role === "SUPER_ADMIN" || me.role === "LAB_ADMIN") return true;
  if (me.role !== "QA" && me.role !== "LAB_STAFF") return false;
  return me.scoped_permissions.knowledge_mods.includes(moduleCode);
}
export function canEditItem(me: MeResponse | null, item: {
    tenant_id: string | null;
    module_code: ModuleCode;
}): boolean {
    if (item.tenant_id === null) return me?.role === "SUPER_ADMIN";
    return canEditModule(me, item.module_code);
}
export function canViewLabCmeSummary(me: MeResponse | null): boolean {
    return Boolean(me && ["SUPER_ADMIN", "LAB_ADMIN", "TRUONG_KHOA", "QA"].includes(me.role));
}
export function canPractice(me: MeResponse | null): boolean {
    return Boolean(me?.user.is_active && (me.role === "SUPER_ADMIN" || me.tenant.status === "ACTIVE"));
}
export function isSimplified(role: RoleCode | null | undefined): boolean {
    return role === "LAB_STAFF" || role === "VIEWER";
}
