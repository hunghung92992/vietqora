import * as React from "react";
import { FlaskConical } from "lucide-react";

import {
  PLANNED_EXTENDED_B,
  PLANNED_REAGENT_C,
  getProtocolGuide,
} from "../protocolGuides";
import type { ProtocolCatalogItem, StudyDto } from "../types";
import { verdictBadgeMeta } from "../utils";

export interface ProtocolGroupGridProps {
  protocols: ProtocolCatalogItem[];
  studies: StudyDto[];
  activeProtocol: string;
  isSimplified: boolean;
  onSelectProtocol: (code: string) => void;
}

export function ProtocolGroupGrid({
  protocols,
  studies,
  activeProtocol,
  isSimplified,
  onSelectProtocol,
}: ProtocolGroupGridProps) {
  const studyMap = React.useMemo(() => {
    const map = new Map<string, StudyDto>();
    studies.forEach((s) => map.set(s.protocol_code.toUpperCase(), s));
    return map;
  }, [studies]);

  const sortedProtocols = React.useMemo(
    () =>
      [...protocols].sort((a, b) =>
        getProtocolGuide(a.code).shortLabel.localeCompare(getProtocolGuide(b.code).shortLabel, "vi"),
      ),
    [protocols],
  );

  return (
    <div className="space-y-2 border-t border-border pt-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <FlaskConical className="size-4 text-primary" aria-hidden="true" />
          <h2 className="text-sm font-semibold text-foreground">
            Nhóm A — 8 Chuẩn Lõi (ISO 15189 &amp; 2429-BYT)
          </h2>
        </div>
        <span className="text-xs text-muted-foreground">
          Chọn 1 chuẩn để nhập liệu, tính toán và lưu bằng chứng
        </span>
      </div>

      <div
        className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4"
        role="group"
        aria-label="Danh sách 8 chuẩn lõi Nhóm A"
      >
        {sortedProtocols.map((proto) => {
          const study = studyMap.get(proto.code.toUpperCase());
          const guide = getProtocolGuide(proto.code);
          const selected = activeProtocol.toUpperCase() === proto.code.toUpperCase();
          const badge = study?.is_sample_data
            ? {
                label: "Dữ liệu mẫu",
                className: "border-amber-300 bg-amber-50 text-amber-900",
              }
            : verdictBadgeMeta(study?.verdict ?? null);

          return (
            <button
              key={proto.code}
              type="button"
              aria-pressed={selected}
              onClick={() => onSelectProtocol(proto.code)}
              className={`flex min-h-[68px] flex-col justify-between rounded-md border p-2.5 text-left transition-colors ${
                selected
                  ? "border-primary bg-accent/60 ring-1 ring-primary"
                  : "border-border bg-card hover:bg-muted/60"
              }`}
            >
              <div className="flex items-start justify-between gap-1.5">
                <span className="text-xs font-semibold leading-snug text-foreground">
                  {guide.shortLabel}
                </span>
                <span
                  className={`shrink-0 rounded-full border px-2 py-0.5 text-[11px] font-medium ${badge.className}`}
                >
                  {badge.label}
                </span>
              </div>
              <p className="mt-1 truncate text-[11px] text-muted-foreground">
                {proto.standard_ref}
              </p>
            </button>
          );
        })}
      </div>

      {!isSimplified ? (
        <details className="rounded-md border border-dashed border-border bg-background/70 px-3 py-2 text-xs">
          <summary className="cursor-pointer font-medium text-muted-foreground">
            Nhóm B (8 Chuẩn mở rộng) &amp; Nhóm C (6 Sinh phẩm / Hóa chất) — Sẵn sàng mở rộng Plugin
          </summary>
          <div className="mt-2 grid gap-3 md:grid-cols-2">
            <div>
              <p className="font-semibold text-foreground">Nhóm B — 8 Chuẩn mở rộng</p>
              <ul className="mt-1 space-y-1 text-muted-foreground">
                {PLANNED_EXTENDED_B.map((item) => (
                  <li key={item.code} className="flex justify-between gap-2">
                    <span>{item.name_vi}</span>
                    <span className="shrink-0 text-[11px]">{item.standard_ref}</span>
                  </li>
                ))}
              </ul>
            </div>
            <div>
              <p className="font-semibold text-foreground">Nhóm C — 6 Sinh phẩm &amp; Hóa chất</p>
              <ul className="mt-1 space-y-1 text-muted-foreground">
                {PLANNED_REAGENT_C.map((item) => (
                  <li key={item.code} className="flex justify-between gap-2">
                    <span>{item.name_vi}</span>
                    <span className="shrink-0 text-[11px]">{item.standard_ref}</span>
                  </li>
                ))}
              </ul>
            </div>
          </div>
        </details>
      ) : null}
    </div>
  );
}
