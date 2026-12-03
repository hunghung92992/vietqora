import * as React from "react";
import { Link } from "react-router-dom";
import { ArrowRight, Building2, Cpu, Eye, Lock, Package } from "lucide-react";

import { EquipmentTab } from "@/components/mod014/EquipmentTab";
import { InventoryTab } from "@/components/mod014/InventoryTab";
import { canApproveLotAcceptance } from "@/components/mod014/constants";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { useAuth } from "@/contexts/auth-context";
import { cn } from "@/lib/utils";

type MainTab = "equipment" | "inventory";

export function EquipmentInventoryPage() {
  const { me, isViewer, isSuperAdmin, hasFlag } = useAuth();
  const [activeTab, setActiveTab] = React.useState<MainTab>("equipment");

  const showFinancial = !isViewer && hasFlag("VIEW_INVENTORY_FINANCIAL");
  const canApprove = canApproveLotAcceptance(me);

  // Super Admin cần chọn 1 phòng xét nghiệm qua Super Lab Switcher trước khi xem dữ liệu nghiệp vụ Lab
  if (isSuperAdmin && !me?.super_context) {
    return (
      <div className="mx-auto max-w-xl py-8">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <Building2 className="size-4 text-super" aria-hidden="true" />
              Cần chọn Phòng Xét nghiệm (Super Lab Switcher)
            </CardTitle>
            <CardDescription>
              Tài khoản Quản trị Toàn hệ thống phải chuyển vào ngữ cảnh một Lab cụ thể để quản lý
              Thiết bị LIS và Kho FEFO theo cơ chế cô lập RLS.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Link to="/super/labs">
              <Button size="sm">
                Mở danh sách Phòng Xét nghiệm
                <ArrowRight className="size-4" aria-hidden="true" />
              </Button>
            </Link>
          </CardContent>
        </Card>
      </div>
    );
  }

  return (
    <div className="space-y-4">
      {/* Header gọn kiểu Clinical Compact */}
      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <h1 className="text-lg font-bold tracking-tight text-foreground">
            Thiết Bị & Kho Vật Tư
          </h1>
          <Badge variant="outline">MOD-014</Badge>
          {isViewer && (
            <Badge variant="secondary">
              <Eye className="size-3" aria-hidden="true" />
              Chế độ chỉ đọc (VIEWER)
            </Badge>
          )}
          {!showFinancial && !isViewer && (
            <Badge variant="outline">
              <Lock className="size-3" aria-hidden="true" />
              Ẩn thông tin tài chính
            </Badge>
          )}
        </div>

        {/* 2 Tab chính dàn đều 100% chiều ngang (mỗi nút 50%, hiển thị 1 dòng) */}
        <div
          className="grid w-full grid-cols-2 gap-1 rounded-lg border border-border bg-card p-1"
          role="tablist"
          aria-label="Phân khu Trang Thiết Bị và Kho Vật Tư"
        >
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "equipment"}
            onClick={() => setActiveTab("equipment")}
            className={cn(
              "inline-flex w-full items-center justify-center gap-1.5 rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors sm:px-3 sm:text-sm",
              activeTab === "equipment"
                ? "bg-primary text-primary-foreground shadow-xs"
                : "text-muted-foreground hover:bg-muted hover:text-foreground",
            )}
          >
            <Cpu className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
            <span>Trang Thiết Bị</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "inventory"}
            onClick={() => setActiveTab("inventory")}
            className={cn(
              "inline-flex w-full items-center justify-center gap-1.5 rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors sm:px-3 sm:text-sm",
              activeTab === "inventory"
                ? "bg-primary text-primary-foreground shadow-xs"
                : "text-muted-foreground hover:bg-muted hover:text-foreground",
            )}
          >
            <Package className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
            <span>Kho Vật Tư và Hóa Chất</span>
          </button>
        </div>
      </div>

      {activeTab === "equipment" ? (
        <EquipmentTab isViewer={isViewer} showFinancial={showFinancial} />
      ) : (
        <InventoryTab
          isViewer={isViewer}
          showFinancial={showFinancial}
          canApprove={canApprove}
        />
      )}
    </div>
  );
}
