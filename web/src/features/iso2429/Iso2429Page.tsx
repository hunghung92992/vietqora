import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import { FolderArchive } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { AccessDeniedCard } from "@/components/auth/AccessDeniedCard";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { useAuth } from "@/contexts/auth-context";
import { ApiError } from "@/lib/api";
import { iso2429Api } from "./api";
import { CabinetHeaderBar } from "./CabinetHeaderBar";
import { ChapterRail, CriteriaTable, ScoreSummaryCard } from "./ChapterRailAndSummary";
import { ChapterSpecialPanel } from "./ChapterSpecialPanel";
import { ISO2429_CHAPTERS } from "./constants";
import { CriterionDetailView } from "./CriterionDetailView";
import { EvidenceFormModal } from "./EvidenceFormModal";
import { EvidencePanel } from "./EvidencePanel";
import { EvidencePreviewModal } from "./EvidencePreviewModal";
import { LiveLinksOverviewGrid, resolveLiveLinkSource, type Iso2429SubTab } from "./LiveLinksPanel";
import {
  canEditChapter, canImportXlsx, canLockCabinet, canManagePersonnel, canReopenCabinet,
  canViewPersonnel, isForcedInspectorView, isIso2429Enabled, isLevel1Manager,
} from "./permissions";
import type { EvidenceDto } from "./types";
import { useIso2429Mutations, type Iso2429Notice } from "./useIso2429Mutations";

