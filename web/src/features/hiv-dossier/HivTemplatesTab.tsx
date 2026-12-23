import { Download, FileText, Loader2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import type { HivTemplateItemDto } from "./types";

interface HivTemplatesTabProps {
  templates: HivTemplateItemDto[];
  downloadingCode: string | null;
  onDownload: (code: string) => void;
}

export function HivTemplatesTab({ templates, downloadingCode, onDownload }: HivTemplatesTabProps) {
  return (
    <Card>
      <CardHeader className="pb-3">
        <CardTitle className="text-base">
          Thư viện 13 Phôi Biểu mẫu chuẩn Bộ Y tế (.docx tự điền tên Cơ quan/Khoa XN)
        </CardTitle>
        <p className="text-xs text-muted-foreground">
          Các sổ giấy (HIVBM003–HIVBM014, Phiếu nội kiểm C/T, Biên bản đánh giá sinh phẩm) được tải về in cục bộ tại PXN để ghi thông tin hành chính — tuyệt đối không lưu dữ liệu định danh người bệnh lên máy chủ (Zero-PII).
        </p>
      </CardHeader>
      <CardContent>
        <div className="grid gap-3 md:grid-cols-2">
          {templates.map((tpl) => {
            const busy = downloadingCode === tpl.code;
            return (
              <div
                key={tpl.code}
                className="flex items-start justify-between gap-3 rounded-xl border border-border bg-card p-3.5"
              >
                <div className="min-w-0 space-y-1">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <FileText className="size-4 shrink-0 text-primary" aria-hidden="true" />
                    <span className="font-mono text-xs font-semibold text-foreground">{tpl.code}</span>
                    <Badge variant="outline" className="text-[10px]">
                      Ngăn {tpl.drawer_no}
                    </Badge>
                  </div>
                  <p className="text-sm font-medium text-foreground">{tpl.title}</p>
                </div>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={busy}
                  onClick={() => onDownload(tpl.code)}
                  className="shrink-0"
                >
                  {busy ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <Download className="size-3.5" aria-hidden="true" />
                  )}
                  Tải .docx
                </Button>
              </div>
            );
          })}
        </div>
      </CardContent>
    </Card>
  );
}
