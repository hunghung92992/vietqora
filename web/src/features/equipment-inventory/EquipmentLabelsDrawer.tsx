import * as React from "react";
import { AlertCircle, Check, FileDown, Loader2, Printer, Tag } from "lucide-react";

import {
  type EquipmentDocxTemplateConfig,
  formatVnDateShort,
  resolveTenantUnitNames,
} from "@/features/equipment-inventory/equipmentDocxConfig";
import {
  type EquipmentLabelItem,
  type EquipmentLabelType,
} from "@/features/equipment-inventory/equipmentDocxExport";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import type { EquipmentDto, MeTenantDetail } from "@/lib/types";
import { cn } from "@/lib/utils";

interface EquipmentLabelsDrawerProps {
  open: boolean;
  onClose: () => void;
  equipmentList: EquipmentDto[];
  initialEquipmentId?: string | null;
  tenant: MeTenantDetail | undefined;
  docxConfig?: EquipmentDocxTemplateConfig;
}

type LabelMode = "AUTO" | EquipmentLabelType | "ALL_THREE";

function autoLabelTypeForEquipment(eq: EquipmentDto): EquipmentLabelType {
  if (eq.status === "RETIRED") return "NOT_IN_USE";
  if (eq.status === "BROKEN" || eq.status === "MAINTENANCE") return "OUT_OF_SERVICE";
  return "ACTIVE_IDENT";
}

function defaultDateForLabel(eq: EquipmentDto, labelType: EquipmentLabelType): string {
  if (labelType === "ACTIVE_IDENT") {
    return formatVnDateShort(eq.commissioned_date ?? eq.created_at);
  }
  const changed = eq.qtql014_meta?.status_changed_date;
  return formatVnDateShort(changed ?? new Date().toISOString());
}