export function Iso2429Page() {
  const { me } = useAuth();
  const navigate = useNavigate();
  const tenantId = me?.tenant.id ?? "none";
  const [year, setYear] = React.useState<number>(2026);
  const [chapterNo, setChapterNo] = React.useState<number>(1);
  const [subTab, setSubTab] = React.useState<Iso2429SubTab>("criteria");
  const [radarOpen, setRadarOpen] = React.useState<boolean>(false);
  const [manualInspector, setManualInspector] = React.useState<boolean>(false);
  const [selectedCriterionCode, setSelectedCriterionCode] = React.useState<string | null>(null);
  const [formOpen, setFormOpen] = React.useState<boolean>(false);
  const [defaultSubCodes, setDefaultSubCodes] = React.useState<string[]>([]);
  const [editingItem, setEditingItem] = React.useState<EvidenceDto | null>(null);
  const [previewItem, setPreviewItem] = React.useState<EvidenceDto | null>(null);
  const [notice, setNotice] = React.useState<Iso2429Notice | null>(null);

  const forcedInspector = isForcedInspectorView(me);
  const inspectorView = forcedInspector || manualInspector;
  const enabled = isIso2429Enabled(me);

  const cabinetQ = useQuery({
    queryKey: ["iso2429", tenantId, "cabinet", year],
    queryFn: () => iso2429Api.getCabinet(year),
    enabled,
  });
  const evidenceQ = useQuery({
    queryKey: ["iso2429", tenantId, "evidence", year, chapterNo],
    queryFn: () => iso2429Api.getEvidence(year, chapterNo),
    enabled: enabled && Boolean(cabinetQ.data),
  });
  const liveLinksQ = useQuery({
    queryKey: ["iso2429", tenantId, "live-links", year],
    queryFn: () => iso2429Api.getLiveLinks(year),
    enabled: enabled && Boolean(cabinetQ.data),
  });

  const {
    patchEvalMut, createEvMut, patchEvMut, inheritMut, lockMut, verifyMut,
    reopenMut, exportXlsxMut, exportZipMut, importXlsxMut, anyBusy,
  } = useIso2429Mutations(tenantId, year, setNotice, () => {});

  if (!enabled) {
    return (
      <AccessDeniedCard
        moduleCode="MOD-004"
        requiredPermission="MOD-004"
        reason="Phòng xét nghiệm chưa kích hoạt phân hệ Tủ Hồ sơ 2429-BYT."
      />
    );
  }

  const cabinet = cabinetQ.data;
  const allEvals = cabinet?.evaluations ?? [];
  const activeMeta = ISO2429_CHAPTERS.find((c) => c.no === chapterNo) ?? ISO2429_CHAPTERS[0];
  const chapterEvals = allEvals.filter((e) => e.chapter_no === chapterNo);
  const chapterEvidence = evidenceQ.data ?? [];
  const evidenceCounts = new Map<string, number>();
  for (const ev of chapterEvidence) {
    evidenceCounts.set(ev.criterion_code, (evidenceCounts.get(ev.criterion_code) ?? 0) + 1);
  }
  const uniqueCriterionEvidenceCount = evidenceCounts.size;
  const selectedEval = selectedCriterionCode
    ? chapterEvals.find((e) => e.criterion_code === selectedCriterionCode) ?? null
    : null;
  const selectedEvalEvidence = selectedEval
    ? chapterEvidence.filter((it) => it.criterion_code === selectedEval.criterion_code)
    : [];
  const chapterScoreMap = new Map((cabinet?.score.chapters ?? []).map((c) => [c.chapter_no, c]));
  const chapterCanEdit = cabinet ? canEditChapter(me, chapterNo, cabinet.status, inspectorView) : false;

  const jumpToCriterion = (code: string) => {
    const target = allEvals.find((ev) => ev.criterion_code === code);
    if (target) {
      setChapterNo(target.chapter_no);
      setSelectedCriterionCode(target.criterion_code);
    }
  };
  const openLiveLinkSource = (sourceChapterNo: number, sourceKey: string) => {
    const meta = resolveLiveLinkSource(sourceKey);
    if (meta.target.kind === "route") {
      void navigate(meta.target.path);
    } else {
      setChapterNo(meta.target.chapterNo ?? sourceChapterNo);
      setSelectedCriterionCode(null);
      setSubTab(meta.target.subTab);
    }
  };

  return (
    <div className="space-y-4">
      <CabinetHeaderBar
        year={year}
        onYearChange={(y) => { setYear(y); setSelectedCriterionCode(null); setNotice(null); }}
        status={cabinet?.status}
        inspectorView={inspectorView}
        forcedInspector={forcedInspector}
        onToggleInspector={() => setManualInspector((v) => !v)}
        canInherit={!inspectorView && isLevel1Manager(me)}
        canLock={canLockCabinet(me, inspectorView)}
        canReopen={canReopenCabinet(me, inspectorView)}
        canImport={cabinet ? canImportXlsx(me, cabinet.status, inspectorView) : false}
        busy={anyBusy}
        onExportXlsx={() => exportXlsxMut.mutate()}
        onExportZip={() => exportZipMut.mutate()}
        onImportXlsx={(f) => importXlsxMut.mutate(f)}
        onInherit={() => inheritMut.mutate()}
        onLock={() => lockMut.mutate()}
        onVerify={() => verifyMut.mutate()}
        onReopen={(r) => reopenMut.mutate(r)}
      />

      {notice && (
        <div
          role={notice.kind === "err" ? "alert" : "status"}
          className={`rounded-md border px-3 py-2 text-xs ${
            notice.kind === "err"
              ? "border-destructive/40 bg-destructive/5 text-destructive"
              : "border-green-200 bg-green-50 text-green-800"
          }`}
        >
          {notice.text}
        </div>
      )}

      {cabinetQ.isLoading ? (
        <Card><CardContent className="p-6 text-xs text-muted-foreground">Đang tải Tủ Hồ sơ 2429-BYT năm {year}…</CardContent></Card>
      ) : cabinetQ.error ? (
        <Card>
          <CardContent className="flex items-start gap-2.5 p-6 text-xs text-muted-foreground">
            <FolderArchive className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <span>
              {cabinetQ.error instanceof ApiError && cabinetQ.error.status === 404
                ? `Chưa có Tủ Hồ sơ 2429-BYT cho năm ${year}. Liên hệ Quản trị Lab hoặc Trưởng khoa để khởi tạo tủ năm mới.`
                : cabinetQ.error instanceof ApiError
                  ? cabinetQ.error.detail
                  : "Không tải được dữ liệu tủ hồ sơ."}
            </span>
          </CardContent>
        </Card>
      ) : cabinet ? (
        <>
          <ScoreSummaryCard score={cabinet.score} radarOpen={radarOpen} onToggleRadar={() => setRadarOpen((v) => !v)} />
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-[260px_minmax(0,1fr)]">
            <ChapterRail
              chapterNo={chapterNo}
              onSelect={(no) => { setChapterNo(no); setSelectedCriterionCode(null); }}
              chapterScoreMap={chapterScoreMap}
              liveLinkCounts={liveLinksQ.data?.counts ?? {}}
            />
            <Card className="min-w-0">
              <CardContent className="space-y-4 p-4">
                {selectedEval ? (
                  <CriterionDetailView
                    evaluation={selectedEval}
                    items={selectedEvalEvidence}
                    fiscalYear={year}
                    canEdit={chapterCanEdit}
                    savingScore={patchEvalMut.isPending}
                    busyEvidence={createEvMut.isPending || patchEvMut.isPending}
                    scoreError={patchEvalMut.error instanceof ApiError ? patchEvalMut.error.detail : null}
                    onBack={() => setSelectedCriterionCode(null)}
                    onAddEvidence={(subs = []) => { setEditingItem(null); setDefaultSubCodes(subs); setFormOpen(true); }}
                    onEditEvidence={(item) => { setEditingItem(item); setDefaultSubCodes([]); setFormOpen(true); }}
                    onToggleStatus={(item, nextStatus) =>
                      patchEvMut.mutateAsync({ id: item.id, payload: { status: nextStatus } })
                    }
                    onDeleteEvidence={(item) =>
                      patchEvMut.mutateAsync({ id: item.id, payload: { status: "ARCHIVED" } })
                    }
                    onPreviewEvidence={setPreviewItem}
                    onJumpToCriterion={jumpToCriterion}
                    onSaveScore={(id, payload) => patchEvalMut.mutate({ id, payload })}
                  />
                ) : (
                  <>
                    <div className="flex flex-wrap items-start justify-between gap-2 border-b border-border pb-3">
                      <div>
                        <h2 className="text-sm font-semibold text-foreground">
                          Chương {activeMeta.roman}: {activeMeta.title}
                        </h2>
                        {activeMeta.hint && <p className="text-xs text-muted-foreground">{activeMeta.hint}</p>}
                      </div>
                      <div className="flex flex-wrap gap-1" role="tablist" aria-label="Phân mục trong chương">
                        {([
                          ["criteria", `Tiêu chí (${chapterEvals.length})`],
                          ["evidence", `Minh chứng (${uniqueCriterionEvidenceCount})`],
                          ["special", "Hồ sơ chuyên biệt"],
                          ["links", "Liên kết sống"],
                        ] as const).map(([id, label]) => (
                          <Button key={id} type="button" role="tab" aria-selected={subTab === id} size="sm" variant={subTab === id ? "default" : "outline"} onClick={() => setSubTab(id)}>
                            {label}
                          </Button>
                        ))}
                      </div>
                    </div>

                    {subTab === "criteria" && (
                      <CriteriaTable
                        evaluations={chapterEvals}
                        evidenceCounts={evidenceCounts}
                        onSelect={(ev) => setSelectedCriterionCode(ev.criterion_code)}
                      />
                    )}

                    {subTab === "evidence" && (
                      <EvidencePanel
                        year={year}
                        items={chapterEvidence}
                        evaluations={chapterEvals}
                        canEdit={chapterCanEdit}
                        onSelectCriterion={setSelectedCriterionCode}
                        onAddEvidence={() => { setEditingItem(null); setDefaultSubCodes([]); setFormOpen(true); }}
                      />
                    )}

                    {subTab === "special" && (
                      <ChapterSpecialPanel
                        tenantId={tenantId}
                        year={year}
                        chapterNo={chapterNo}
                        canViewPersonnel={canViewPersonnel(me)}
                        canManagePersonnel={canManagePersonnel(me, inspectorView)}
                        canEditChapter={chapterCanEdit}
                        chapterLinks={liveLinksQ.data?.chapters.find((c) => c.chapter === activeMeta.code)}
                        onOpenSource={openLiveLinkSource}
                      />
                    )}

                    {subTab === "links" && (
                      <LiveLinksOverviewGrid
                        chapters={liveLinksQ.data?.chapters ?? []}
                        onOpenSource={openLiveLinkSource}
                        onSelectChapter={(no) => { setChapterNo(no); setSelectedCriterionCode(null); setSubTab("criteria"); }}
                      />
                    )}
                  </>
                )}
              </CardContent>
            </Card>
          </div>
        </>
      ) : null}

      {cabinet && (
        <EvidenceFormModal
          open={formOpen}
          tenantId={tenantId}
          cabinetId={cabinet.id}
          year={year}
          defaultChapterNo={chapterNo}
          defaultCriterionCode={selectedEval?.criterion_code ?? chapterEvals[0]?.criterion_code ?? `${chapterNo}.1`}
          defaultSubItemCodes={defaultSubCodes}
          lockPrimaryCriterion={Boolean(selectedEval)}
          allEvaluations={allEvals}
          editingItem={editingItem}
          busy={createEvMut.isPending || patchEvMut.isPending}
          onClose={() => { setFormOpen(false); setEditingItem(null); }}
          onCreate={(body) => createEvMut.mutateAsync(body)}
          onUpdate={(id, payload) => patchEvMut.mutateAsync({ id, payload })}
        />
      )}

      <EvidencePreviewModal
        item={previewItem}
        fiscalYear={year}
        onClose={() => setPreviewItem(null)}
        onSelectRelatedCriterion={jumpToCriterion}
      />
    </div>
  );
}
