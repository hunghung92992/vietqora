import type { ComponentType } from "react";
import {
  Activity,
  Award,
  BarChart3,
  BookOpen,
  Box,
  Building2,
  CalendarClock,
  Cable,
  FileCheck2,
  FileText,
  FlaskConical,
  FolderArchive,
  LayoutDashboard,
  ListChecks,
  Microscope,
  Newspaper,
  Package,
  Scale,
  Settings2,
  ShieldAlert,
  ShieldCheck,
  ShieldPlus,
} from "lucide-react";

import { canViewPage, type PageKey } from "@/lib/page-permissions";
import type { MeResponse, RoleCode } from "@/lib/types";

export function isSimplifiedRole(role: RoleCode | null | undefined): boolean {
  return role === "LAB_STAFF" || role === "VIEWER";
}

export interface NavItemDef {
  to: string;
  label: string;
  moduleCode: string;
  pageKey?: PageKey;
  icon: ComponentType<{ className?: string }>;
  phase?: string;
  end?: boolean;
  /** Chỉ hiện khi trả về `true`. Mặc định hiện với mọi tài khoản đã đăng nhập. */
  isVisible?: (me: MeResponse) => boolean;
}

export interface NavGroupDef {
  id: string;
  label: string;
  items: NavItemDef[];
}

export function canAccessSystemAdmin(me: MeResponse | null): boolean {
  if (!me || me.role === "VIEWER") return false;
  return (
    me.role === "LAB_ADMIN" ||
    (me.role === "SUPER_ADMIN" && Boolean(me.super_context))
  );
}

export function canAccessAuditLogs(me: MeResponse | null): boolean {
  return canViewPage(me, "audit-logs");
}

export function canAccessSuperLabs(me: MeResponse | null): boolean {
  return Boolean(me && me.role === "SUPER_ADMIN");
}

/**
 * 6 nhóm điều hướng cố định chuẩn `WEB_SPEC.md v3.0-RS §1.5 & §3.1`.
 */
export const NAV_GROUPS: NavGroupDef[] = [
  {
    id: "overview",
    label: "1. Tổng quan",
    items: [
      {
        to: "/dashboard",
        label: "Tổng quan vận hành",
        moduleCode: "MOD-001",
        pageKey: "dashboard",
        icon: LayoutDashboard,
        end: true,
      },
    ],
  },
  {
    id: "qc",
    label: "2. Nội – Ngoại kiểm",
    items: [
      {
        to: "/catalogs",
        label: "Danh mục XN & Lô QC",
        moduleCode: "MOD-003-CAT",
        pageKey: "catalogs",
        icon: ListChecks,
      },
      {
        to: "/iqc",
        label: "Nội kiểm IQC",
        moduleCode: "MOD-003",
        pageKey: "iqc",
        icon: Activity,
      },
      {
        to: "/eqa",
        label: "Ngoại kiểm EQA",
        moduleCode: "MOD-011",
        pageKey: "eqa",
        icon: Award,
      },
    ],
  },
  {
    id: "qms",
    label: "3. QL Chất lượng",
    items: [
      {
        to: "/validation",
        label: "Xác nhận Phương pháp",
        moduleCode: "MOD-002",
        pageKey: "validation",
        icon: FlaskConical,
      },
      {
        to: "/capa",
        label: "Sự cố & SKPH / CAPA",
        moduleCode: "MOD-011",
        pageKey: "capa",
        icon: ShieldAlert,
      },
      {
        to: "/iso-2429",
        label: "Tủ Hồ sơ 2429-BYT",
        moduleCode: "MOD-004",
        pageKey: "iso-2429",
        icon: FolderArchive,
      },
      {
        to: "/hiv-dossier",
        label: "Tủ Hồ sơ Khẳng định HIV",
        moduleCode: "MOD-004-HIV",
        pageKey: "hiv-dossier",
        icon: ShieldPlus,
      },
      {
        to: "/documents",
        label: "Tài liệu & SOP",
        moduleCode: "DOC",
        pageKey: "documents",
        icon: FileCheck2,
      },
    ],
  },
  {
    id: "operations",
    label: "4. Vận hành Lab",
    items: [
      {
        to: "/equipment-inventory",
        label: "Thiết Bị & Kho Vật Tư",
        moduleCode: "MOD-014",
        pageKey: "equipment-inventory",
        icon: Package,
      },
      {
        to: "/lis-bridge",
        label: "Kết Nối Thiết Bị - LIS",
        moduleCode: "MOD-013",
        pageKey: "lis-bridge",
        icon: Cable,
      },
      {
        to: "/calendar",
        label: "Lịch và Cảnh Báo",
        moduleCode: "MOD-015",
        pageKey: "calendar",
        icon: CalendarClock,
      },
    ],
  },
  {
    id: "admin",
    label: "5. BC & Quản trị",
    items: [
      {
        to: "/super/labs",
        label: "Quản trị Đa Lab (Super)",
        moduleCode: "ACC-001",
        icon: Building2,
        isVisible: (me) => canAccessSuperLabs(me),
      },
      {
        to: "/reports",
        label: "Báo cáo & Phân Tích",
        moduleCode: "MOD-016",
        pageKey: "reports",
        icon: BarChart3,
      },
      {
        to: "/system-admin",
        label: "Quản trị Hệ thống",
        moduleCode: "MOD-017",
        icon: Settings2,
        isVisible: (me) => canAccessSystemAdmin(me),
      },
      {
        to: "/audit-logs",
        label: "Nhật ký sử dụng",
        moduleCode: "MOD-018",
        pageKey: "audit-logs",
        icon: ShieldCheck,
        isVisible: (me) => canAccessAuditLogs(me),
      },
    ],
  },
  {
    id: "knowledge",
    label: "6. Thư viện & Tri thức",
    items: [
      {
        to: "/slides",
        label: "Tiêu Bản Và Hình Ảnh",
        moduleCode: "MOD-005",
        pageKey: "slides",
        icon: Microscope,
      },
      {
        to: "/test-library",
        label: "Thư viện Xét nghiệm",
        moduleCode: "MOD-006",
        pageKey: "test-library",
        icon: BookOpen,
      },
      {
        to: "/3d-simulation",
        label: "Mô Phỏng 3D & Video",
        moduleCode: "MOD-007",
        pageKey: "3d-simulation",
        icon: Box,
      },
      {
        to: "/regulations",
        label: "Văn bản Pháp Luật",
        moduleCode: "MOD-008",
        pageKey: "regulations",
        icon: Scale,
      },
      {
        to: "/news",
        label: "Tin tức chuyên ngành",
        moduleCode: "MOD-009",
        pageKey: "news",
        icon: Newspaper,
      },
      {
        to: "/articles",
        label: "Bài viết chuyên môn",
        moduleCode: "MOD-010",
        pageKey: "articles",
        icon: FileText,
      },
    ],
  },
];

export function filterNavGroups(me: MeResponse | null): NavGroupDef[] {
  if (!me) return [];
  const simplified = isSimplifiedRole(me.role);
  return NAV_GROUPS.map((group) => ({
    ...group,
    items: group.items.filter((item) => {
      if (simplified && item.phase) return false;
      if (item.pageKey && !canViewPage(me, item.pageKey)) return false;
      return item.isVisible ? item.isVisible(me) : true;
    }),
  })).filter((g) => g.items.length > 0);
}

export function normalizeVietnamese(input: string): string {
  return input
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/đ/g, "d")
    .replace(/Đ/g, "D")
    .toLowerCase()
    .trim();
}
