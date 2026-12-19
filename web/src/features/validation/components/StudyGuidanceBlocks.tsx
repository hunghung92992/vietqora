import * as React from "react";
import { Link } from "react-router-dom";
import {
  AlertTriangle,
  BookOpen,
  DatabaseZap,
  ExternalLink,
  GitCompareArrows,
  PlayCircle,
} from "lucide-react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { getProtocolGuide } from "../protocolGuides";
import type { DossierDetailDto, MuPullResponse } from "../types";
import type { ValidationProtocolGuideDto } from "../guideTypes";
import { lotQcStatusMeta, verdictBadgeMeta } from "../utils";
import { ValidationGuideVideoPlayer } from "./ValidationGuideVideoPlayer";

export interface StudyGuidanceBlocksProps {
  protocolCode: string;
  dossier: DossierDetailDto | null;
  currentIsSampleData: boolean;
  canEdit: boolean;
  muPullBusy: boolean;
  muPullData: MuPullResponse | null;
  onPullMu: () => void;
  onSelectProtocol: (code: string) => void;
  onSwitchToRealData: () => void;
  guideOverride?: ValidationProtocolGuideDto;
  canEditGuides: boolean;
  onEditGuide: () => void;
}

export function StudyGuidanceBlocks({
  protocolCode,
  dossier,
  currentIsSampleData,
  canEdit,
  muPullBusy,
  muPullData,
  onPullMu,
  onSelectProtocol,
  onSwitchToRealData,
  guideOverride,
  canEditGuides,
  onEditGuide,
}: StudyGuidanceBlocksProps) {
  const [videoOpen, setVideoOpen] = React.useState(false);
  React.useEffect(() => setVideoOpen(false), [protocolCode]);
  const defaults = getProtocolGuide(protocolCode);
  const guide = {
    ...defaults,
    sectionRef: guideOverride?.section_ref ?? defaults.sectionRef,
    samplePrepTitle: guideOverride?.sample_prep_title ?? defaults.samplePrepTitle,
    principles: guideOverride?.principles ?? defaults.principles,
    recordsToKeep: guideOverride?.records_to_keep ?? defaults.recordsToKeep,
    videoTitle: guideOverride?.video_title ?? defaults.videoTitle,
    videoDurationHint: guideOverride?.video_duration_hint ?? defaults.videoDurationHint,
  };

  const showSampleWarning =
    currentIsSampleData || Boolean(dossier?.has_sample_data);
  const completedStudies = (dossier?.studies ?? []).filter(
    (s) => s.verdict && s.verdict !== "PENDING",
  );
  const lotMeta = dossier?.inventory_lot
    ? lotQcStatusMeta(dossier.inventory_lot.extra)
    : null;
  const isMu = protocolCode.toUpperCase() === "ISO_20914_MU";

  return (
    <div className="space-y-3">
      {/* Khối 3 — Hướng dẫn Chuẩn bị Mẫu Chuyên sâu */}
      <details className="rounded-lg border border-border bg-card">
        <summary className="flex min-h-11 cursor-pointer list-none items-center justify-between gap-2 px-4 py-2.5 text-sm font-medium text-foreground hover:bg-muted/40">
          <span className="flex items-center gap-2">
            <BookOpen className="size-4 shrink-0 text-primary" aria-hidden="true" />
              <span className="min-w-0 break-words">
                Hướng dẫn Chuẩn bị Mẫu Chuyên sâu ({guide.sectionRef})
              </span>
          </span>
          <span className="text-xs text-muted-foreground">Mở / Thu gọn</span>
        </summary>
        {canEditGuides ? (
          <div className="flex flex-wrap items-center justify-end gap-2 border-t border-border px-4 py-2">
            {guideOverride ? <Badge variant="secondary">Đã tùy chỉnh bởi Lab</Badge> : null}
            <Button type="button" size="sm" variant="outline" onClick={onEditGuide}>Biên tập hướng dẫn &amp; video</Button>
          </div>
        ) : guideOverride ? (
          <div className="border-t border-border px-4 pt-2"><Badge variant="secondary">Đã tùy chỉnh bởi Lab</Badge></div>
        ) : null}
        <div className="grid gap-4 border-t border-border px-4 py-3 text-xs md:grid-cols-2">
          <div className="space-y-1.5">
            <p className="font-semibold text-foreground">
              Nguyên tắc chung — {guide.samplePrepTitle}
            </p>
            <ul className="list-disc space-y-1 pl-4 text-muted-foreground">
              {guide.principles.map((item) => (
                <li key={item}>{item}</li>
              ))}
            </ul>
          </div>
          <div className="space-y-1.5">
            <p className="font-semibold text-foreground">Hồ sơ cần lưu trữ</p>
            <ul className="list-disc space-y-1 pl-4 text-muted-foreground">
              {guide.recordsToKeep.map((item) => (
                <li key={item}>{item}</li>
              ))}
            </ul>
          </div>
        </div>
      </details>

      {/* Khối 4 — Thanh Video hướng dẫn */}
      <div className="rounded-lg border border-border bg-card">
        <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-2">
          <div className="flex min-w-0 flex-wrap items-center gap-2 text-xs font-medium text-foreground">
            <PlayCircle className="size-4 shrink-0 text-primary" aria-hidden="true" />
            <span className="min-w-0 break-words">Video hướng dẫn: {guide.videoTitle}</span>
            <Badge variant="secondary" className="tabular-nums">
              {guide.videoDurationHint}
            </Badge>
            {guideOverride ? <Badge variant="secondary">Đã tùy chỉnh bởi Lab</Badge> : null}
          </div>
          <div className="flex flex-wrap items-center gap-1">
            {canEditGuides ? (
              <Button type="button" variant="outline" size="sm" onClick={onEditGuide}>
                Biên tập hướng dẫn &amp; video
              </Button>
            ) : null}
            <Button
              type="button"
              variant="ghost"
              size="sm"
              aria-expanded={videoOpen}
              onClick={() => setVideoOpen((previous) => !previous)}
            >
              {videoOpen ? "Ẩn khung video" : "Mở xem hướng dẫn"}
            </Button>
          </div>
        </div>
        {videoOpen ? (
          <div className="border-t border-border bg-background/60 px-4 py-3 text-xs text-muted-foreground">
            <ValidationGuideVideoPlayer
              key={protocolCode + ":" + (guideOverride?.video_file_id ?? guideOverride?.video_url ?? "default")}
              guide={guideOverride ?? null}
              videoTitle={guide.videoTitle}
              onConfigure={canEditGuides ? onEditGuide : undefined}
            />
          </div>
        ) : null}
      </div>

      {/* Khối 5 — Dải Cảnh báo Dữ liệu Ví dụ */}
      {showSampleWarning ? (
        <Alert
          role="status"
          className="border-amber-300 bg-amber-50 text-amber-950"
        >
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className="flex items-start gap-2">
              <AlertTriangle
                className="mt-0.5 size-4 shrink-0 text-amber-700"
                aria-hidden="true"
              />
              <span>
                <strong>Đang dùng dữ liệu ví dụ</strong> — nút Chốt hồ sơ bị khóa cho
                tới khi thay bằng dữ liệu thật của phòng xét nghiệm.
              </span>
            </span>
            {canEdit && currentIsSampleData ? (
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="border-amber-400 bg-white text-amber-950 hover:bg-amber-100"
                onClick={onSwitchToRealData}
              >
                Xác nhận chuyển sang dữ liệu thật
              </Button>
            ) : null}
          </AlertDescription>
        </Alert>
      ) : null}

      {/* Khối 6 — Dải Liên kết Chéo Liên mục (Cross-Module Check) */}
      <section
        aria-label="Khối 6: Liên kết chéo liên mục"
        className="flex flex-col gap-2 rounded-lg border border-border bg-card px-4 py-3 text-xs md:flex-row md:items-center md:justify-between"
      >
        <div className="flex flex-wrap items-center gap-2">
          <span className="inline-flex items-center gap-1.5 font-semibold text-foreground">
            <GitCompareArrows className="size-4 text-primary" aria-hidden="true" />
            <span>Liên kết chéo hồ sơ:</span>
          </span>
          {completedStudies.length === 0 ? (
            <span className="text-muted-foreground">
              Chưa có chuẩn nào hoàn thành tính toán trong hồ sơ này.
            </span>
          ) : (
            completedStudies.map((s) => {
              const vm = verdictBadgeMeta(s.verdict);
              return (
                <button
                  key={s.id}
                  type="button"
                  onClick={() => onSelectProtocol(s.protocol_code)}
                  className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium transition-colors hover:opacity-85 ${vm.className}`}
                >
                  <span>{getProtocolGuide(s.protocol_code).shortLabel}</span>
                  <span>· {vm.label}</span>
                </button>
              );
            })
          )}
          {dossier?.inventory_lot && lotMeta ? (
            <Link
              to="/equipment-inventory"
              className={`inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition-opacity hover:opacity-85 ${lotMeta.className}`}
            >
              <span>{lotMeta.label}</span>
              <ExternalLink className="size-3" aria-hidden="true" />
            </Link>
          ) : null}
          {dossier?.test ? (
            <>
              <Link
                to="/iqc"
                className="inline-flex items-center gap-1 rounded-full border border-border bg-background px-2.5 py-0.5 text-[11px] font-medium text-foreground hover:bg-muted/70"
              >
                <span>Nội kiểm IQC</span>
                <ExternalLink className="size-3 text-muted-foreground" aria-hidden="true" />
              </Link>
              <Link
                to="/eqa"
                className="inline-flex items-center gap-1 rounded-full border border-border bg-background px-2.5 py-0.5 text-[11px] font-medium text-foreground hover:bg-muted/70"
              >
                <span>Ngoại kiểm EQA</span>
                <ExternalLink className="size-3 text-muted-foreground" aria-hidden="true" />
              </Link>
            </>
          ) : null}
          {muPullData ? (
            <Badge variant="secondary" className="tabular-nums">
              IQC: {muPullData.iqc_n_points} điểm · EQA: {muPullData.eqa_n_points} mẫu (đã loại VOID)
            </Badge>
          ) : null}
        </div>

        {isMu && canEdit && dossier ? (
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={muPullBusy}
            onClick={onPullMu}
          >
            <DatabaseZap className="size-3.5 text-primary" aria-hidden="true" />
            <span>
              {muPullBusy
                ? "Đang kéo IQC & EQA…"
                : "Kéo u_Rw từ IQC & u_bias từ EQA (loại đợt VOID)"}
            </span>
          </Button>
        ) : null}
      </section>
    </div>
  );
}
