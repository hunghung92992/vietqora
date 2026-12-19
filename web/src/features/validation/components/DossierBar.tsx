import { Link } from "react-router-dom";
import {
  AlertTriangle,
  CheckCircle2,
  ExternalLink,
  FileDown,
  LockKeyhole,
  Pencil,
  Plus,
  RotateCcw,
  ShieldCheck,
  ShieldX,
  XCircle,
} from "lucide-react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Select } from "@/components/ui/select";
import { isDossierEditableStatus } from "../permissions";
import type {
  DossierDetailDto,
  DossierSummaryDto,
  ProtocolCatalogItem,
  ValidationPermissions,
  VerifyHashResponse,
} from "../types";
import {
  dossierStatusMeta,
  lotQcStatusMeta,
  targetTypeLabel,
  verdictBadgeMeta,
} from "../utils";
import { ProtocolGroupGrid } from "./ProtocolGroupGrid";

export type LifecycleAction = "approve" | "reject" | "lock" | "reopen";

export interface DossierBarProps {
  dossiers: DossierSummaryDto[];
  selectedDossierId: string;
  dossier: DossierDetailDto | null;
  draftHasSample: boolean;
  statusFilter: string;
  targetFilter: string;
  protocols: ProtocolCatalogItem[];
  protocolsLoading: boolean;
  activeProtocol: string;
  permissions: ValidationPermissions;
  verifyResult: VerifyHashResponse | null;
  verifyBusy: boolean;
  exportBusy: boolean;
  onStatusFilterChange: (value: string) => void;
  onTargetFilterChange: (value: string) => void;
  onSelectDossier: (id: string) => void;
  onSelectProtocol: (code: string) => void;
  onOpenCreate: () => void;
  onOpenEdit: () => void;
  onOpenLifecycle: (action: LifecycleAction) => void;
  onVerifyHash: () => void;
  onExport: (format: "docx" | "xlsx" | "zip") => void;
}

