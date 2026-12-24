import type { MeResponse, PageAccessLevel, RoleCode } from "./types";

export type PageKey =
  | "dashboard"
  | "catalogs"
  | "iqc"
  | "eqa"
  | "validation"
  | "capa"
  | "iso-2429"
  | "hiv-dossier"
  | "documents"
  | "equipment-inventory"
  | "lis-bridge"
  | "calendar"
  | "reports"
  | "audit-logs"
  | "slides"
  | "test-library"
  | "3d-simulation"
  | "regulations"
  | "news"
  | "articles";

export interface PagePermissionItem {
  key: PageKey;
  label: string;
  route: string;
  moduleCode: string;
  /** Trang không mở cho vai trò VIEWER dù cấu hình ở mức VIEW. */
  blockViewerView?: boolean;
}

export interface PagePermissionGroup {
  id: string;
  label: string;
  items: PagePermissionItem[];
}

export const PAGE_PERMISSION_GROUPS: PagePermissionGroup[] = [
  {
    id: "overview",
    label: "1. Tổng quan",
    items: [
      { key: "dashboard", label: "Tổng quan vận hành", route: "/dashboard", moduleCode: "MOD-001" },
    ],
  },
  {
    id: "qc",
    label: "2. Nội – Ngoại kiểm",
    items: [
      { key: "catalogs", label: "Danh mục XN & Lô QC", route: "/catalogs", moduleCode: "MOD-003-CAT" },
      { key: "iqc", label: "Nội kiểm IQC", route: "/iqc", moduleCode: "MOD-003" },
      { key: "eqa", label: "Ngoại kiểm EQA", route: "/eqa", moduleCode: "MOD-011" },
    ],
  },
  {
    id: "qms",
    label: "3. QL Chất lượng",
    items: [
      { key: "validation", label: "Xác nhận Phương pháp", route: "/validation", moduleCode: "MOD-002" },
      { key: "capa", label: "Sự cố & SKPH / CAPA", route: "/capa", moduleCode: "MOD-011" },
      { key: "iso-2429", label: "Tủ Hồ sơ 2429-BYT", route: "/iso-2429", moduleCode: "MOD-004" },
      { key: "hiv-dossier", label: "Tủ Hồ sơ Khẳng định HIV", route: "/hiv-dossier", moduleCode: "MOD-004-HIV" },
      { key: "documents", label: "Tài liệu & SOP", route: "/documents", moduleCode: "DOC" },
    ],
  },
  {
    id: "operations",
    label: "4. Vận hành Lab",
    items: [
      { key: "equipment-inventory", label: "Thiết Bị & Kho Vật Tư", route: "/equipment-inventory", moduleCode: "MOD-014" },
      { key: "lis-bridge", label: "Kết Nối Thiết Bị - LIS", route: "/lis-bridge", moduleCode: "MOD-013" },
      { key: "calendar", label: "Lịch và Cảnh Báo", route: "/calendar", moduleCode: "MOD-015" },
    ],
  },
  {
    id: "admin",
    label: "5. BC & Quản trị",
    items: [
      { key: "reports", label: "Báo cáo & Phân Tích", route: "/reports", moduleCode: "MOD-016" },
      {
        key: "audit-logs",
        label: "Nhật ký sử dụng",
        route: "/audit-logs",
        moduleCode: "MOD-018",
        blockViewerView: true,
      },
    ],
  },
  {
    id: "knowledge",
    label: "6. Thư viện & Tri thức",
    items: [
      { key: "slides", label: "Tiêu Bản Và Hình Ảnh", route: "/slides", moduleCode: "MOD-005" },
      { key: "test-library", label: "Thư viện Xét nghiệm", route: "/test-library", moduleCode: "MOD-006" },
      { key: "3d-simulation", label: "Mô Phỏng 3D & Video", route: "/3d-simulation", moduleCode: "MOD-007" },
      { key: "regulations", label: "Văn bản Pháp Luật", route: "/regulations", moduleCode: "MOD-008" },
      { key: "news", label: "Tin tức chuyên ngành", route: "/news", moduleCode: "MOD-009" },
      { key: "articles", label: "Bài viết chuyên môn", route: "/articles", moduleCode: "MOD-010" },
    ],
  },
];

