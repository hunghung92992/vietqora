import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import { ClipboardCheck, FlaskConical } from "lucide-react";

import { IqcAliquotingSection } from "@/components/mod003_iqc/IqcAliquotingSection";
import { IqcQualRecordsSection } from "@/components/mod003_iqc/IqcQualRecordsSection";
import { apiClient } from "@/lib/api";
import { cn } from "@/lib/utils";

export interface IqcQualitativeTabProps {
  isViewer: boolean;
  canWrite: boolean;
  canManageIqc: boolean;
  hasCapaModule: boolean;
  hasEquipmentModule: boolean;
}

type QualSubView = "records" | "aliquot";
const SUB_VIEW_ORDER: readonly QualSubView[] = ["aliquot", "records"];

export function IqcQualitativeTab({
  isViewer,
  canWrite,
  canManageIqc,
  hasCapaModule,
  hasEquipmentModule,
}: IqcQualitativeTabProps) {
  const baseId = React.useId();
  const [subView, setSubView] = React.useState<QualSubView>("records");
  const subTabRefs = React.useRef<Record<QualSubView, HTMLButtonElement | null>>({
    aliquot: null,
    records: null,
  });

  const handleSubTabKeyDown = React.useCallback(
    (e: React.KeyboardEvent<HTMLDivElement>) => {
      const idx = SUB_VIEW_ORDER.indexOf(subView);
      let nextIdx: number | null = null;
      if (e.key === "ArrowRight") nextIdx = (idx + 1) % SUB_VIEW_ORDER.length;
      else if (e.key === "ArrowLeft")
        nextIdx = (idx - 1 + SUB_VIEW_ORDER.length) % SUB_VIEW_ORDER.length;
      else if (e.key === "Home") nextIdx = 0;
      else if (e.key === "End") nextIdx = SUB_VIEW_ORDER.length - 1;
      if (nextIdx === null) return;
      e.preventDefault();
      const nextTab = SUB_VIEW_ORDER[nextIdx];
      setSubView(nextTab);
      subTabRefs.current[nextTab]?.focus();
    },
    [subView],
  );

  const equipmentQuery = useQuery({
    queryKey: ["iqc-qual-equipment-list"],
    queryFn: () => apiClient.listEquipment({}),
    enabled: hasEquipmentModule,
    staleTime: 60_000,
  });

  const testsQuery = useQuery({
    queryKey: ["iqc-qual-tests-list"],
    queryFn: () => apiClient.listTestCatalogs({ is_active: true }),
    staleTime: 60_000,
  });

  const equipmentOptions = React.useMemo(
    () =>
      (equipmentQuery.data?.items ?? [])
        .map((e) => ({ id: e.id, name: e.name }))
        .sort((a, b) => a.name.localeCompare(b.name, "vi")),
    [equipmentQuery.data],
  );

  const testOptions = React.useMemo(
    () =>
      (testsQuery.data ?? [])
        .map((t) => ({ id: t.id, code: t.code, name: t.name }))
        .sort((a, b) => a.code.localeCompare(b.code, "vi")),
    [testsQuery.data],
  );

  const aliquotPanelId = `${baseId}-panel-aliquot`;
  const recordsPanelId = `${baseId}-panel-records`;

  return (
    <div className="min-w-0 space-y-4">
      {/* Thanh chuyển đổi 2 phân vùng con: Phân vùng B (Phiếu Vạch C/T) & Phân vùng A (Tách chiết & Kho ống) */}
      <div
        role="tablist"
        aria-label="Phân vùng con IQC Định tính và Tách chiết mẫu"
        onKeyDown={handleSubTabKeyDown}
        className="tablist-scroll-fade flex w-full min-w-0 gap-1 overflow-x-auto rounded-lg border border-border bg-card p-1"
      >
        <button
          ref={(el) => {
            subTabRefs.current.aliquot = el;
          }}
          id={`${baseId}-sub-aliquot`}
          type="button"
          role="tab"
          tabIndex={subView === "aliquot" ? 0 : -1}
          aria-selected={subView === "aliquot"}
          onClick={() => setSubView("aliquot")}
          className={cn(
            "relative inline-flex flex-1 shrink-0 basis-[max-content] items-center justify-center gap-1.5 rounded-md px-3 py-2 text-xs font-semibold whitespace-nowrap transition-colors focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring sm:text-[13px]",
            "text-muted-foreground hover:bg-muted hover:text-foreground",
            "aria-selected:bg-primary aria-selected:text-primary-foreground aria-selected:after:absolute aria-selected:after:inset-x-2 aria-selected:after:bottom-1 aria-selected:after:border-b-2 aria-selected:after:border-primary-foreground",
          )}
        >
          <FlaskConical className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
          <span>Phân vùng A — Tách chiết mẫu nội kiểm &amp; Kho ống lưu</span>
        </button>

        <button
          ref={(el) => {
            subTabRefs.current.records = el;
          }}
          id={`${baseId}-sub-records`}
          type="button"
          role="tab"
          tabIndex={subView === "records" ? 0 : -1}
          aria-selected={subView === "records"}
          onClick={() => setSubView("records")}
          className={cn(
            "relative inline-flex flex-1 shrink-0 basis-[max-content] items-center justify-center gap-1.5 rounded-md px-3 py-2 text-xs font-semibold whitespace-nowrap transition-colors focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring sm:text-[13px]",
            "text-muted-foreground hover:bg-muted hover:text-foreground",
            "aria-selected:bg-primary aria-selected:text-primary-foreground aria-selected:after:absolute aria-selected:after:inset-x-2 aria-selected:after:bottom-1 aria-selected:after:border-b-2 aria-selected:after:border-primary-foreground",
          )}
        >
          <ClipboardCheck className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
          <span>Phân vùng B — Phiếu đánh giá IQC Định tính (Vạch C/T)</span>
        </button>
      </div>

      {subView === "aliquot" ? (
        <div
          id={aliquotPanelId}
          role="tabpanel"
          aria-labelledby={`${baseId}-sub-aliquot`}
          className="min-w-0"
        >
          <IqcAliquotingSection
            isViewer={isViewer}
            canWrite={canWrite}
            equipmentOptions={equipmentOptions}
            testOptions={testOptions}
          />
        </div>
      ) : (
        <div
          id={recordsPanelId}
          role="tabpanel"
          aria-labelledby={`${baseId}-sub-records`}
          className="min-w-0"
        >
          <IqcQualRecordsSection
            isViewer={isViewer}
            canWrite={canWrite}
            canManageIqc={canManageIqc}
            hasCapaModule={hasCapaModule}
            equipmentOptions={equipmentOptions}
            testOptions={testOptions}
          />
        </div>
      )}
    </div>
  );
}
