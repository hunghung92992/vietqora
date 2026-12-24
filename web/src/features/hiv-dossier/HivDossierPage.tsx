import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import { CheckCircle2, Loader2 } from "lucide-react";
import { AccessDeniedCard } from "@/components/auth/AccessDeniedCard";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { ModalDialog } from "@/components/ui/modal-dialog";
import { useAuth } from "@/contexts/auth-context";
import { ApiError } from "@/lib/api";
import { hivDossierApi } from "./api";
import { HivChecklistAndDetail } from "./HivChecklistAndDetail";
import { HivDrawerSidebar } from "./HivDrawerSidebar";
import { HivEvidenceFormModal } from "./HivEvidenceFormModal";
import { HivEvidencePreviewModal } from "./HivEvidencePreviewModal";
import { HivHeaderBar } from "./HivHeaderBar";
import { HivStorageBoxTab } from "./HivStorageBoxTab";
import { HivStrategyPanelTab } from "./HivStrategyPanelTab";
import { HivTemplatesTab } from "./HivTemplatesTab";
import {
  canEditHivDossier,
  canEditHivDrawer,
  canManageHivCabinet,
  canReopenHivCabinet,
  hasHivDossierAccess,
} from "./permissions";
import type { HivEvidenceDto } from "./types";
import { useHivMutations } from "./useHivMutations";

type WorkspaceTab = "checklist" | "evidence" | "strategy" | "storage" | "templates";
const CURRENT_YEAR = new Date().getFullYear();

