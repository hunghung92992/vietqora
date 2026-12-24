import { getEffectivePageAccess } from "../../lib/page-permissions.ts";
import type { MeResponse } from "@/lib/types";
import type { DocumentStatus } from "./types";

export function isDocumentsEnabled(me: MeResponse | null): boolean {
  if (!me) return false;
  if (me.role === "SUPER_ADMIN") return true;
  if (getEffectivePageAccess(me, "documents") === "NONE") return false;
  return (
    me.tenant.enabled_modules.includes("DOCUMENTS") ||
    me.tenant.enabled_modules.includes("MOD-004")
  );
}

export function canEditDocuments(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER") return false;
  const pageAccess = getEffectivePageAccess(me, "documents");
  if (pageAccess === "NONE" || pageAccess === "VIEW") return false;
  if (pageAccess === "EDIT") return true;
  if (
    me.role === "SUPER_ADMIN" ||
    me.role === "LAB_ADMIN" ||
    me.role === "TRUONG_KHOA" ||
    me.role === "QA"
  ) {
    return true;
  }
  return Boolean(me.scoped_permissions.documents_editor);
}

export function canViewAckReport(me: MeResponse | null): boolean {
  return canEditDocuments(me);
}

export function canAckDocument(me: MeResponse | null, status: DocumentStatus): boolean {
  return Boolean(me && status === "ACTIVE");
}

export function canCreateNewVersion(me: MeResponse | null, status: DocumentStatus): boolean {
  return canEditDocuments(me) && status === "ACTIVE";
}

export function canReindexDocument(me: MeResponse | null, status: DocumentStatus): boolean {
  return canEditDocuments(me) && status === "ACTIVE";
}
