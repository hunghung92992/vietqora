import { ArrowUpRight } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { ISO2429_CHAPTERS } from "./constants";
import type { ChapterLiveLinks } from "./types";

export type Iso2429SubTab = "criteria" | "evidence" | "special" | "links";

export type LiveLinkTarget =
  | { kind: "route"; path: string }
  | { kind: "internal"; chapterNo?: number; subTab: Iso2429SubTab };

export interface LiveLinkSourceMeta {
  label: string;
  target: LiveLinkTarget;
}

export const LIVE_LINK_SOURCE_META: Record<string, LiveLinkSourceMeta> = {
  evaluation_live_links: {
    label: "Liên kết theo tiêu chí đánh giá",
    target: { kind: "internal", subTab: "criteria" },
  },
  evidence_live_links: {
    label: "Minh chứng liên kết sống",
    target: { kind: "internal", subTab: "evidence" },
  },
  sop_documents: {
    label: "Tài liệu & Quy trình (SOP)",
    target: { kind: "route", path: "/documents" },
  },
  calendar_events: {
    label: "Lịch kiểm định & nhắc việc",
    target: { kind: "route", path: "/calendar" },
  },
  evidence_files: {
    label: "Tệp minh chứng đã lưu",
    target: { kind: "internal", subTab: "evidence" },
  },
  personnel_profiles: {
    label: "Hồ sơ nhân sự phòng XN",
    target: { kind: "internal", chapterNo: 3, subTab: "special" },
  },
  personnel_dossier_records: {
    label: "Mục hồ sơ nhân sự (12 mục)",
    target: { kind: "internal", chapterNo: 3, subTab: "special" },
  },
  satisfaction_surveys: {
    label: "Đợt khảo sát hài lòng",
    target: { kind: "internal", chapterNo: 4, subTab: "special" },
  },
  satisfaction_responses: {
    label: "Phiếu phản hồi khảo sát",
    target: { kind: "internal", chapterNo: 4, subTab: "special" },
  },
  external_referral_labs: {
    label: "Đơn vị chuyển gửi mẫu",
    target: { kind: "internal", chapterNo: 4, subTab: "special" },
  },
  equipment: {
    label: "Danh mục trang thiết bị",
    target: { kind: "route", path: "/equipment-inventory?tab=equipment" },
  },
  equipment_maintenance_logs: {
    label: "Nhật ký bảo trì & hiệu chuẩn",
    target: { kind: "route", path: "/equipment-inventory?tab=equipment" },
  },
  capa_tickets: {
    label: "Phiếu sự cố & SKPH / CAPA",
    target: { kind: "route", path: "/capa" },
  },
  inventory_items: {
    label: "Danh mục hóa chất & vật tư",
    target: { kind: "route", path: "/equipment-inventory?tab=inventory&sub=items" },
  },
  inventory_item_regulatory_docs: {
    label: "Giấy phép lưu hành & CO/CQ",
    target: { kind: "internal", chapterNo: 7, subTab: "special" },
  },
  validation_dossiers: {
    label: "Hồ sơ xác nhận giá trị sử dụng",
    target: { kind: "route", path: "/validation" },
  },
  sample_rejection_logs: {
    label: "Sổ từ chối mẫu xét nghiệm",
    target: { kind: "internal", chapterNo: 8, subTab: "evidence" },
  },
  critical_value_logs: {
    label: "Sổ giá trị nguy kịch",
    target: { kind: "internal", chapterNo: 8, subTab: "evidence" },
  },
  data_transmission_audit_logs: {
    label: "Kiểm tra truyền dữ liệu LIS",
    target: { kind: "route", path: "/lis-bridge" },
  },
  risk_register_items: {
    label: "Sổ quản lý rủi ro",
    target: { kind: "internal", chapterNo: 10, subTab: "special" },
  },
  saved_reports: {
    label: "Báo cáo chất lượng & BI",
    target: { kind: "route", path: "/reports" },
  },
  custom_quality_indicators: {
    label: "Chỉ số chất lượng tùy chỉnh",
    target: { kind: "route", path: "/reports" },
  },
  improvement_projects: {
    label: "Dự án cải tiến chất lượng",
    target: { kind: "route", path: "/reports" },
  },
  env_monitoring_logs: {
    label: "Nhật ký nhiệt độ – độ ẩm",
    target: { kind: "internal", chapterNo: 12, subTab: "special" },
  },
  safety_equipment_checks: {
    label: "Kiểm tra thiết bị an toàn",
    target: { kind: "internal", chapterNo: 12, subTab: "special" },
  },
  inventory_msds_links: {
    label: "Phiếu an toàn hóa chất (MSDS)",
    target: { kind: "route", path: "/equipment-inventory?tab=inventory&sub=items" },
  },
};