function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export function EquipmentLabelsDrawer({
  open,
  onClose,
  equipmentList,
  initialEquipmentId,
  tenant,
  docxConfig,
}: EquipmentLabelsDrawerProps) {
  const [mode, setMode] = React.useState<LabelMode>("AUTO");
  const [selectedIds, setSelectedIds] = React.useState<string[]>([]);
  const [exporting, setExporting] = React.useState(false);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  React.useEffect(() => {
    if (!open) return;
    setErrorMsg(null);
    if (initialEquipmentId && equipmentList.some((e) => e.id === initialEquipmentId)) {
      setSelectedIds([initialEquipmentId]);
    } else {
      setSelectedIds(equipmentList.map((e) => e.id));
    }
    setMode("AUTO");
  }, [open, initialEquipmentId, equipmentList]);

  const { orgName, deptName } = React.useMemo(
    () => resolveTenantUnitNames(tenant, docxConfig),
    [tenant, docxConfig],
  );

  const selectedEquipment = React.useMemo(
    () => equipmentList.filter((e) => selectedIds.includes(e.id)),
    [equipmentList, selectedIds],
  );

  const labelItems = React.useMemo<EquipmentLabelItem[]>(() => {
    const out: EquipmentLabelItem[] = [];
    for (const eq of selectedEquipment) {
      if (mode === "ALL_THREE") {
        (["ACTIVE_IDENT", "NOT_IN_USE", "OUT_OF_SERVICE"] as EquipmentLabelType[]).forEach((lt) => {
          out.push({ equipment: eq, labelType: lt, dateText: defaultDateForLabel(eq, lt) });
        });
      } else {
        const lt = mode === "AUTO" ? autoLabelTypeForEquipment(eq) : mode;
        out.push({ equipment: eq, labelType: lt, dateText: defaultDateForLabel(eq, lt) });
      }
    }
    return out;
  }, [selectedEquipment, mode]);

  const toggleId = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id],
    );
  };

  const handleExportDocx = async () => {
    if (labelItems.length === 0 || exporting) return;
    setErrorMsg(null);
    setExporting(true);
    try {
      await (await import("./equipmentDocxExport")).exportEquipmentLabelsDocx({ labels: labelItems, tenant, config: docxConfig });
    } catch (err) {
      setErrorMsg(
        err instanceof Error ? err.message : "Không thể xuất tệp Word nhãn thiết bị.",
      );
    } finally {
      setExporting(false);
    }
  };

  const handleDirectPrint = () => {
    if (labelItems.length === 0) return;
    setErrorMsg(null);
    const cardsHtml = labelItems
      .map((item) => {
        const eq = item.equipment;
        if (item.labelType === "ACTIVE_IDENT") {
          return `
            <div class="sticker sticker-green">
              <div class="sticker-head">
                <div>${escapeHtml(orgName)}</div>
                <div>${escapeHtml(deptName)}</div>
              </div>
              <div class="sticker-row"><strong>Tên TTB:</strong> ${escapeHtml(eq.name)}<br/><strong>Mã:</strong> <span class="code">${escapeHtml(eq.code)}</span></div>
              <div class="sticker-row"><strong>Ngày đưa vào SD:</strong> ${escapeHtml(item.dateText)}</div>
              <div class="sticker-row"><strong>Người QL-TTB:</strong> ${escapeHtml(eq.manager_name || "……………………")}<br/><strong>ĐT liên lạc:</strong> ${escapeHtml(eq.manager_phone || "……………………")}</div>
            </div>
          `;
        }
        const isOut = item.labelType === "OUT_OF_SERVICE";
        const cls = isOut ? "sticker-red" : "sticker-amber";
        const title = isOut ? "THIẾT BỊ NGỪNG HOẠT ĐỘNG" : "THIẾT BỊ KHÔNG SỬ DỤNG";
        return `
          <div class="sticker ${cls}">
            <div class="alert-title">${title}</div>
            <div class="alert-date">Ngày: ${escapeHtml(item.dateText)}</div>
            <div class="alert-meta">${escapeHtml(eq.code)} — ${escapeHtml(eq.name)}</div>
          </div>
        `;
      })
      .join("");

    const html = `<!doctype html>
<html lang="vi">
<head>
<meta charset="utf-8" />
<title>In nhãn thiết bị — XN.QTQL.014</title>
<style>
  @page { size: A4 portrait; margin: 12mm; }
  body { font-family: "Times New Roman", serif; margin: 0; color: #0f172a; }
  h1 { font-size: 13pt; text-align: center; margin: 0 0 10mm; color: #0F4C81; }
  .grid { display: grid; grid-template-columns: repeat(2, 1fr); gap: 8mm; }
  .sticker { break-inside: avoid; border-radius: 3px; overflow: hidden; font-size: 10.5pt; line-height: 1.4; }
  .sticker-green { border: 2px solid #15803d; }
  .sticker-green .sticker-head { background: #dcfce7; color: #14532d; text-align: center; font-weight: 700; padding: 5px 8px; border-bottom: 1px solid #15803d; }
  .sticker-green .sticker-row { padding: 5px 8px; border-bottom: 1px solid #15803d; }
  .sticker-green .sticker-row:last-child { border-bottom: none; }
  .sticker-green .code { color: #0F4C81; font-weight: 700; }
  .sticker-amber { position: relative; border: 2.5px solid #d97706; background: linear-gradient(to top right, transparent calc(50% - 1px), rgba(217,119,6,0.35), transparent calc(50% + 1px)), linear-gradient(to bottom right, transparent calc(50% - 1px), rgba(217,119,6,0.35), transparent calc(50% + 1px)), #fef3c7; color: #92400e; text-align: center; padding: 14px 10px; }
  .sticker-red { position: relative; border: 2.5px solid #dc2626; background: linear-gradient(to top right, transparent calc(50% - 1px), rgba(220,38,38,0.35), transparent calc(50% + 1px)), linear-gradient(to bottom right, transparent calc(50% - 1px), rgba(220,38,38,0.35), transparent calc(50% + 1px)), #fee2e2; color: #991b1b; text-align: center; padding: 14px 10px; }
  .alert-title { font-size: 13pt; font-weight: 700; margin-bottom: 6px; }
  .alert-date { font-size: 11.5pt; font-weight: 700; margin-bottom: 6px; }
  .alert-meta { font-size: 9.5pt; color: #334155; }
</style>
</head>
<body>
  <h1>NHÃN NHẬN BIẾT &amp; CẢNH BÁO TRANG THIẾT BỊ (XN.QTQL.014)</h1>
  <div class="grid">${cardsHtml}</div>
  <script>window.onload = function() { window.print(); };</script>
</body>
</html>`;

    const blob = new Blob([html], { type: "text/html;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const win = window.open(url, "_blank", "noopener,noreferrer");
    if (!win) {
      setErrorMsg("Trình duyệt đang chặn cửa sổ in. Vui lòng cho phép pop-up hoặc dùng nút Xuất Word (.docx).");
    }
    window.setTimeout(() => URL.revokeObjectURL(url), 60_000);
  };

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title="In & Xuất 3 Nhãn Thiết Bị (XN.QTQL.014)"
      description="Nhãn 1 (Xanh — Đang sử dụng · Mục 5.2.3), Nhãn 2 (Vàng — Không sử dụng · Mục 5.2.3), Nhãn 3 (Đỏ — Ngừng hoạt động · Mục 5.5)."
      badge={
        <Badge variant="outline" className="tabular-nums">
          <Tag className="size-3" aria-hidden="true" />
          {labelItems.length} nhãn
        </Badge>
      }
      footer={
        <>
          <Button type="button" variant="outline" onClick={onClose} disabled={exporting}>
            Đóng
          </Button>
          <Button
            type="button"
            variant="outline"
            onClick={handleDirectPrint}
            disabled={labelItems.length === 0 || exporting}
            data-testid="labels-direct-print-btn"
          >
            <Printer className="size-4" aria-hidden="true" />
            In nhãn trực tiếp
          </Button>
          <Button
            type="button"
            onClick={() => void handleExportDocx()}
            disabled={labelItems.length === 0 || exporting}
            data-testid="labels-export-docx-btn"
          >
            {exporting ? (
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            ) : (
              <FileDown className="size-4" aria-hidden="true" />
            )}
            Xuất Word (.docx)
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        {errorMsg && (
          <Alert variant="destructive">
            <AlertCircle className="size-4" aria-hidden="true" />
            <AlertDescription>{errorMsg}</AlertDescription>
          </Alert>
        )}

        {/* Bộ chọn mẫu nhãn & thiết bị */}
        <div className="grid grid-cols-1 gap-3 rounded-md border border-border bg-muted/25 p-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="label-mode-select" className="text-xs">
              Loại nhãn cần in / xuất
            </Label>
            <Select
              id="label-mode-select"
              value={mode}
              onChange={(e) => setMode(e.target.value as LabelMode)}
              className="h-9 text-xs"
            >
              <option value="AUTO">Tự động theo trạng thái máy (Khuyến nghị)</option>
              <option value="ACTIVE_IDENT">Nhãn 1 (Xanh) — Nhận biết đang sử dụng</option>
              <option value="NOT_IN_USE">Nhãn 2 (Vàng) — THIẾT BỊ KHÔNG SỬ DỤNG</option>
              <option value="OUT_OF_SERVICE">Nhãn 3 (Đỏ) — THIẾT BỊ NGỪNG HOẠT ĐỘNG</option>
              <option value="ALL_THREE">In đủ cả 3 mẫu nhãn cho mỗi thiết bị</option>
            </Select>
          </div>
          <div className="flex flex-col justify-end gap-1.5">
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted-foreground">
                Đã chọn <strong className="text-foreground tabular-nums">{selectedIds.length}</strong> /{" "}
                <span className="tabular-nums">{equipmentList.length}</span> thiết bị
              </span>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => setSelectedIds(equipmentList.map((e) => e.id))}
                  className="text-xs font-medium text-primary hover:underline"
                >
                  Chọn tất cả
                </button>
                <span className="text-muted-foreground">·</span>
                <button
                  type="button"
                  onClick={() => setSelectedIds([])}
                  className="text-xs text-muted-foreground hover:underline"
                >
                  Bỏ chọn
                </button>
              </div>
            </div>
          </div>
        </div>

        {/* Danh sách chọn nhanh thiết bị */}
        <div className="max-h-36 overflow-y-auto rounded-md border border-border bg-card p-2">
          <div className="flex flex-wrap gap-1.5">
            {equipmentList.map((eq) => {
              const checked = selectedIds.includes(eq.id);
              return (
                <button
                  key={eq.id}
                  type="button"
                  onClick={() => toggleId(eq.id)}
                  className={cn(
                    "inline-flex items-center gap-1.5 rounded border px-2 py-1 text-xs transition-colors",
                    checked
                      ? "border-primary bg-primary/10 font-medium text-primary"
                      : "border-border bg-background text-muted-foreground hover:bg-muted",
                  )}
                >
                  {checked && <Check className="size-3 shrink-0" aria-hidden="true" />}
                  <span>{eq.code}</span>
                  <span className="max-w-[140px] truncate text-[11px] opacity-80">{eq.name}</span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Xem trước nhãn thiết bị */}
        <section className="space-y-2">
          <h3 className="text-xs font-semibold text-muted-foreground">
            Xem trước mẫu nhãn (tỉ lệ tem cắt A4)
          </h3>
          {labelItems.length === 0 ? (
            <div className="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
              Chọn ít nhất 1 thiết bị để xem trước và in nhãn.
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              {labelItems.map((item, idx) => {
                const eq = item.equipment;
                if (item.labelType === "ACTIVE_IDENT") {
                  return (
                    <div
                      key={`${eq.id}-${item.labelType}-${idx}`}
                      className="overflow-hidden rounded border-2 border-green-700 bg-white text-xs"
                    >
                      <div className="border-b border-green-700 bg-green-100 px-2.5 py-1.5 text-center font-bold text-green-950">
                        <div>{orgName}</div>
                        <div>{deptName}</div>
                      </div>
                      <div className="divide-y divide-green-700/60 text-foreground">
                        <div className="px-2.5 py-1.5">
                          <div>
                            <span className="font-semibold">Tên TTB:</span> {eq.name}
                          </div>
                          <div>
                            <span className="font-semibold">Mã:</span>{" "}
                            <span className="font-bold text-primary">{eq.code}</span>
                          </div>
                        </div>
                        <div className="px-2.5 py-1 tabular-nums">
                          <span className="font-semibold">Ngày đưa vào SD:</span> {item.dateText}
                        </div>
                        <div className="px-2.5 py-1.5">
                          <div>
                            <span className="font-semibold">Người QL-TTB:</span>{" "}
                            {eq.manager_name || "…………………………"}
                          </div>
                          <div className="tabular-nums">
                            <span className="font-semibold">ĐT liên lạc:</span>{" "}
                            {eq.manager_phone || "…………………………"}
                          </div>
                        </div>
                      </div>
                    </div>
                  );
                }

                const isOut = item.labelType === "OUT_OF_SERVICE";
                return (
                  <div
                    key={`${eq.id}-${item.labelType}-${idx}`}
                    className={cn(
                      "relative flex flex-col items-center justify-center overflow-hidden rounded border-2 px-3 py-5 text-center",
                      isOut
                        ? "border-destructive bg-red-50 text-red-900"
                        : "border-amber-600 bg-amber-50 text-amber-900",
                    )}
                    style={{
                      backgroundImage: isOut
                        ? "linear-gradient(to top right, transparent calc(50% - 1px), rgba(220,38,38,0.28), transparent calc(50% + 1px)), linear-gradient(to bottom right, transparent calc(50% - 1px), rgba(220,38,38,0.28), transparent calc(50% + 1px))"
                        : "linear-gradient(to top right, transparent calc(50% - 1px), rgba(217,119,6,0.28), transparent calc(50% + 1px)), linear-gradient(to bottom right, transparent calc(50% - 1px), rgba(217,119,6,0.28), transparent calc(50% + 1px))",
                    }}
                  >
                    <p className="relative z-10 text-sm font-bold tracking-tight">
                      {isOut ? "THIẾT BỊ NGỪNG HOẠT ĐỘNG" : "THIẾT BỊ KHÔNG SỬ DỤNG"}
                    </p>
                    <p className="relative z-10 mt-1.5 text-xs font-semibold tabular-nums">
                      Ngày: {item.dateText}
                    </p>
                    <p className="relative z-10 mt-2 text-[11px] text-slate-700">
                      {eq.code} — {eq.name}
                    </p>
                  </div>
                );
              })}
            </div>
          )}
        </section>
      </div>
    </RightDrawer>
  );
}
