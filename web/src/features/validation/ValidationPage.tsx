import * as React from "react";
import { Calculator, Loader2, Play, Save } from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { ErrorBoundary } from "@/components/ui/error-boundary";
import { DossierBar } from "./components/DossierBar";
import { DossierFormDrawer } from "./components/DossierFormDrawer";
import { LifecycleDialogs } from "./components/LifecycleDialogs";
import { StudyToolbar } from "./components/StudyToolbar";
import { StudyEvidenceSection } from "./components/StudyEvidenceSection";
import { StudyGuidanceBlocks } from "./components/StudyGuidanceBlocks";
import { ValidationGuideEditorDrawer } from "./components/ValidationGuideEditorDrawer";
import { StudySummaryCard } from "./components/StudySummaryCard";
import { useValidationExport } from "./useValidationExport";
import { useValidationWorkspace } from "./useValidationWorkspace";
import { formatValidationError } from "./utils";
const ValidationChartPanel = React.lazy(() =>
  import("./charts/ValidationChartPanel").then((m) => ({
    default: m.ValidationChartPanel,
  })),
);
export function ValidationPage() {
  const ws = useValidationWorkspace();
  const validationExport = useValidationExport(ws.selectedDossierId, ws.setNotice);
  const [guideEditorProtocol, setGuideEditorProtocol] = React.useState<string | null>(null);
  if (!ws.labReady) {
    return (
      <Card>
        <CardContent className="p-8 text-center text-sm text-muted-foreground">
          Vui lòng chọn một phòng xét nghiệm trước khi mở phân hệ Xác nhận Giá trị Sử dụng.
        </CardContent>
      </Card>
    );
  }
  const EditorComponent = ws.plugin?.Component;
  return (
    <div className="space-y-4">
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <h1 className="text-xl font-semibold tracking-tight text-foreground md:text-2xl">
            Xác nhận Giá trị Sử dụng Phương pháp, Sinh phẩm &amp; Hóa chất
          </h1>
          <p className="mt-1 max-w-3xl text-sm text-muted-foreground">
            Đầy đủ 22 chuẩn CLSI/ISO thuộc ba nhóm, liên thông độ không đảm bảo đo và nghiệm thu lô kho.
          </p>
        </div>
        <Badge variant={ws.permissions.isViewer ? "secondary" : "outline"}>
          {ws.permissions.isViewer ? "Chỉ xem" : "Đang vận hành"}
        </Badge>
      </header>
      {ws.notice ? (
        <Alert role="status">
          <AlertDescription className="text-xs">{ws.notice}</AlertDescription>
        </Alert>
      ) : null}
      {ws.protocolsQuery.isError || ws.guidesQuery.isError || ws.dossiersQuery.isError || ws.dossierQuery.isError ? (
        <Alert variant="destructive" role="alert">
          <AlertDescription className="text-xs">
            {formatValidationError(
              ws.protocolsQuery.error ?? ws.guidesQuery.error ?? ws.dossiersQuery.error ?? ws.dossierQuery.error,
            )}
          </AlertDescription>
        </Alert>
      ) : null}
      <DossierBar
        dossiers={ws.dossiers}
        selectedDossierId={ws.selectedDossierId}
        dossier={ws.dossier}
        draftHasSample={ws.draftIsSample}
        statusFilter={ws.statusFilter}
        targetFilter={ws.targetFilter}
        protocols={ws.protocols}
        protocolsLoading={ws.protocolsQuery.isPending}
        activeProtocol={ws.activeProtocol}
        permissions={ws.permissions}
        verifyResult={ws.verifyResult}
        verifyBusy={ws.verifyMut.isPending}
        exportBusy={validationExport.exportBusy}
        onStatusFilterChange={(val) => {
          ws.setStatusFilter(val);
          ws.setSelectedDossierId("");
        }}
        onTargetFilterChange={(val) => {
          ws.setTargetFilter(val);
          ws.setSelectedDossierId("");
        }}
        onSelectDossier={(id) => {
          ws.setSelectedDossierId(id);
          ws.setVerifyResult(null);
        }}
        onSelectProtocol={ws.setActiveProtocol}
        onOpenCreate={() => ws.setDrawerMode("create")}
        onOpenEdit={() => ws.setDrawerMode("edit")}
        onOpenLifecycle={(act) => {
          ws.lifecycleMut.reset();
          ws.setLifecycleAction(act);
        }}
        onVerifyHash={() => ws.verifyMut.mutate()}
        onExport={(format) => void validationExport.exportDossier(format)}
      />
      <StudyGuidanceBlocks
        protocolCode={ws.activeProtocol}
        dossier={ws.dossier}
        currentIsSampleData={ws.draftIsSample}
        canEdit={ws.canEditStudy}
        guideOverride={ws.guidesByProtocol.get(ws.activeProtocol.toUpperCase())}
        canEditGuides={ws.permissions.canEditGuides}
        onEditGuide={() => {
          setGuideEditorProtocol(ws.activeProtocol);
        }}
        muPullBusy={ws.muPullMut.isPending}
        muPullData={ws.muPullData}
        onPullMu={() => ws.muPullMut.mutate({})}
        onSelectProtocol={ws.setActiveProtocol}
        onSwitchToRealData={() => {
          ws.setDraftIsSample(false);
          ws.setNotice(
            "Đã chuyển sang chế độ dữ liệu thật — bấm Tính toán & Lưu để cập nhật hồ sơ.",
          );
        }}
      />
      {guideEditorProtocol ? (
        <ValidationGuideEditorDrawer
          key={guideEditorProtocol}
          open
          protocolCode={guideEditorProtocol}
          guide={ws.guidesByProtocol.get(guideEditorProtocol.toUpperCase())}
          onClose={() => setGuideEditorProtocol(null)}
          onSaved={() => void ws.guidesQuery.refetch()}
        />
      ) : null}
      <StudyToolbar
        protocol={ws.activeProto}
        canEdit={ws.canEditStudy}
        permissions={ws.permissions}
        pullBusy={ws.muPullMut.isPending}
        clearBusy={ws.clearStudyMut.isPending}
        onPullSource={ws.handlePullSource}
        onApplyExcelPaste={ws.handleApplyExcelPaste}
        onLoadSample={ws.handleLoadSample}
        onClearData={() => ws.clearStudyMut.mutate()}
      />
      <StudySummaryCard
        protocol={ws.activeProto}
        dossier={ws.dossier}
        study={ws.currentStudy}
        draftIsSample={ws.draftIsSample}
        envelope={ws.activeEnvelope}
        activeVerdict={ws.activeVerdict}
        isPreviewOnly={Boolean(ws.previewResult)}
        permissions={ws.permissions}
        inputPayload={ws.draftInput}
      />
      {/* Khối 9 — Thân Nhập liệu Plugin, Biểu đồ ECharts & Bằng chứng đính kèm */}
      <Card aria-label="Khối 9: Nhập liệu chi tiết, biểu đồ và bằng chứng">
        <CardContent className="space-y-5 p-4">
          <div className="flex flex-wrap items-center justify-between gap-2 border-l-2 border-primary pl-2.5">
            <h3 className="text-sm font-semibold text-foreground">
              Nhập liệu &amp; phân tích chi tiết
            </h3>
            {ws.canEditStudy ? (
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={ws.computeMut.isPending || ws.saveStudyMut.isPending}
                  onClick={() => ws.computeMut.mutate()}
                >
                  <Play className="size-3.5" aria-hidden="true" />
                  <span>{ws.computeMut.isPending ? "Đang chạy thử…" : "Chạy thử"}</span>
                </Button>
                <Button
                  type="button"
                  size="sm"
                  disabled={ws.saveStudyMut.isPending || ws.computeMut.isPending || Object.keys(ws.draftInput).length === 0}
                  onClick={() =>
                    ws.saveStudyMut.mutate({
                      isSample: ws.draftIsSample,
                      payload: ws.draftInput,
                      runCompute: true,
                    })
                  }
                >
                  {ws.saveStudyMut.isPending ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <Save className="size-3.5" aria-hidden="true" />
                  )}
                  <span>{ws.saveStudyMut.isPending ? "Đang lưu…" : "Tính toán & Lưu"}</span>
                </Button>
              </div>
            ) : null}
          </div>
          {ws.actionError ? (
            <Alert variant="destructive" role="alert">
              <AlertDescription className="text-xs">{ws.actionError}</AlertDescription>
            </Alert>
          ) : null}
          {!ws.dossier ? (
            <div className="flex flex-col items-center justify-center gap-2 rounded-md border border-dashed border-border bg-background/60 p-6 text-center text-xs text-muted-foreground">
              <Calculator className="size-5 text-primary" aria-hidden="true" />
              <p>{ws.permissions.canWrite ? "Chưa có hồ sơ xác nhận nào. Tạo hồ sơ mới để bắt đầu nhập liệu và lưu kết quả." : "Chưa có hồ sơ để tra cứu."}</p>
              {ws.permissions.canWrite ? (
                <Button type="button" size="sm" onClick={() => ws.setDrawerMode("create")}>
                  Tạo hồ sơ đầu tiên
                </Button>
              ) : null}
            </div>
          ) : EditorComponent ? (
            <EditorComponent
              key={`${ws.selectedDossierId ?? "none"}:${ws.activeProtocol}`}
              value={ws.draftInput}
              disabled={!ws.canEditStudy}
              onChange={(next) => {
                if (!ws.canEditStudy) return;
                ws.setDraftInput(next);
                ws.setPreviewResult(null);
              }}
              muPullData={ws.muPullData}
              muPullBusy={ws.muPullMut.isPending}
              onPullMu={(opts) => ws.muPullMut.mutate(opts)}
            />
          ) : (
            <p className="text-xs text-muted-foreground">
              Biểu mẫu chuẩn {ws.activeProtocol} đang được cập nhật trong hệ thống Plugin.
            </p>
          )}
          <div className="space-y-2 border-t border-border pt-4">
            <div className="border-l-2 border-primary pl-2.5">
              <h4 className="text-sm font-semibold text-foreground">
                Biểu đồ phân tích thống kê
              </h4>
            </div>
            <ErrorBoundary
              fallback={
                <Alert variant="destructive" role="alert">
                  <AlertDescription className="text-xs">
                    Không thể hiển thị biểu đồ phân tích cho chuẩn này.
                  </AlertDescription>
                </Alert>
              }
            >
              <React.Suspense
                fallback={
                  <div
                    role="status"
                    className="flex min-h-36 items-center justify-center gap-2 text-xs text-muted-foreground"
                  >
                    <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                    <span>Đang tải biểu đồ phân tích…</span>
                  </div>
                }
              >
                <ValidationChartPanel
                  protocolCode={ws.activeProtocol}
                  inputPayload={ws.draftInput}
                  metrics={ws.activeEnvelope?.metrics ?? null}
                />
              </React.Suspense>
            </ErrorBoundary>
          </div>
          <StudyEvidenceSection
            dossier={ws.dossier}
            protocolCode={ws.activeProtocol}
            permissions={ws.permissions}
          />
        </CardContent>
      </Card>
      <DossierFormDrawer
        open={ws.drawerMode !== null}
        mode={ws.drawerMode ?? "create"}
        dossier={ws.dossier}
        templates={ws.protocolsQuery.data?.templates ?? []}
        catalogs={ws.catalogsQuery.data ?? { equipment: [], tests: [], lots: [] }}
        busy={ws.createDossierMut.isPending || ws.updateDossierMut.isPending}
        error={ws.createDossierMut.error ?? ws.updateDossierMut.error}
        onClose={() => {
          ws.createDossierMut.reset();
          ws.updateDossierMut.reset();
          ws.setDrawerMode(null);
        }}
        onCreate={(payload) => ws.createDossierMut.mutate(payload)}
        onUpdate={(id, body) => ws.updateDossierMut.mutate({ id, body })}
      />
      <LifecycleDialogs
        openAction={ws.lifecycleAction}
        dossier={ws.dossier}
        busy={ws.lifecycleMut.isPending}
        error={ws.lifecycleMut.error}
        onClose={() => ws.setLifecycleAction(null)}
        onConfirm={(payload) => ws.lifecycleMut.mutate(payload)}
      />
    </div>
  );
}
