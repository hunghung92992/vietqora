import { getEffectivePageAccess } from "../../lib/page-permissions.ts";
import type { MeResponse } from "@/lib/types";

export function isIso2429Enabled(me: MeResponse | null): boolean {
  if (!me) return false;
  if (me.role === "SUPER_ADMIN") return true;
  if (getEffectivePageAccess(me, "iso-2429") === "NONE") return false;
  return me.tenant.enabled_modules.includes("MOD-004");
}

export function isLevel1Manager(me: MeResponse | null): boolean {
  if (!me) return false;
  const pageAccess = getEffectivePageAccess(me, "iso-2429");
  if (pageAccess === "NONE" || pageAccess === "VIEW") return false;
  return (
    me.role === "SUPER_ADMIN" ||
    me.role === "LAB_ADMIN" ||
    me.role === "TRUONG_KHOA" ||
    me.role === "QA"
  );
}

export function isForcedInspectorView(me: MeResponse | null): boolean {
  return !me || me.role === "VIEWER" || getEffectivePageAccess(me, "iso-2429") === "VIEW";
}

export function canEditChapter(
  me: MeResponse | null,
  chapterNo: number,
  cabinetStatus: "OPEN" | "LOCKED",
  inspectorView: boolean,
): boolean {
  if (!me || inspectorView || cabinetStatus === "LOCKED" || me.role === "VIEWER") {
    return false;
  }
  const pageAccess = getEffectivePageAccess(me, "iso-2429");
  if (pageAccess === "NONE" || pageAccess === "VIEW") return false;
  if (pageAccess === "EDIT") return true;
  if (isLevel1Manager(me)) return true;
  return me.scoped_permissions.iso2429_chapters.includes(chapterNo);
}

export function canLockCabinet(me: MeResponse | null, inspectorView: boolean): boolean {
  if (!me || inspectorView) return false;
  return (
    me.role === "SUPER_ADMIN" ||
    me.role === "LAB_ADMIN" ||
    me.role === "TRUONG_KHOA"
  );
}

export function canReopenCabinet(me: MeResponse | null, inspectorView: boolean): boolean {
  if (!me || inspectorView || me.role === "VIEWER") return false;
  if (me.role === "SUPER_ADMIN") return true;
  return me.permission_flags.includes("REOPEN_LOCKED_PERIOD");
}

export function canImportXlsx(
  me: MeResponse | null,
  cabinetStatus: "OPEN" | "LOCKED",
  inspectorView: boolean,
): boolean {
  return !inspectorView && cabinetStatus === "OPEN" && isLevel1Manager(me);
}

export function canViewPersonnel(me: MeResponse | null): boolean {
  return Boolean(me && me.role !== "VIEWER");
}

export function canManagePersonnel(me: MeResponse | null, inspectorView: boolean): boolean {
  return !inspectorView && isLevel1Manager(me);
}