export const ALL_PAGE_ITEMS: PagePermissionItem[] = PAGE_PERMISSION_GROUPS.flatMap(
  (group) => group.items,
);

export const ALL_PAGE_KEYS: PageKey[] = ALL_PAGE_ITEMS.map((item) => item.key);

export function getPageItemMeta(pageKey: PageKey): PagePermissionItem | undefined {
  return ALL_PAGE_ITEMS.find((item) => item.key === pageKey);
}

/**
 * Trả về mức ghi đè có hiệu lực cho một trang con (`NONE` | `VIEW` | `EDIT`),
 * hoặc `undefined` nếu dùng quyền mặc định theo vai trò.
 */
export function getEffectivePageAccess(
  me: MeResponse | null,
  pageKey: PageKey,
): PageAccessLevel | undefined {
  if (!me) return "NONE";
  if (me.role === "SUPER_ADMIN" || me.role === "LAB_ADMIN") {
    return undefined;
  }
  const raw = me.scoped_permissions?.page_permissions?.[pageKey];
  if (!raw) return undefined;
  if (me.role === "VIEWER" && raw === "EDIT") {
    return "VIEW";
  }
  return raw;
}

export function canViewPage(me: MeResponse | null, pageKey: PageKey): boolean {
  if (!me) return false;
  if (me.role === "SUPER_ADMIN" || me.role === "LAB_ADMIN") return true;
  if (pageKey === "audit-logs") {
    if (me.role === "VIEWER") return false;
    const override = getEffectivePageAccess(me, "audit-logs");
    if (override === "NONE") return false;
    if (override === "VIEW" || override === "EDIT") return true;
    return me.permission_flags.includes("VIEW_EXPORT_AUDIT_LOGS");
  }
  return getEffectivePageAccess(me, pageKey) !== "NONE";
}

export function canEditPage(me: MeResponse | null, pageKey: PageKey): boolean {
  if (!me || me.role === "VIEWER") return false;
  if (me.role === "SUPER_ADMIN" || me.role === "LAB_ADMIN") return true;
  const override = getEffectivePageAccess(me, pageKey);
  return override === undefined || override === "EDIT";
}

/**
 * Thành viên không phải VIEWER nhưng bị Quản trị Lab giới hạn riêng trang này về mức Chỉ xem (`VIEW`).
 */
export function isPageForcedReadOnly(me: MeResponse | null, pageKey: PageKey): boolean {
  if (!me || me.role === "VIEWER" || me.role === "SUPER_ADMIN" || me.role === "LAB_ADMIN") {
    return false;
  }
  return getEffectivePageAccess(me, pageKey) === "VIEW";
}

/**
 * Chuẩn hóa bản đồ `page_permissions` khi gửi lên API:
 * - Bỏ qua khóa không hợp lệ.
 * - Với `VIEWER`: chuyển hoặc loại bỏ mọi mức `EDIT` để tuân thủ ràng buộc chỉ đọc 2 lớp.
 */
export function sanitizePagePermissionsForRole(
  role: RoleCode,
  raw: Record<string, PageAccessLevel> | undefined,
): Record<string, PageAccessLevel> {
  if (!raw) return {};
  const validSet = new Set<string>(ALL_PAGE_KEYS);
  const out: Record<string, PageAccessLevel> = {};
  for (const [key, level] of Object.entries(raw)) {
    if (!validSet.has(key)) continue;
    if (role === "VIEWER" && level === "EDIT") {
      out[key] = "VIEW";
      continue;
    }
    if (role === "VIEWER" && key === "audit-logs" && level === "VIEW") {
      continue;
    }
    out[key] = level;
  }
  return out;
}

export function countCustomPagePermissions(
  raw: Record<string, PageAccessLevel> | undefined,
): number {
  if (!raw) return 0;
  return Object.keys(raw).length;
}