export function HivDossierPage() {
  const { me } = useAuth();
  const tenantId = me?.tenant.id ?? "";
  const [year, setYear] = React.useState(CURRENT_YEAR);
  const [selectedDrawer, setSelectedDrawer] = React.useState(1);
  const [activeTab, setActiveTab] = React.useState<WorkspaceTab>("checklist");
  const [selectedItemCode, setSelectedItemCode] = React.useState<string | null>(null);
  const [inspectorMode, setInspectorMode] = React.useState(false);
  const [banner, setBanner] = React.useState<string | null>(null);
  const [formOpen, setFormOpen] = React.useState(false);
  const [formItemCode, setFormItemCode] = React.useState("1.1");
  const [editingEv, setEditingEv] = React.useState<HivEvidenceDto | null>(null);
  const [previewEv, setPreviewEv] = React.useState<HivEvidenceDto | null>(null);
  const [confirmLock, setConfirmLock] = React.useState(false);
  const [reopenOpen, setReopenOpen] = React.useState(false);
  const [reopenReason, setReopenReason] = React.useState("");

  const allowed = hasHivDossierAccess(me);
  const canEditAny = canEditHivDossier(me) && !inspectorMode;
  const canLock = canManageHivCabinet(me) && !inspectorMode;
  const canEditSelectedDrawer = canEditHivDrawer(me, selectedDrawer) && !inspectorMode;
  const canEditStrategy = canEditHivDrawer(me, 4) && !inspectorMode;
  const canEditStorage = canEditHivDrawer(me, 5) && !inspectorMode;
  const canReopen = canReopenHivCabinet(me) && !inspectorMode;

  const cabQuery = useQuery({ queryKey: ["hiv-cabinet", tenantId, year], queryFn: () => hivDossierApi.getCabinet(year), enabled: Boolean(tenantId && allowed) });
  const evQuery = useQuery({ queryKey: ["hiv-evidence", tenantId], queryFn: () => hivDossierApi.listEvidence(), enabled: Boolean(tenantId && allowed) });
  const panelsQuery = useQuery({ queryKey: ["hiv-strategy-panels", tenantId], queryFn: () => hivDossierApi.listStrategyPanels(), enabled: Boolean(tenantId && allowed && activeTab === "strategy") });
  const boxesQuery = useQuery({ queryKey: ["hiv-storage-boxes", tenantId], queryFn: () => hivDossierApi.listStorageBoxes(), enabled: Boolean(tenantId && allowed && activeTab === "storage") });
  const logsQuery = useQuery({ queryKey: ["hiv-specimen-logs", tenantId], queryFn: () => hivDossierApi.listSpecimenLogs(), enabled: Boolean(tenantId && allowed && activeTab === "storage") });

  const mut = useHivMutations(tenantId, year, (msg) => setBanner(msg));

  if (!allowed) {
    return (
      <AccessDeniedCard
        moduleCode="MOD-004-HIV"
        requiredPermission="MOD-004"
        reason="Phòng xét nghiệm chưa kích hoạt phân hệ Tủ hồ sơ (MOD-004) cho Tủ Hồ sơ Khẳng định HIV."
      />
    );
  }

  const data = cabQuery.data;
  const isLocked = data?.cabinet.status === "LOCKED";
  const currentDrawer = data?.drawers.find((d) => d.drawer_no === selectedDrawer) ?? data?.drawers[0];
  const drawerItems = (data?.evaluations ?? []).filter((e) => e.drawer_no === selectedDrawer);
  const anyError =
    cabQuery.error || evQuery.error || mut.evalMut.error || mut.lockMut.error || mut.reopenMut.error || mut.exportXlsxMut.error || mut.exportZipMut.error;

  const openAddEvidence = (code: string) => {
    setEditingEv(null);
    setFormItemCode(code);
    setFormOpen(true);
  };

  return (
    <div className="space-y-4">
      <HivHeaderBar
        year={year}
        data={data}
        evidenceCount={(evQuery.data ?? []).length}
        isLocked={Boolean(isLocked)}
        inspectorMode={inspectorMode}
        canEdit={canEditAny}
        canLock={canLock}
        canReopen={canReopen}
        inheritBusy={mut.inheritMut.isPending}
        xlsxBusy={mut.exportXlsxMut.isPending}
        zipBusy={mut.exportZipMut.isPending}
        verifyBusy={mut.verifyMut.isPending}
        onYearChange={(y) => { setYear(y); setSelectedItemCode(null); }}
        onToggleInspector={() => setInspectorMode((v) => !v)}
        onInherit={() => mut.inheritMut.mutate()}
        onExportXlsx={() => mut.exportXlsxMut.mutate()}
        onExportZip={() => mut.exportZipMut.mutate()}
        onVerify={() => mut.verifyMut.mutate()}
        onOpenLock={() => setConfirmLock(true)}
        onOpenReopen={() => setReopenOpen(true)}
      />

      {banner && (
        <Alert>
          <CheckCircle2 className="size-4 text-primary" />
          <AlertDescription className="flex items-center justify-between gap-2 text-xs">
            <span>{banner}</span>
            <button type="button" onClick={() => setBanner(null)} className="text-muted-foreground underline">Đóng</button>
          </AlertDescription>
        </Alert>
      )}
      {anyError && (
        <Alert variant="destructive">
          <AlertDescription className="text-xs">
            {anyError instanceof ApiError ? anyError.detail : "Không thể tải hoặc cập nhật dữ liệu Tủ hồ sơ HIV."}
          </AlertDescription>
        </Alert>
      )}

      {cabQuery.isLoading ? (
        <div className="flex items-center justify-center gap-2 py-14 text-sm text-muted-foreground">
          <Loader2 className="size-4 animate-spin text-primary" /> Đang tải Tủ hồ sơ Khẳng định HIV…
        </div>
      ) : data ? (
        <div className="grid gap-4 lg:grid-cols-[270px_minmax(0,1fr)]">
          <HivDrawerSidebar
            drawers={data.drawers}
            selectedDrawer={selectedDrawer}
            onSelect={(no) => {
              setSelectedDrawer(no);
              setSelectedItemCode(null);
              if (activeTab !== "checklist" && activeTab !== "evidence") setActiveTab("checklist");
            }}
          />

          <div className="min-w-0 space-y-3">
            <div className="flex flex-wrap gap-1.5 rounded-xl border border-border bg-card p-1.5" role="tablist">
              {(
                [
                  ["checklist", "Mục hồ sơ"],
                  ["evidence", "Minh chứng"],
                  ["strategy", "Chiến Lược III"],
                  ["storage", "Hộp lưu -20°C & Nhật ký"],
                  ["templates", "Biểu Mẫu"],
                ] as const
              ).map(([key, label]) => (
                <button
                  key={key}
                  type="button"
                  role="tab"
                  aria-selected={activeTab === key}
                  onClick={() => { setActiveTab(key); setSelectedItemCode(null); }}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                    activeTab === key ? "bg-primary text-primary-foreground" : "text-muted-foreground hover:bg-muted"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            {(activeTab === "checklist" || activeTab === "evidence") && currentDrawer && (
              <HivChecklistAndDetail
                mode={activeTab}
                fiscalYear={year}
                drawerTitle={currentDrawer.title}
                drawerLegalRef={currentDrawer.legal_ref}
                drawerItems={drawerItems}
                allItems={data.evaluations}
                evidences={evQuery.data ?? []}
                selectedItemCode={selectedItemCode}
                canEdit={canEditSelectedDrawer}
                isLocked={Boolean(isLocked)}
                busy={mut.evalMut.isPending || mut.patchEvMut.isPending}
                onSelectItem={setSelectedItemCode}
                onSaveEval={(itemCode, status, comment) => mut.evalMut.mutateAsync({ itemCode, status, comment })}
                onOpenAddEvidence={openAddEvidence}
                onEditEvidence={(ev) => { setEditingEv(ev); setFormItemCode(ev.item_code); setFormOpen(true); }}
                onPreviewEvidence={setPreviewEv}
                onChangeEvidenceStatus={(id, status) => mut.patchEvMut.mutateAsync({ id, payload: { status } })}
              />
            )}

            {activeTab === "strategy" && (
              <HivStrategyPanelTab
                panels={panelsQuery.data ?? []}
                canEdit={canEditStrategy}
                busy={mut.createPanelMut.isPending || mut.patchPanelMut.isPending}
                onCreate={(p) => mut.createPanelMut.mutateAsync(p)}
                onToggleStatus={(id, status) => mut.patchPanelMut.mutateAsync({ id, payload: { status } })}
              />
            )}

            {activeTab === "storage" && (
              <HivStorageBoxTab
                boxes={boxesQuery.data ?? []}
                logs={logsQuery.data ?? []}
                canEdit={canEditStorage}
                busy={mut.createBoxMut.isPending || mut.patchBoxMut.isPending || mut.createLogMut.isPending}
                onCreateBox={(p) => mut.createBoxMut.mutateAsync(p)}
                onUpdateBoxSlots={(id, slots_json) => mut.patchBoxMut.mutateAsync({ id, slots_json })}
                onCreateLog={(p) => mut.createLogMut.mutateAsync(p)}
              />
            )}

            {activeTab === "templates" && (
              <HivTemplatesTab
                templates={data.templates}
                downloadingCode={mut.exportDocxMut.isPending ? mut.exportDocxMut.variables ?? null : null}
                onDownload={(code) => mut.exportDocxMut.mutate(code)}
              />
            )}
          </div>
        </div>
      ) : null}

      <HivEvidenceFormModal
        open={formOpen}
        tenantId={tenantId}
        year={year}
        defaultItemCode={formItemCode}
        allItems={data?.evaluations ?? []}
        editingItem={editingEv}
        busy={mut.createEvMut.isPending || mut.patchEvMut.isPending}
        onClose={() => setFormOpen(false)}
        onCreate={(p) => mut.createEvMut.mutateAsync(p)}
        onUpdate={(id, payload) => mut.patchEvMut.mutateAsync({ id, payload })}
      />

      <HivEvidencePreviewModal
        item={previewEv}
        fiscalYear={year}
        onClose={() => setPreviewEv(null)}
        onSelectRelatedItem={(code) => {
          const target = data?.evaluations.find((i) => i.item_code === code);
          if (target) setSelectedDrawer(target.drawer_no);
          setSelectedItemCode(code);
          setActiveTab("evidence");
          setPreviewEv(null);
        }}
      />

      <ConfirmDialog
        open={confirmLock}
        title={`Chốt khóa bất biến Tủ hồ sơ HIV năm ${year}?`}
        description="Hệ thống sẽ đóng dấu SHA-256 toàn bộ 32 mục đánh giá và minh chứng đang hiệu lực. Sau khi khóa chỉ người có quyền REOPEN_LOCKED_PERIOD mới có thể mở lại."
        confirmLabel="Chốt khóa SHA-256"
        busy={mut.lockMut.isPending}
        onClose={() => setConfirmLock(false)}
        onConfirm={() => void mut.lockMut.mutateAsync().finally(() => setConfirmLock(false))}
      />

      <ModalDialog
        open={reopenOpen}
        title={`Mở khóa Tủ hồ sơ HIV năm ${year}`}
        description="Vui lòng nhập lý do mở khóa (tối thiểu 6 ký tự) để ghi vào nhật ký kiểm toán rủi ro cao."
        onClose={() => setReopenOpen(false)}
      >
        <div className="space-y-4">
          <Input
            value={reopenReason}
            onChange={(e) => setReopenReason(e.target.value)}
            placeholder="VD: Bổ sung biên bản tái thẩm định theo yêu cầu Sở Y tế"
          />
          <div className="flex justify-end gap-2">
            <Button size="sm" variant="outline" onClick={() => setReopenOpen(false)}>Hủy</Button>
            <Button
              size="sm"
              disabled={mut.reopenMut.isPending || reopenReason.trim().length < 6}
              onClick={() => void mut.reopenMut.mutateAsync(reopenReason.trim()).then(() => { setReopenReason(""); setReopenOpen(false); })}
            >
              Xác nhận mở khóa
            </Button>
          </div>
        </div>
      </ModalDialog>
    </div>
  );
}
