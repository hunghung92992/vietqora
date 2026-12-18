import { AlertCircle, CheckCircle2, Info } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import type {
  DossierDetailDto,
  ProtocolCatalogItem,
  ProtocolResultEnvelope,
  StudyDto,
  ValidationPermissions,
  VerdictCode,
} from "../types";
import { translateWarning, verdictBadgeMeta } from "../utils";
import { buildSummaryTable } from "./summaryBuilders";

export interface StudySummaryCardProps {
  protocol: ProtocolCatalogItem | null;
  dossier: DossierDetailDto | null;
  study: StudyDto | null;
  draftIsSample: boolean;
  envelope: ProtocolResultEnvelope | null;
  activeVerdict: VerdictCode | null;
  isPreviewOnly: boolean;
  permissions: ValidationPermissions;
  inputPayload: Record<string, unknown>;
}

export function StudySummaryCard({
  protocol,
  dossier,
  study,
  draftIsSample,
  envelope,
  activeVerdict,
  isPreviewOnly,
  permissions,
  inputPayload,
}: StudySummaryCardProps) {
  if (!protocol) return null;
  const verdictMeta = verdictBadgeMeta(activeVerdict ?? study?.verdict ?? null);
  const table = envelope ? buildSummaryTable(protocol.code, { ...envelope.metrics, warnings: envelope.warnings }, inputPayload) : null;
  const usingSampleData = draftIsSample || Boolean(study?.is_sample_data);

  return (
    <div className="space-y-3">
      {/* Khối 7 — | Thông tin đợt xác nhận */}
      <Card aria-label="Khối 7: Thông tin đợt xác nhận">
        <CardContent className="p-4">
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2 border-l-2 border-primary pl-2.5">
            <h3 className="text-sm font-semibold text-foreground">Thông tin đợt xác nhận</h3>
            <div className="flex flex-wrap items-center gap-1.5">
              {isPreviewOnly ? (
                <Badge variant="outline" className="border-amber-300 bg-amber-50 text-amber-900">
                  Kết quả chạy thử (chưa lưu)
                </Badge>
              ) : null}
              <Badge variant="outline" className={verdictMeta.className}>
                {verdictMeta.label}
              </Badge>
            </div>
          </div>

          <dl className="grid gap-3 text-xs sm:grid-cols-2 lg:grid-cols-4">
            <div className="rounded-md border border-border bg-background/60 p-2.5">
              <dt className="text-muted-foreground">Hồ sơ áp dụng</dt>
              <dd className="mt-0.5 font-medium text-foreground">
                {dossier ? dossier.dossier_code : "Chưa chọn hồ sơ"}
              </dd>
            </div>
            <div className="rounded-md border border-border bg-background/60 p-2.5">
              <dt className="text-muted-foreground">Tiêu chuẩn áp dụng</dt>
              <dd className="mt-0.5 font-medium text-foreground">{protocol.standard_ref}</dd>
            </div>
            <div className="rounded-md border border-border bg-background/60 p-2.5">
              <dt className="text-muted-foreground">Nguồn dữ liệu</dt>
              <dd className="mt-0.5 font-medium text-foreground">
                {usingSampleData ? "Dữ liệu ví dụ (khóa chốt)" : "Dữ liệu thực tế Lab"}
              </dd>
            </div>
            <div className="rounded-md border border-border bg-background/60 p-2.5">
              <dt className="text-muted-foreground">
                {permissions.isSimplified ? "Cập nhật gần nhất" : "Phiên bản chuẩn"}
              </dt>
              <dd className="mt-0.5 font-medium text-foreground tabular-nums">
                {permissions.isSimplified
                  ? study
                    ? new Date(study.updated_at).toLocaleString("vi-VN")
                    : "Chưa lưu"
                  : `${protocol.code} v${protocol.version}`}
              </dd>
            </div>
          </dl>
        </CardContent>
      </Card>

      {/* Khối 8 — | Tổng hợp kết quả */}
      <Card aria-label="Khối 8: Tổng hợp kết quả">
        <CardContent className="space-y-3 p-4">
          <div className="flex flex-wrap items-center justify-between gap-2 border-l-2 border-primary pl-2.5">
            <h3 className="text-sm font-semibold text-foreground">Tổng hợp kết quả</h3>
            {envelope ? (
              <span className="inline-flex items-center gap-1 text-xs text-muted-foreground tabular-nums">
                {activeVerdict === "PASS" ? (
                  <CheckCircle2 className="size-3.5 text-emerald-600" aria-hidden="true" />
                ) : (
                  <Info className="size-3.5 text-primary" aria-hidden="true" />
                )}
                <span>{envelope.warnings.length} lưu ý thống kê</span>
              </span>
            ) : null}
          </div>

          {table && table.rows.length > 0 ? (
            <div className="clinical-table-wrap" tabIndex={0}>
              <table className="clinical-table">
                <caption className="sr-only">
                  Bảng tổng hợp kết quả chuẩn {protocol.name_vi}
                </caption>
                <thead>
                  <tr>
                    <th scope="col">{table.headers[0]}</th>
                    <th scope="col" className="num-col">{table.headers[1]}</th>
                    <th scope="col" className="num-col">{table.headers[2]}</th>
                    <th scope="col" className="num-col">{table.headers[3]}</th>
                    <th scope="col">{table.headers[4]}</th>
                  </tr>
                </thead>
                <tbody>
                  {table.rows.map((row, idx) => (
                    <tr key={`${row.label}-${idx}`}>
                      <th scope="row" className="font-medium">{row.label}</th>
                      <td className="num-col">{row.metricA}</td>
                      <td className="num-col">{row.metricB}</td>
                      <td className="num-col">{row.metricC}</td>
                      <td>{row.status}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : (
            <p className="rounded-md border border-dashed border-border bg-background/50 p-4 text-center text-xs text-muted-foreground">
              {permissions.isViewer ? (
                "Chưa có kết quả tính toán cho chuẩn này trong hồ sơ."
              ) : (
                <>
                  Chưa có kết quả tính toán cho chuẩn này. Nhập số liệu ở Khối 9 bên dưới rồi bấm{" "}
                  <strong>Chạy thử</strong> hoặc <strong>Tính toán &amp; Lưu</strong>.
                </>
              )}
            </p>
          )}

          {envelope && envelope.warnings.length > 0 ? (
            <div
              role="status"
              className="rounded-md border border-amber-200 bg-amber-50/70 p-3 text-xs text-amber-950"
            >
              <p className="flex items-center gap-1.5 font-semibold">
                <AlertCircle className="size-3.5 text-amber-700" aria-hidden="true" />
                <span>Cảnh báo &amp; ghi nhận thống kê</span>
              </p>
              <ul className="mt-1.5 list-disc space-y-1 pl-4">
                {envelope.warnings.map((w, idx) => (
                  <li key={`${w}-${idx}`}>{translateWarning(w)}</li>
                ))}
              </ul>
            </div>
          ) : null}
        </CardContent>
      </Card>
    </div>
  );
}
