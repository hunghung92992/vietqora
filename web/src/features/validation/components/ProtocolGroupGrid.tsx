import * as React from "react";
import { FlaskConical } from "lucide-react";

import { getProtocolGuide } from "../protocolGuides";
import type { ProtocolCatalogItem, ProtocolGroupCode, StudyDto } from "../types";
import { verdictBadgeMeta } from "../utils";

export interface ProtocolGroupGridProps {
  protocols: ProtocolCatalogItem[];
  isLoading: boolean;
  studies: StudyDto[];
  activeProtocol: string;
  isSimplified: boolean;
  onSelectProtocol: (code: string) => void;
}

const groupLabels: Record<ProtocolGroupCode, { title: string; description: string }> = {
  CORE_A: { title: "Nhóm A — Chuẩn lõi", description: "ISO 15189 & 2429-BYT" },
  EXTENDED_B: { title: "Nhóm B — Phương pháp mở rộng", description: "Độ chụm, gây nhiễu, sai số và ổn định" },
  REAGENT_C: { title: "Nhóm C — Sinh phẩm & hóa chất", description: "Nghiệm thu lô, môi trường, AST và PCR" },
};
const groupCounts: Record<ProtocolGroupCode, number> = { CORE_A: 8, EXTENDED_B: 8, REAGENT_C: 6 };
const groupCodes: Record<ProtocolGroupCode, string[]> = {
  CORE_A: ["EP15_A3", "ISO_20914_MU", "EP06_ED2", "EP28_A3C", "EP17_A2", "EP12_ED3", "EP09C", "EP26_ED2"],
  EXTENDED_B: ["EP05_A3", "EP07_EP37", "EP10_A3", "CARRYOVER", "EP21_ED2", "EP24_A2", "EP34_DILUTION", "EP35_EP25_SAMPLE"],
  REAGENT_C: ["REAGENT_EP26_LOT", "REAGENT_EP12_RAPID", "REAGENT_EP25_STABILITY", "REAGENT_ISO11133_MEDIA", "REAGENT_M100_AST", "REAGENT_MM03_PCR"],
};
const groupOrder: ProtocolGroupCode[] = ["CORE_A", "EXTENDED_B", "REAGENT_C"];

export function ProtocolGroupGrid({ protocols, isLoading, studies, activeProtocol, isSimplified: _isSimplified, onSelectProtocol }: ProtocolGroupGridProps) {
  const studyMap = React.useMemo(() => new Map(studies.map((study) => [study.protocol_code.toUpperCase(), study])), [studies]);
  const protocolsByGroup = React.useMemo(() => {
    const buckets = new Map<ProtocolGroupCode, ProtocolCatalogItem[]>();
    for (const protocol of protocols) {
      const group = buckets.get(protocol.group) ?? [];
      group.push(protocol);
      buckets.set(protocol.group, group);
    }
    for (const group of buckets.values()) group.sort((a, b) => getProtocolGuide(a.code).shortLabel.localeCompare(getProtocolGuide(b.code).shortLabel, "vi"));
    return buckets;
  }, [protocols]);

  return <div className="space-y-4 border-t border-border pt-3">
    {groupOrder.map((groupCode) => {
      const available = protocolsByGroup.get(groupCode) ?? [];
      const groupProtocols = groupCodes[groupCode].map((code) => available.find((item) => item.code.toUpperCase() === code)).filter((item): item is ProtocolCatalogItem => Boolean(item));
      const label = groupLabels[groupCode];
      return <section key={groupCode} aria-labelledby={`protocol-group-${groupCode}`} className="space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2"><FlaskConical className="size-4 text-primary" aria-hidden="true" /><h2 id={`protocol-group-${groupCode}`} className="text-sm font-semibold text-foreground">{label.title} ({groupProtocols.length}/{groupCounts[groupCode]})</h2></div>
          <span className="text-xs text-muted-foreground">{label.description}</span>
        </div>
        <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4" role="group" aria-label={`Danh sách ${groupCounts[groupCode]} chuẩn ${label.title}`}>
          {groupProtocols.length ? groupProtocols.map((protocol) => {
            const study = studyMap.get(protocol.code.toUpperCase());
            const guide = getProtocolGuide(protocol.code);
            const selected = activeProtocol.toUpperCase() === protocol.code.toUpperCase();
            const badge = study?.is_sample_data ? { label: "Dữ liệu mẫu", className: "border-amber-300 bg-amber-50 text-amber-900" } : verdictBadgeMeta(study?.verdict ?? null);
            return <button key={protocol.code} type="button" aria-pressed={selected} onClick={() => onSelectProtocol(protocol.code)} className={`flex min-h-16 flex-col justify-between rounded-md border p-2.5 text-left transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${selected ? "border-primary bg-accent/60 ring-1 ring-primary" : "border-border bg-card hover:bg-muted/60"}`}>
              <span className="flex items-start justify-between gap-1.5"><span className="text-xs font-semibold leading-snug text-foreground">{guide.shortLabel}</span><span className={`shrink-0 rounded-full border px-2 py-0.5 text-[11px] font-medium ${badge.className}`}>{badge.label}</span></span>
              <span className="mt-1 truncate text-[11px] text-muted-foreground">{protocol.standard_ref}</span>
            </button>;
          }) : isLoading ? <p className="col-span-full rounded-md border border-dashed border-border px-3 py-2 text-xs text-muted-foreground" role="status">Đang tải danh mục chuẩn…</p> : groupCode === "CORE_A" ? null : <div className="col-span-full rounded-md border border-dashed border-border px-3 py-2 text-xs text-muted-foreground">Không tải được danh mục chuẩn. Vui lòng thử tải lại trang.</div>}
        </div>
      </section>;
    })}
  </div>;
}