export function DossierBar({
  dossiers,
  selectedDossierId,
  dossier,
  draftHasSample,
  statusFilter,
  targetFilter,
  protocols,
  protocolsLoading,
  activeProtocol,
  permissions,
  verifyResult,
  verifyBusy,
  exportBusy,
  onStatusFilterChange,
  onTargetFilterChange,
  onSelectDossier,
  onSelectProtocol,
  onOpenCreate,
  onOpenEdit,
  onOpenLifecycle,
  onVerifyHash,
  onExport,
}: DossierBarProps) {
  const editable = isDossierEditableStatus(dossier?.status);
  const hasPendingStudy = (dossier?.studies ?? []).some(
    (s) => !s.verdict || s.verdict === "PENDING",
  );
  const lockBlockReason = !dossier
    ? "Chưa chọn hồ sơ."
    : dossier.studies.length === 0
      ? "Chưa có nghiên cứu nào trong hồ sơ (cần ít nhất 1 chuẩn đã tính toán)."
      : dossier.has_sample_data || draftHasSample
        ? "Hồ sơ đang chứa dữ liệu ví dụ — cần thay bằng dữ liệu thật trước khi chốt khóa."
        : hasPendingStudy
          ? "Còn chuẩn ở trạng thái Chờ tính — hãy chạy tính toán đầy đủ trước khi chốt."
          : null;

  const statusInfo = dossier ? dossierStatusMeta(dossier.status) : null;
  const verdictInfo = dossier?.overall_verdict ? verdictBadgeMeta(dossier.overall_verdict) : null;
  const lotMeta = dossier?.inventory_lot ? lotQcStatusMeta(dossier.inventory_lot.extra) : null;

  return (
    <Card aria-label="Khối 1: Thanh hồ sơ và nhóm phương pháp">
      <CardContent className="space-y-4 p-4">
        <div className="flex flex-col gap-3 lg:flex-row lg:items-end lg:justify-between">
          <div className="grid flex-1 gap-2 sm:grid-cols-2 lg:grid-cols-[minmax(220px,1.5fr)_minmax(140px,0.7fr)_minmax(150px,0.8fr)]">
            <label className="space-y-1 text-xs font-medium text-muted-foreground">
              <span>Hồ sơ xác nhận</span>
              <Select aria-label="Chọn hồ sơ xác nhận" value={selectedDossierId} onChange={(e) => onSelectDossier(e.target.value)}>
                {dossiers.length === 0 ? (
                  <option value="">Chưa có hồ sơ phù hợp</option>
                ) : (
                  dossiers.map((item) => (
                    <option key={item.id} value={item.id}>
                      {item.dossier_code} — {item.title || targetTypeLabel(item.target_type)}
                    </option>
                  ))
                )}
              </Select>
            </label>

            <label className="space-y-1 text-xs font-medium text-muted-foreground">
              <span>Trạng thái</span>
              <Select aria-label="Lọc theo trạng thái hồ sơ" value={statusFilter} onChange={(e) => onStatusFilterChange(e.target.value)}>
                <option value="">Tất cả trạng thái</option>
                <option value="DRAFT">Đang soạn</option>
                <option value="REVIEW">Chờ soát xét</option>
                <option value="APPROVED">Đã phê duyệt</option>
                <option value="LOCKED">Đã khóa SHA-256</option>
                <option value="REJECTED">Từ chối</option>
              </Select>
            </label>

            <label className="space-y-1 text-xs font-medium text-muted-foreground">
              <span>Đối tượng</span>
              <Select aria-label="Lọc theo loại đối tượng" value={targetFilter} onChange={(e) => onTargetFilterChange(e.target.value)}>
                <option value="">Tất cả đối tượng</option>
                <option value="METHOD">Phương pháp XN</option>
                <option value="REAGENT_LOT">Lô Hóa chất / Sinh phẩm</option>
                <option value="CONSUMABLE">Vật tư tiêu hao</option>
              </Select>
            </label>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {permissions.canWrite ? (
              <Button type="button" size="sm" onClick={onOpenCreate}>
                <Plus className="size-4" aria-hidden="true" />
                <span>Hồ sơ mới</span>
              </Button>
            ) : null}
            {permissions.canWrite && dossier && editable ? (
              <Button type="button" variant="outline" size="sm" onClick={onOpenEdit}>
                <Pencil className="size-3.5" aria-hidden="true" />
                <span>Sửa hồ sơ</span>
              </Button>
            ) : null}
            {permissions.canApproveOrLock && dossier && editable ? (
              <>
                <Button type="button" variant="outline" size="sm" disabled={Boolean(lockBlockReason)} title={lockBlockReason ?? "Phê duyệt kết luận hồ sơ"} onClick={() => onOpenLifecycle("approve")}>
                  <CheckCircle2 className="size-3.5" aria-hidden="true" />
                  <span>Phê duyệt</span>
                </Button>
                <Button type="button" variant="outline" size="sm" onClick={() => onOpenLifecycle("reject")}>
                  <XCircle className="size-3.5 text-destructive" aria-hidden="true" />
                  <span>Từ chối</span>
                </Button>
              </>
            ) : null}
            {permissions.canApproveOrLock && dossier && (editable || dossier.status === "APPROVED") ? (
              <Button type="button" size="sm" className="bg-purple-700 text-white hover:bg-purple-800" disabled={Boolean(lockBlockReason)} title={lockBlockReason ?? "Chốt khóa bất biến SHA-256 và đồng bộ Lô Kho"} onClick={() => onOpenLifecycle("lock")}>
                <LockKeyhole className="size-3.5" aria-hidden="true" />
                <span>Chốt &amp; Ký duyệt</span>
              </Button>
            ) : null}
            {permissions.canReopen && dossier?.status === "LOCKED" ? (
              <Button type="button" variant="outline" size="sm" onClick={() => onOpenLifecycle("reopen")}>
                <RotateCcw className="size-3.5" aria-hidden="true" />
                <span>Mở khóa</span>
              </Button>
            ) : null}
            {dossier ? (
              <>
                <Button type="button" variant="outline" size="sm" disabled={verifyBusy} onClick={onVerifyHash}>
                  <ShieldCheck className="size-3.5" aria-hidden="true" />
                  <span>{verifyBusy ? "Đang kiểm tra…" : "Kiểm tra mã (SHA-256)"}</span>
                </Button>
                <div className="flex flex-wrap items-center gap-1" aria-label="Xuất báo cáo">
                  <Button type="button" variant="ghost" size="sm" disabled={exportBusy} onClick={() => onExport("docx")}>
                    <FileDown className="size-3.5" aria-hidden="true" />
                    <span>{exportBusy ? "Đang xuất…" : "Xuất DOCX"}</span>
                  </Button>
                  <Button type="button" variant="ghost" size="sm" disabled={exportBusy} onClick={() => onExport("xlsx")}>
                    <FileDown className="size-3.5" aria-hidden="true" /><span>Xuất Excel</span>
                  </Button>
                  <Button type="button" variant="ghost" size="sm" disabled={exportBusy} onClick={() => onExport("zip")}>
                    <FileDown className="size-3.5" aria-hidden="true" /><span>Xuất ZIP</span>
                  </Button>
                </div>
              </>
            ) : null}
          </div>
        </div>

        {dossier ? (
          <div className="flex flex-wrap items-center gap-2 border-t border-border pt-3 text-xs">
            <Badge variant="outline" className={statusInfo?.className}>{statusInfo?.label}</Badge>
            {verdictInfo ? <Badge variant="outline" className={verdictInfo.className}>Kết luận: {verdictInfo.label}</Badge> : null}
            <Badge variant="secondary">{targetTypeLabel(dossier.target_type)}</Badge>
            {dossier.equipment ? <Badge variant="outline">Thiết bị: {dossier.equipment.code} · {dossier.equipment.name}</Badge> : null}
            {dossier.test ? <Badge variant="outline">Chỉ tiêu: {dossier.test.code} · {dossier.test.name}{dossier.test.extra ? ` (${dossier.test.extra})` : ""}</Badge> : null}
            {dossier.inventory_lot && lotMeta ? <Badge variant="outline" className={lotMeta.className}>{lotMeta.label} ({dossier.inventory_lot.code})</Badge> : null}
            {dossier.capa_ticket ? (
              <Link to="/capa" className="inline-flex items-center gap-1 rounded-full border border-red-200 bg-red-50 px-2.5 py-0.5 text-xs font-medium text-red-800 hover:bg-red-100">
                <span>Phiếu SKPH: {dossier.capa_ticket.code}</span>
                <ExternalLink className="size-3" aria-hidden="true" />
              </Link>
            ) : null}
            <span className="ml-auto text-muted-foreground tabular-nums">{dossier.studies.length} chuẩn · {dossier.evidence_count} tệp minh chứng</span>
          </div>
        ) : null}

        {dossier && lockBlockReason && permissions.canApproveOrLock && (editable || dossier.status === "APPROVED") ? (
          <p className="flex items-start gap-1.5 text-xs text-amber-800">
            <AlertTriangle className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
            <span>Lưu ý chốt khóa: {lockBlockReason}</span>
          </p>
        ) : null}

        {verifyResult && verifyResult.dossier_id === dossier?.id ? (
          <Alert role="status" className={verifyResult.valid ? "border-purple-200 bg-purple-50 text-purple-950" : "border-amber-200 bg-amber-50 text-amber-950"}>
            <AlertDescription className="space-y-1 text-xs">
              <div className="flex flex-wrap items-center gap-2 font-medium">
                {verifyResult.valid ? <ShieldCheck className="size-4 text-purple-700" aria-hidden="true" /> : <ShieldX className="size-4 text-amber-700" aria-hidden="true" />}
                <span>
                  {verifyResult.valid
                    ? "Toàn vẹn SHA-256 hợp lệ — Hồ sơ bất biến không bị sửa đổi."
                    : verifyResult.stored_hash
                      ? "Cảnh báo: Mã SHA-256 tính lại không khớp với mã đã lưu!"
                      : "Hồ sơ chưa chốt khóa bất biến nên chưa có mã SHA-256 niêm phong."}
                </span>
              </div>
              <p className="break-all font-mono text-[11px]">Mã tính toán: {verifyResult.computed_hash}</p>
              {verifyResult.stored_hash ? <p className="break-all font-mono text-[11px]">Mã niêm phong: {verifyResult.stored_hash}</p> : null}
            </AlertDescription>
          </Alert>
        ) : null}

        <ProtocolGroupGrid
          protocols={protocols}
          isLoading={protocolsLoading}
          studies={dossier?.studies ?? []}
          activeProtocol={activeProtocol}
          isSimplified={permissions.isSimplified}
          onSelectProtocol={onSelectProtocol}
        />
      </CardContent>
    </Card>
  );
}
