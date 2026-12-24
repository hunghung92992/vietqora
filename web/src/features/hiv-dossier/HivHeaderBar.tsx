import { Download, Eye, FileArchive, GitBranch, Lock, LockOpen, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { HivCabinetView } from "./types";

const CURRENT_YEAR = new Date().getFullYear();
const YEARS = [CURRENT_YEAR + 1, CURRENT_YEAR, CURRENT_YEAR - 1, CURRENT_YEAR - 2];

interface HivHeaderBarProps {
  year: number;
  data: HivCabinetView | undefined;
  evidenceCount: number;
  isLocked: boolean;
  inspectorMode: boolean;
  canEdit: boolean;
  canLock: boolean;
  canReopen: boolean;
  inheritBusy: boolean;
  xlsxBusy: boolean;
  zipBusy: boolean;
  verifyBusy: boolean;
  onYearChange: (year: number) => void;
  onToggleInspector: () => void;
  onInherit: () => void;
  onExportXlsx: () => void;
  onExportZip: () => void;
  onVerify: () => void;
  onOpenLock: () => void;
  onOpenReopen: () => void;
}

export function HivHeaderBar({
  year,
  data,
  evidenceCount,
  isLocked,
  inspectorMode,
  canEdit,
  canLock,
  canReopen,
  inheritBusy,
  xlsxBusy,
  zipBusy,
  verifyBusy,
  onYearChange,
  onToggleInspector,
  onInherit,
  onExportXlsx,
  onExportZip,
  onVerify,
  onOpenLock,
  onOpenReopen,
}: HivHeaderBarProps) {
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-start justify-between gap-3 rounded-2xl border border-border bg-card p-4">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="text-lg font-semibold text-foreground">Tủ Hồ sơ Cơ sở Xét nghiệm Khẳng định HIV</h1>
            <Badge variant="outline">Chiến lược III · QĐ 2674/QĐ-BYT</Badge>
            <Badge variant={isLocked ? "success" : "secondary"}>
              {isLocked ? "Đã chốt khóa SHA-256" : "Đang mở biên tập"}
            </Badge>
          </div>
          <p className="text-xs text-muted-foreground">
            8 ngăn hồ sơ thẩm định (NĐ 75/2016 · TT 04/2023) · Chiến Lược III (SP1–SP2–SP3) · Hộp lưu -20°C (HIVBM005) &amp; 13 Biểu Mẫu chuẩn Bộ Y tế.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <select
            aria-label="Chọn năm tủ hồ sơ HIV"
            value={year}
            onChange={(e) => onYearChange(Number(e.target.value))}
            className="h-8 rounded-md border border-input bg-background px-2.5 text-xs font-medium"
          >
            {YEARS.map((y) => (
              <option key={y} value={y}>Năm {y}</option>
            ))}
          </select>

          <Button size="sm" variant={inspectorMode ? "default" : "outline"} onClick={onToggleInspector}>
            <Eye className="size-3.5" /> {inspectorMode ? "Đang xem: Đoàn thẩm định" : "Chế độ Đoàn thẩm định"}
          </Button>
          {canEdit && (
            <Button size="sm" variant="outline" disabled={inheritBusy} onClick={onInherit}>
              <GitBranch className="size-3.5" /> Kế thừa đa năm
            </Button>
          )}
          <Button size="sm" variant="outline" disabled={xlsxBusy} onClick={onExportXlsx}>
            <Download className="size-3.5" /> Xuất Excel
          </Button>
          <Button size="sm" variant="outline" disabled={zipBusy} onClick={onExportZip}>
            <FileArchive className="size-3.5" /> Xuất ZIP 8 ngăn
          </Button>
          {isLocked ? (
            <>
              <Button size="sm" variant="outline" disabled={verifyBusy} onClick={onVerify}>
                <ShieldCheck className="size-3.5" /> Xác minh SHA-256
              </Button>
              {canReopen && (
                <Button size="sm" variant="outline" onClick={onOpenReopen}>
                  <LockOpen className="size-3.5" /> Mở khóa
                </Button>
              )}
            </>
          ) : (
            canLock && (
              <Button size="sm" onClick={onOpenLock}>
                <Lock className="size-3.5" /> Chốt khóa năm {year}
              </Button>
            )
          )}
        </div>
      </div>

      {data && (
        <div className="grid gap-3 sm:grid-cols-4">
          <div className="rounded-xl border border-border bg-card p-3">
            <div className="text-xs text-muted-foreground">Mục đạt yêu cầu</div>
            <div className="mt-1 text-xl font-semibold text-foreground">
              {data.cabinet.passed_items} / {data.cabinet.total_items}
            </div>
          </div>
          <div className="rounded-xl border border-border bg-card p-3">
            <div className="text-xs text-muted-foreground">Tỷ lệ hoàn thiện</div>
            <div className="mt-1 text-xl font-semibold text-primary">
              {data.cabinet.total_items > 0 ? Math.round((data.cabinet.passed_items / data.cabinet.total_items) * 100) : 0}%
            </div>
          </div>
          <div className="rounded-xl border border-border bg-card p-3">
            <div className="text-xs text-muted-foreground">Minh chứng đang lưu</div>
            <div className="mt-1 text-xl font-semibold text-foreground">{evidenceCount}</div>
          </div>
          <div className="rounded-xl border border-border bg-card p-3">
            <div className="text-xs text-muted-foreground">Biểu Mẫu BYT</div>
            <div className="mt-1 text-xl font-semibold text-foreground">{data.templates.length} biểu mẫu</div>
          </div>
        </div>
      )}
    </div>
  );
}
