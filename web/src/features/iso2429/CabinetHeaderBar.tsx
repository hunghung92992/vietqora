import * as React from "react";
import {
  Archive,
  CheckCircle2,
  Eye,
  FileSpreadsheet,
  GitBranch,
  Lock,
  ShieldCheck,
  Unlock,
  Upload,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { FISCAL_YEAR_OPTIONS } from "./constants";

interface CabinetHeaderBarProps {
  year: number;
  onYearChange: (year: number) => void;
  status: "OPEN" | "LOCKED" | undefined;
  inspectorView: boolean;
  forcedInspector: boolean;
  onToggleInspector: () => void;
  canInherit: boolean;
  canLock: boolean;
  canReopen: boolean;
  canImport: boolean;
  busy: boolean;
  onExportXlsx: () => void;
  onExportZip: () => void;
  onImportXlsx: (file: File) => void;
  onInherit: () => void;
  onLock: () => void;
  onVerify: () => void;
  onReopen: (reason: string) => void;
}

export function CabinetHeaderBar({
  year,
  onYearChange,
  status,
  inspectorView,
  forcedInspector,
  onToggleInspector,
  canInherit,
  canLock,
  canReopen,
  canImport,
  busy,
  onExportXlsx,
  onExportZip,
  onImportXlsx,
  onInherit,
  onLock,
  onVerify,
  onReopen,
}: CabinetHeaderBarProps) {
  const fileRef = React.useRef<HTMLInputElement | null>(null);
  const [reopenOpen, setReopenOpen] = React.useState(false);
  const [reason, setReason] = React.useState("");

  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    onImportXlsx(file);
  };

  return (
    <div className="space-y-2.5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="text-lg font-semibold tracking-tight text-foreground">
              Tủ Hồ sơ 2429-BYT
            </h1>
            {status === "LOCKED" ? (
              <Badge variant="success">Đã khóa bất biến</Badge>
            ) : status === "OPEN" ? (
              <Badge variant="secondary">Đang mở</Badge>
            ) : null}
          </div>
          <p className="text-xs text-muted-foreground">
            12 ngăn chuyên biệt · 169 tiêu chí · 226 tiểu mục · 268 điểm chuẩn QĐ 2429/QĐ-BYT.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <label className="sr-only" htmlFor="iso2429-year-select">Năm tài chính</label>
          <select
            id="iso2429-year-select"
            value={year}
            onChange={(e) => onYearChange(Number(e.target.value))}
            className="h-8 rounded-md border border-input bg-background px-2.5 text-xs font-medium text-foreground"
          >
            {FISCAL_YEAR_OPTIONS.map((y) => (
              <option key={y} value={y}>Năm {y}</option>
            ))}
          </select>

          <Button
            type="button"
            size="sm"
            variant={inspectorView ? "default" : "outline"}
            disabled={forcedInspector}
            onClick={onToggleInspector}
          >
            <Eye className="mr-1 size-3.5" aria-hidden="true" />
            Đoàn Kiểm tra
          </Button>

          <Button type="button" size="sm" variant="outline" disabled={busy || !status} onClick={onExportXlsx}>
            <FileSpreadsheet className="mr-1 size-3.5" aria-hidden="true" />
            Xuất Excel
          </Button>
          <Button type="button" size="sm" variant="outline" disabled={busy || !status} onClick={onExportZip}>
            <Archive className="mr-1 size-3.5" aria-hidden="true" />
            Xuất ZIP
          </Button>

          {canImport && (
            <>
              <input
                ref={fileRef}
                type="file"
                accept=".xlsx,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                className="hidden"
                onChange={handleFileChange}
              />
              <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => fileRef.current?.click()}>
                <Upload className="mr-1 size-3.5" aria-hidden="true" />
                Nhập Excel
              </Button>
            </>
          )}

          {canInherit && status === "OPEN" && (
            <Button type="button" size="sm" variant="outline" disabled={busy} onClick={onInherit}>
              <GitBranch className="mr-1 size-3.5" aria-hidden="true" />
              Kế thừa năm trước
            </Button>
          )}

          {canLock && status === "OPEN" && (
            <Button type="button" size="sm" disabled={busy} onClick={onLock}>
              <Lock className="mr-1 size-3.5" aria-hidden="true" />
              Khóa tủ năm
            </Button>
          )}

          {status === "LOCKED" && (
            <Button type="button" size="sm" variant="outline" disabled={busy} onClick={onVerify}>
              <ShieldCheck className="mr-1 size-3.5" aria-hidden="true" />
              Xác minh SHA-256
            </Button>
          )}

          {canReopen && status === "LOCKED" && (
            <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => setReopenOpen((v) => !v)}>
              <Unlock className="mr-1 size-3.5" aria-hidden="true" />
              Mở khóa
            </Button>
          )}
        </div>
      </div>

      {inspectorView && (
        <div
          role="status"
          className="flex items-center gap-2 rounded-md border border-primary/30 bg-primary/5 px-3 py-2 text-xs text-foreground"
        >
          <CheckCircle2 className="size-4 shrink-0 text-primary" aria-hidden="true" />
          <span>
            Chế độ Đoàn Kiểm tra (Inspector View) đang bật: chỉ đọc, chỉ hiển thị bằng chứng hiệu lực và ẩn toàn bộ thông tin tài chính/VNĐ.
          </span>
        </div>
      )}

      {reopenOpen && status === "LOCKED" && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (reason.trim().length < 20) return;
            onReopen(reason.trim());
            setReason("");
            setReopenOpen(false);
          }}
          className="flex flex-wrap items-center gap-2 rounded-md border border-warning/40 bg-warning/5 p-3"
        >
          <input
            type="text"
            required
            minLength={20}
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            placeholder="Nhập lý do mở khóa tủ (tối thiểu 20 ký tự, không chứa PII)..."
            className="h-8 min-w-[260px] flex-1 rounded-md border border-input bg-background px-2.5 text-xs"
          />
          <Button type="submit" size="sm" disabled={busy || reason.trim().length < 20}>
            Xác nhận mở khóa
          </Button>
        </form>
      )}
    </div>
  );
}
