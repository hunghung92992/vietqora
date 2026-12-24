import { canEditPage, getEffectivePageAccess } from "../../lib/page-permissions.ts";
import type { MeResponse } from "../../lib/types";

export function hasHivDossierAccess(me: MeResponse | null): boolean {
  if (!me) return false;
  if (me.role === "SUPER_ADMIN") return true;
  if (getEffectivePageAccess(me, "hiv-dossier") === "NONE") return false;
  const mods = me.tenant.enabled_modules ?? [];
  return mods.includes("MOD-004") || mods.includes("DOCUMENTS");
}

export function canManageHivCabinet(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER" || !canEditPage(me, "hiv-dossier")) return false;
  return (
    me.role === "SUPER_ADMIN" ||
    me.role === "LAB_ADMIN" ||
    me.role === "TRUONG_KHOA" ||
    me.role === "QA"
  );
}

export function canEditHivDrawer(me: MeResponse | null, drawerNo: number): boolean {
  if (!me || me.role === "VIEWER") return false;
  const pageAccess = getEffectivePageAccess(me, "hiv-dossier");
  if (pageAccess === "NONE" || pageAccess === "VIEW") return false;
  if (pageAccess === "EDIT") return true;
  if (canManageHivCabinet(me)) return true;
  return (me.scoped_permissions?.hiv_drawers ?? []).includes(drawerNo);
}

export function canEditHivDossier(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER") return false;
  const pageAccess = getEffectivePageAccess(me, "hiv-dossier");
  if (pageAccess === "NONE" || pageAccess === "VIEW") return false;
  if (pageAccess === "EDIT") return true;
  if (canManageHivCabinet(me)) return true;
  return (me.scoped_permissions?.hiv_drawers?.length ?? 0) > 0;
}

export function canReopenHivCabinet(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER" || !canEditPage(me, "hiv-dossier")) return false;
  if (me.role === "SUPER_ADMIN") return true;
  return me.permission_flags.includes("REOPEN_LOCKED_PERIOD");
}
