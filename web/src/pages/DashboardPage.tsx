import { Link } from "react-router-dom";
import {
  Activity,
  ArrowRight,
  Award,
  FlaskConical,
  Package,
  ShieldCheck,
} from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";

const MODULES = [
  {
    code: "MOD-003",
    title: "Nội kiểm IQC Nâng cao",
    description:
      "Biểu đồ Levey-Jennings, 12 quy tắc Westgard + 7T/Across-Level, Six Sigma và Hard-Lock.",
    to: "/iqc",
    icon: Activity,
    status: "Sẵn sàng",
    variant: "success" as const,
  },
  {
    code: "MOD-002",
    title: "Thẩm định & Xác nhận Phương pháp",
    description:
      "8 chuẩn CLSI/ISO (EP15-A3, ISO/TS 20914 MU, EP06, EP28, EP17, EP12, EP09, EP26).",
    to: "/mv",
    icon: FlaskConical,
    status: "Pha tiếp theo",
    variant: "secondary" as const,
  },
  {
    code: "MOD-011",
    title: "Ngoại kiểm EQA (ISO 13528)",
    description:
      "Quản lý chương trình ngoại kiểm, Z-score/SDI, En score và biểu đồ xu hướng đa đợt.",
    to: "/eqa",
    icon: Award,
    status: "Pha tiếp theo",
    variant: "secondary" as const,
  },
  {
    code: "MOD-014",
    title: "Thiết bị & Vật tư Hóa chất",
    description:
      "Lý lịch thiết bị, lịch hiệu chuẩn/bảo trì, quản lý lô thuốc thử theo Closed/Open Expiry.",
    to: "/inventory",
    icon: Package,
    status: "Pha tiếp theo",
    variant: "secondary" as const,
  },
  {
    code: "MOD-017",
    title: "Quản trị Đa Lab & Phân quyền IAM",
    description:
      "Vòng đời phê duyệt Lab (LAB-01..05), Lab Switcher, RBAC 6 vai trò và ma trận CRUD.",
    to: "/iam",
    icon: ShieldCheck,
    status: "Pha tiếp theo",
    variant: "secondary" as const,
  },
];

export function DashboardPage() {
  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-2xl font-bold tracking-tight text-foreground">
              Tổng quan Phòng Xét nghiệm
            </h1>
            <Badge variant="outline" className="font-mono text-xs">
              MOD-001
            </Badge>
          </div>
          <p className="mt-1 text-sm text-muted-foreground">
            Nền tảng SaaS Quản lý Chất lượng & Vận hành Phòng Xét nghiệm theo ISO 15189.
          </p>
        </div>

        <Button asChild>
          <Link to="/iqc">
            Mở Nội kiểm IQC
            <ArrowRight className="size-4" aria-hidden="true" />
          </Link>
        </Button>
      </div>

      <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-3">
        {MODULES.map((mod) => {
          const Icon = mod.icon;
          return (
            <Card key={mod.code} className="flex flex-col justify-between">
              <CardHeader>
                <div className="flex items-center justify-between gap-2">
                  <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-accent text-accent-foreground">
                    <Icon className="size-4" aria-hidden="true" />
                  </div>
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-[11px] text-muted-foreground">
                      {mod.code}
                    </span>
                    <Badge variant={mod.variant}>{mod.status}</Badge>
                  </div>
                </div>
                <CardTitle className="pt-2">{mod.title}</CardTitle>
                <CardDescription>{mod.description}</CardDescription>
              </CardHeader>
              <CardContent>
                <Button asChild variant="outline" size="sm" className="w-full">
                  <Link to={mod.to}>
                    <span>Mở phân hệ</span>
                    <ArrowRight className="size-3.5" aria-hidden="true" />
                  </Link>
                </Button>
              </CardContent>
            </Card>
          );
        })}
      </div>
    </div>
  );
}
