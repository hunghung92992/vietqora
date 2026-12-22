import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { FolderArchive } from "lucide-react";
import { AccessDeniedCard } from "@/components/auth/AccessDeniedCard";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { useAuth } from "@/contexts/auth-context";
import { ApiError } from "@/lib/api";
import { iso2429Api } from "./api";
import { CabinetHeaderBar } from "./CabinetHeaderBar";
import { ChapterRail, CriteriaTable, ScoreSummaryCard } from "./ChapterRailAndSummary";
import { ChapterSpecialPanel } from "./ChapterSpecialPanel";
import { ISO2429_CHAPTERS } from "./constants";
import { EvaluationDrawer } from "./EvaluationDrawer";
import { EvidencePanel } from "./EvidencePanel";
import {
  canEditChapter,
  canImportXlsx,
  canLockCabinet,
  canManagePersonnel,
  canReopenCabinet,
  canViewPersonnel,
  isForcedInspectorView,
  isIso2429Enabled,
  isLevel1Manager,
} from "./permissions";
import type { EvaluationSummaryDto } from "./types";

type SubTab = "criteria" | "evidence" | "special" | "links";

export function Iso2429Page() {
  const { me } = useAuth();
  const qc = useQueryClient();
  const tenantId = me?.tenant.id ?? "none";
  const [year, setYear] = React.useState<number>(2026);
  const [chapterNo, setChapterNo] = React.useState<number>(1);
  const [subTab, setSubTab] = React.useState<SubTab>("criteria");
  const [radarOpen, setRadarOpen] = React.useState<boolean>(false);
  const [manualInspector, setManualInspector] = React.useState<boolean>(false);
  const [selectedEval, setSelectedEval] = React.useState<EvaluationSummaryDto | null>(null);
  const [notice, setNotice] = React.useState<{ kind: "ok" | "err"; text: string } | null>(null);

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

  const showErr = (e: unknown) =>
    setNotice({ kind: "err", text: e instanceof ApiError ? e.detail : "Thao tác không thành công." });
  const invalidateAll = () => void qc.invalidateQueries({ queryKey: ["iso2429", tenantId] });

  const patchEvalMut = useMutation({
    mutationFn: ({ id, payload }: { id: string; payload: Parameters<typeof iso2429Api.patchEvaluation>[1] }) =>
      iso2429Api.patchEvaluation(id, payload),
    onSuccess: () => { setSelectedEval(null); setNotice({ kind: "ok", text: "Đã lưu đánh giá tiêu chí." }); invalidateAll(); },
    onError: showErr,
  });
  const createEvMut = useMutation({
    mutationFn: iso2429Api.createEvidence,
    onSuccess: () => { setNotice({ kind: "ok", text: "Đã thêm minh chứng vào ngăn hồ sơ." }); invalidateAll(); },
    onError: showErr,
  });
  const supersedeEvMut = useMutation({
    mutationFn: iso2429Api.supersedeEvidence,
    onSuccess: () => { setNotice({ kind: "ok", text: "Đã đánh dấu bản cũ là Đã thay thế." }); invalidateAll(); },
    onError: showErr,
  });
  const inheritMut = useMutation({
    mutationFn: () => iso2429Api.inheritMultiYear(year),
    onSuccess: (res) => {
      setNotice({ kind: "ok", text: `Kế thừa ${res.inherited} hồ sơ đa năm, tạo ${res.annual_missing} mục năm mới (0 tệp S3 nhân bản).` });
      invalidateAll();
    },
    onError: showErr,
  });
  const lockMut = useMutation({
    mutationFn: () => iso2429Api.lockCabinet(year),
    onSuccess: (res) => {
      setNotice({ kind: "ok", text: `Đã khóa bất biến Tủ năm ${year}. SHA-256: ${res.integrity_hash.slice(0, 16)}…` });
      invalidateAll();
    },
    onError: showErr,
  });
  const verifyMut = useMutation({
    mutationFn: () => iso2429Api.verifyCabinet(year),
    onSuccess: (res) => {
      setNotice({
        kind: res.status === "VALID" ? "ok" : "err",
        text: res.status === "VALID" ? "Xác minh toàn vẹn SHA-256: HỢP LỆ (VALID)." : `Cảnh báo toàn vẹn: ${res.status}`,
      });
    },
    onError: showErr,
  });
  const reopenMut = useMutation({
    mutationFn: (reason: string) => iso2429Api.reopenCabinet(year, reason),
    onSuccess: () => { setNotice({ kind: "ok", text: `Đã mở khóa Tủ năm ${year}.` }); invalidateAll(); },
    onError: showErr,
  });
  const exportXlsxMut = useMutation({ mutationFn: () => iso2429Api.exportXlsx(year), onError: showErr });
  const exportZipMut = useMutation({ mutationFn: () => iso2429Api.exportZip(year), onError: showErr });
  const importXlsxMut = useMutation({
    mutationFn: (file: File) => iso2429Api.importXlsx(year, file),
    onSuccess: (res) => {
      setNotice({ kind: "ok", text: `Đã nhập Excel 16 sheet (${res.updated_count} tiêu chí · ${res.score.earned.toFixed(1)}/${res.score.applied_max.toFixed(0)} điểm).` });
      invalidateAll();
    },
    onError: showErr,
  });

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
  const activeMeta = ISO2429_CHAPTERS.find((c) => c.no === chapterNo) ?? ISO2429_CHAPTERS[0];
  const chapterEvals = (cabinet?.evaluations ?? []).filter((e) => e.chapter_no === chapterNo);
  const chapterScoreMap = new Map((cabinet?.score.chapters ?? []).map((c) => [c.chapter_no, c]));
  const chapterCanEdit = cabinet ? canEditChapter(me, chapterNo, cabinet.status, inspectorView) : false;
  const anyBusy =
    inheritMut.isPending || lockMut.isPending || verifyMut.isPending || reopenMut.isPending ||
    exportXlsxMut.isPending || exportZipMut.isPending || importXlsxMut.isPending;

  return (
    <div className="space-y-4">
      <CabinetHeaderBar
        year={year}
        onYearChange={(y) => { setYear(y); setNotice(null); }}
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
          <ScoreSummaryCard
            score={cabinet.score}
            radarOpen={radarOpen}
            onToggleRadar={() => setRadarOpen((v) => !v)}
          />
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-[260px_minmax(0,1fr)]">
            <ChapterRail
              chapterNo={chapterNo}
              onSelect={setChapterNo}
              chapterScoreMap={chapterScoreMap}
              liveLinkCounts={liveLinksQ.data?.counts ?? {}}
            />
            <Card className="min-w-0">
              <CardContent className="space-y-4 p-4">
                <div className="flex flex-wrap items-start justify-between gap-2 border-b border-border pb-3">
                  <div>
                    <h2 className="text-sm font-semibold text-foreground">
                      Chương {activeMeta.roman}: {activeMeta.title}
                    </h2>
                    <p className="text-xs text-muted-foreground">{activeMeta.hint}</p>
                  </div>
                  <div className="flex flex-wrap gap-1" role="tablist" aria-label="Phân mục trong chương">
                    {([
                      ["criteria", `Tiêu chí (${chapterEvals.length})`],
                      ["evidence", `Minh chứng (${(evidenceQ.data ?? []).length})`],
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
                  <CriteriaTable evaluations={chapterEvals} onSelect={setSelectedEval} />
                )}

                {subTab === "evidence" && (
                  <EvidencePanel
                    year={year}
                    chapterNo={chapterNo}
                    cabinetId={cabinet.id}
                    items={evidenceQ.data ?? []}
                    criteriaCodes={chapterEvals.map((e) => e.criterion_code)}
                    canEdit={chapterCanEdit}
                    busy={createEvMut.isPending || supersedeEvMut.isPending}
                    onCreate={(body) => createEvMut.mutate(body)}
                    onSupersede={(id) => supersedeEvMut.mutate(id)}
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
                  />
                )}

                {subTab === "links" && (
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
                    {(liveLinksQ.data?.chapters ?? []).map((ch) => (
                      <div key={ch.chapter} className="rounded-md border border-border p-3 text-xs">
                        <div className="flex items-center justify-between font-medium">
                          <span>{ch.chapter}</span>
                          <Badge variant="secondary">{ch.count} mục</Badge>
                        </div>
                        <div className="mt-1.5 space-y-0.5 text-[11px] text-muted-foreground">
                          {Object.entries(ch.sources).filter(([, n]) => n > 0).map(([k, n]) => (
                            <div key={k} className="flex justify-between">
                              <span>{k}</span>
                              <span className="tabular-nums">{n}</span>
                            </div>
                          ))}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </CardContent>
            </Card>
          </div>
        </>
      ) : null}

      <EvaluationDrawer
        evaluation={selectedEval}
        canEdit={chapterCanEdit}
        saving={patchEvalMut.isPending}
        error={patchEvalMut.error instanceof ApiError ? patchEvalMut.error.detail : null}
        onClose={() => setSelectedEval(null)}
        onSave={(id, payload) => patchEvalMut.mutate({ id, payload })}
      />
    </div>
  );
}
