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
} from "lucide-react";

import type { MeResponse, RoleCode } from "@/lib/types";

export function isSimplifiedRole(role: RoleCode | null | undefined): boolean {
  return role === "LAB_STAFF" || role === "VIEWER";
}

export interface NavItemDef {
  to: string;
  label: string;
  moduleCode: string;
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
  if (!me || me.role === "VIEWER") return false;
  return (
    me.role === "SUPER_ADMIN" ||
    me.role === "LAB_ADMIN" ||
    me.permission_flags.includes("VIEW_EXPORT_AUDIT_LOGS")
  );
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
        icon: ListChecks,
      },
      {
        to: "/iqc",
        label: "Nội kiểm IQC",
        moduleCode: "MOD-003",
        icon: Activity,
        phase: "GĐ 2",
      },
      {
        to: "/eqa",
        label: "Ngoại kiểm EQA",
        moduleCode: "MOD-011",
        icon: Award,
        phase: "GĐ 3",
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
        icon: FlaskConical,
        phase: "GĐ 3",
      },
      {
        to: "/capa",
        label: "Sự cố & SKPH / CAPA",
        moduleCode: "MOD-012",
        icon: ShieldAlert,
        phase: "GĐ 3",
      },
      {
        to: "/iso-2429",
        label: "Tủ Hồ sơ 2429-BYT",
        moduleCode: "MOD-004",
        icon: FolderArchive,
        phase: "GĐ 5",
      },
      {
        to: "/documents",
        label: "Tài liệu & SOP",
        moduleCode: "DOC",
        icon: FileCheck2,
        phase: "GĐ 5",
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
        icon: Package,
      },
      {
        to: "/lis-bridge",
        label: "Kết Nối Thiết Bị - LIS",
        moduleCode: "MOD-013",
        icon: Cable,
        phase: "GĐ 2",
      },
      {
        to: "/calendar",
        label: "Lịch và Cảnh Báo",
        moduleCode: "MOD-015",
        icon: CalendarClock,
        phase: "GĐ 4",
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
        icon: BarChart3,
        phase: "GĐ 4",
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
        icon: Microscope,
        phase: "GĐ 4",
      },
      {
        to: "/test-library",
        label: "Thư viện Xét nghiệm",
        moduleCode: "MOD-006",
        icon: BookOpen,
        phase: "GĐ 4",
      },
      {
        to: "/3d-simulation",
        label: "Mô Phỏng 3D & Video",
        moduleCode: "MOD-007",
        icon: Box,
        phase: "GĐ 4",
      },
      {
        to: "/regulations",
        label: "Văn bản Pháp Luật",
        moduleCode: "MOD-008",
        icon: Scale,
        phase: "GĐ 4",
      },
      {
        to: "/news",
        label: "Tin tức chuyên ngành",
        moduleCode: "MOD-009",
        icon: Newspaper,
        phase: "GĐ 4",
      },
      {
        to: "/articles",
        label: "Bài viết chuyên môn",
        moduleCode: "MOD-010",
        icon: FileText,
        phase: "GĐ 4",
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
