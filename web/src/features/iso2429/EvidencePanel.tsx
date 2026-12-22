import * as React from "react";
import { Plus, RefreshCw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EVIDENCE_STATUS_LABELS } from "./constants";
import type { EvidenceDto, EvidenceScope } from "./types";

interface EvidencePanelProps {
  year: number;
  chapterNo: number;
  cabinetId: string;
  items: EvidenceDto[];
  criteriaCodes: string[];
  canEdit: boolean;
  busy: boolean;
  onCreate: (payload: Record<string, unknown>) => void;
  onSupersede: (id: string) => void;
}

const ZERO_SHA = "0000000000000000000000000000000000000000000000000000000000000000";

export function EvidencePanel({
  year,
  chapterNo,
  cabinetId,
  items,
  criteriaCodes,
  canEdit,
  busy,
  onCreate,
  onSupersede,
}: EvidencePanelProps) {
  const [scopeFilter, setScopeFilter] = React.useState<"ALL" | EvidenceScope>("ALL");
  const [showForm, setShowForm] = React.useState(false);
  const [criterionCode, setCriterionCode] = React.useState(criteriaCodes[0] ?? "");
  const [scope, setScope] = React.useState<EvidenceScope>("MULTI_YEAR");
  const [label, setLabel] = React.useState("");

  React.useEffect(() => {
    setCriterionCode(criteriaCodes[0] ?? "");
  }, [criteriaCodes]);

  const filtered = React.useMemo(
    () => items.filter((it) => scopeFilter === "ALL" || it.evidence_scope === scopeFilter),
    [items, scopeFilter],
  );

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!criterionCode || !label.trim()) return;
    onCreate({
      cabinet_id: scope === "ANNUAL" ? cabinetId : null,
      criterion_code: criterionCode,
      chapter_no: chapterNo,
      evidence_scope: scope,
      fiscal_year: scope === "ANNUAL" ? year : null,
      valid_from_year: year,
      valid_until_year: scope === "ANNUAL" ? year : null,
      source_kind: "LIVE_LINK",
      live_link_json: { note: label.trim(), fiscal_year: year },
      file_name_snapshot: label.trim(),
      sha256: ZERO_SHA,
    });
    setLabel("");
    setShowForm(false);
  };

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-1.5">
          {(["ALL", "MULTI_YEAR", "ANNUAL"] as const).map((key) => (
            <Button
              key={key}
              type="button"
              size="sm"
              variant={scopeFilter === key ? "default" : "outline"}
              onClick={() => setScopeFilter(key)}
            >
              {key === "ALL" ? "Tất cả" : key === "MULTI_YEAR" ? "Đa năm" : `Hằng năm ${year}`}
            </Button>
          ))}
        </div>
        {canEdit && (
          <Button type="button" size="sm" onClick={() => setShowForm((v) => !v)}>
            <Plus className="mr-1 size-3.5" aria-hidden="true" />
            Thêm minh chứng
          </Button>
        )}
      </div>

      {showForm && canEdit && (
        <form
          onSubmit={handleSubmit}
          className="grid grid-cols-1 gap-2 rounded-md border border-border bg-muted/20 p-3 sm:grid-cols-4"
        >
          <select
            aria-label="Chọn tiêu chí"
            value={criterionCode}
            onChange={(e) => setCriterionCode(e.target.value)}
            className="h-8 rounded-md border border-input bg-background px-2 text-xs"
          >
            {criteriaCodes.map((c) => (
              <option key={c} value={c}>Tiêu chí {c}</option>
            ))}
          </select>
          <select
            aria-label="Phạm vi vòng đời"
            value={scope}
            onChange={(e) => setScope(e.target.value as EvidenceScope)}
            className="h-8 rounded-md border border-input bg-background px-2 text-xs"
          >
            <option value="MULTI_YEAR">Đa năm (MULTI_YEAR)</option>
            <option value="ANNUAL">Hằng năm ({year})</option>
          </select>
          <input
            type="text"
            required
            value={label}
            onChange={(e) => setLabel(e.target.value)}
            placeholder="Tên hồ sơ minh chứng..."
            className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
          />
          <Button type="submit" size="sm" disabled={busy}>
            Lưu minh chứng
          </Button>
        </form>
      )}

      {filtered.length === 0 ? (
        <p className="rounded-md border border-dashed border-border p-4 text-center text-xs text-muted-foreground">
          Chưa có minh chứng nào trong ngăn Chương {chapterNo}.
        </p>
      ) : (
        <div className="overflow-x-auto rounded-md border border-border">
          <table className="w-full text-left text-xs">
            <thead className="border-b border-border bg-muted/30 text-muted-foreground">
              <tr>
                <th scope="col" className="px-3 py-2 font-medium">Tiêu chí</th>
                <th scope="col" className="px-3 py-2 font-medium">Tên minh chứng</th>
                <th scope="col" className="px-3 py-2 font-medium">Phạm vi</th>
                <th scope="col" className="px-3 py-2 font-medium">Hiệu lực</th>
                <th scope="col" className="px-3 py-2 font-medium">Trạng thái</th>
                {canEdit && <th scope="col" className="px-3 py-2 text-right font-medium">Thao tác</th>}
              </tr>
            </thead>
            <tbody className="divide-y divide-border/60">
              {filtered.map((item) => (
                <tr key={item.id}>
                  <td className="px-3 py-2 font-mono font-medium">{item.criterion_code}</td>
                  <td className="px-3 py-2 text-foreground">
                    {item.file_name_snapshot || "Chưa đính kèm tệp"}
                    <span className="ml-1.5 text-[11px] text-muted-foreground">({item.source_kind})</span>
                  </td>
                  <td className="px-3 py-2">
                    <Badge variant="secondary">
                      {item.evidence_scope === "MULTI_YEAR" ? "Đa năm" : "Hằng năm"}
                    </Badge>
                  </td>
                  <td className="px-3 py-2 tabular-nums text-muted-foreground">
                    {item.valid_from_year}
                    {item.valid_until_year ? `–${item.valid_until_year}` : "+"}
                  </td>
                  <td className="px-3 py-2">
                    <Badge
                      variant={
                        item.status === "ACTIVE"
                          ? "success"
                          : item.status === "MISSING"
                            ? "destructive"
                            : "secondary"
                      }
                    >
                      {EVIDENCE_STATUS_LABELS[item.status] ?? item.status}
                    </Badge>
                  </td>
                  {canEdit && (
                    <td className="px-3 py-2 text-right">
                      {item.status === "ACTIVE" && (
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          disabled={busy}
                          onClick={() => onSupersede(item.id)}
                        >
                          <RefreshCw className="mr-1 size-3" aria-hidden="true" />
                          Thay thế
                        </Button>
                      )}
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
