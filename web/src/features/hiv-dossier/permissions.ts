import type { MeResponse } from "../../lib/types";

export function hasHivDossierAccess(me: MeResponse | null): boolean {
  if (!me) return false;
  if (me.role === "SUPER_ADMIN") return true;
  const mods = me.tenant.enabled_modules ?? [];
  return mods.includes("MOD-004") || mods.includes("DOCUMENTS");
}

export function canEditHivDossier(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER") return false;
  if (
    me.role === "SUPER_ADMIN" ||
    me.role === "LAB_ADMIN" ||
    me.role === "TRUONG_KHOA" ||
    me.role === "QA"
  ) {
    return true;
  }
  return (me.scoped_permissions?.iso2429_chapters?.length ?? 0) > 0;
}

export function canReopenHivCabinet(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER") return false;
  if (me.role === "SUPER_ADMIN") return true;
  return me.permission_flags.includes("REOPEN_LOCKED_PERIOD");
}