export function resolveLiveLinkSource(sourceKey: string): LiveLinkSourceMeta {
  return (
    LIVE_LINK_SOURCE_META[sourceKey] ?? {
      label: sourceKey,
      target: { kind: "internal", subTab: "evidence" },
    }
  );
}

interface LiveLinkSourceGridProps {
  chapterNo: number;
  sources: Record<string, number>;
  onOpenSource: (chapterNo: number, sourceKey: string) => void;
}

export function LiveLinkSourceGrid({ chapterNo, sources, onOpenSource }: LiveLinkSourceGridProps) {
  const entries = Object.entries(sources);
  if (entries.length === 0) {
    return (
      <p className="text-xs text-muted-foreground">
        Chưa có liên kết dữ liệu tự động cho chương này.
      </p>
    );
  }
  return (
    <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
      {entries.map(([key, count]) => {
        const meta = resolveLiveLinkSource(key);
        return (
          <button
            key={key}
            type="button"
            onClick={() => onOpenSource(chapterNo, key)}
            className="flex items-center justify-between gap-2 rounded-md border border-border bg-card px-3 py-2 text-left text-xs transition-colors hover:border-primary/40 hover:bg-accent/40"
          >
            <span className="truncate text-foreground">{meta.label}</span>
            <span className="inline-flex shrink-0 items-center gap-1 font-semibold tabular-nums text-primary">
              {count}
              <ArrowUpRight className="size-3.5" aria-hidden="true" />
            </span>
          </button>
        );
      })}
    </div>
  );
}

interface LiveLinksOverviewGridProps {
  chapters: ChapterLiveLinks[];
  onOpenSource: (chapterNo: number, sourceKey: string) => void;
  onSelectChapter: (chapterNo: number) => void;
}

export function LiveLinksOverviewGrid({
  chapters,
  onOpenSource,
  onSelectChapter,
}: LiveLinksOverviewGridProps) {
  return (
    <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
      {chapters.map((ch) => {
        const meta = ISO2429_CHAPTERS.find((c) => c.code === ch.chapter);
        const chapterNo = meta?.no ?? 1;
        const activeSources = Object.entries(ch.sources).filter(([, n]) => n > 0);
        return (
          <div key={ch.chapter} className="rounded-md border border-border bg-card p-3 text-xs">
            <div className="flex items-center justify-between gap-2">
              <button
                type="button"
                onClick={() => onSelectChapter(chapterNo)}
                className="truncate text-left font-medium text-foreground hover:text-primary hover:underline"
              >
                {meta ? `Ch.${meta.roman} · ${meta.shortTitle}` : ch.chapter}
              </button>
              <Badge variant="secondary" className="shrink-0">
                {ch.count} mục
              </Badge>
            </div>
            {activeSources.length === 0 ? (
              <p className="mt-2 text-[11px] text-muted-foreground">Chưa có dữ liệu liên kết.</p>
            ) : (
              <ul className="mt-2 space-y-1">
                {activeSources.map(([sourceKey, count]) => {
                  const sourceMeta = resolveLiveLinkSource(sourceKey);
                  return (
                    <li key={sourceKey}>
                      <button
                        type="button"
                        onClick={() => onOpenSource(chapterNo, sourceKey)}
                        className="flex w-full items-center justify-between gap-2 rounded px-1.5 py-1 text-left text-[11px] text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                      >
                        <span className="truncate">{sourceMeta.label}</span>
                        <span className="inline-flex shrink-0 items-center gap-0.5 font-medium tabular-nums text-primary">
                          {count}
                          <ArrowUpRight className="size-3" aria-hidden="true" />
                        </span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        );
      })}
    </div>
  );
}
