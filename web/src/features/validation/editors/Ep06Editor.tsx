import { Plus, Trash2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { isRecord } from "../utils";
import type { EditorProps } from "./Ep15Editor";
import { NumberListField } from "./NumberListField";

function toNum(raw: string, fallback = 0): number {
  const n = Number(raw);
  return Number.isFinite(n) ? n : fallback;
}

interface LinearityRow {
  x: number;
  replicates: number[];
}

export function Ep06Editor({ value, disabled, onChange }: EditorProps) {
  const levelsRaw = Array.isArray(value.levels) ? value.levels : [];
  const levels: LinearityRow[] =
    levelsRaw.length > 0
      ? levelsRaw.filter(isRecord).map((row) => ({
          x: typeof row.x === "number" ? row.x : 0,
          replicates: Array.isArray(row.replicates)
            ? row.replicates.filter((v): v is number => typeof v === "number" && Number.isFinite(v))
            : [],
        }))
      : Array.from({ length: 5 }, (_, idx) => ({ x: (idx + 1) * 10, replicates: [] }));
  const adl = isRecord(value.adl) ? value.adl : { adl_pct: 5 };
  const adlPct = typeof adl.adl_pct === "number" ? adl.adl_pct : 5;
  const adlAbs = typeof adl.adl_abs === "number" ? adl.adl_abs : "";
  const adlCutoff = typeof adl.adl_cutoff === "number" ? adl.adl_cutoff : "";
  const confidenceLevel = typeof value.confidence_level === "number" ? value.confidence_level : 0.9;

  const emit = (
    nextLevels: LinearityRow[],
    nextAdl: Record<string, unknown> = adl,
    nextCi = confidenceLevel,
  ) => {
    onChange({ levels: nextLevels, adl: nextAdl, confidence_level: nextCi });
  };

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <label className="space-y-1 text-xs font-medium">
          <span>Giới hạn ADL (%)</span>
          <Input type="number" step="any" disabled={disabled} value={adlPct} onChange={(e) => emit(levels, { ...adl, adl_pct: toNum(e.target.value, 5) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>ADL tuyệt đối (tùy chọn)</span>
          <Input type="number" step="any" disabled={disabled} value={adlAbs} onChange={(e) => emit(levels, { ...adl, adl_abs: e.target.value === "" ? undefined : toNum(e.target.value) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Ngưỡng chuyển ADL (tùy chọn)</span>
          <Input type="number" step="any" disabled={disabled} value={adlCutoff} onChange={(e) => emit(levels, { ...adl, adl_cutoff: e.target.value === "" ? undefined : toNum(e.target.value) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Độ tin cậy CI (mặc định 0.90)</span>
          <Input type="number" step="0.01" disabled={disabled} value={confidenceLevel} onChange={(e) => emit(levels, adl, toNum(e.target.value, 0.9))} />
        </label>
      </div>

      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-semibold text-foreground">
          Các mức nồng độ ({levels.length} mức — yêu cầu &gt;= 5 mức)
        </span>
        {!disabled ? (
          <Button type="button" variant="outline" size="sm" onClick={() => emit([...levels, { x: (levels.length + 1) * 10, replicates: [] }])}>
            <Plus className="size-3.5" aria-hidden="true" />
            <span>Thêm mức nồng độ</span>
          </Button>
        ) : null}
      </div>

      <div className="clinical-table-wrap" tabIndex={0}>
        <table className="clinical-table">
          <caption className="sr-only">Bảng mức nồng độ tuyến tính CLSI EP06-Ed2</caption>
          <thead>
            <tr>
              <th scope="col">Mức</th>
              <th scope="col" className="num-col">Nồng độ kỳ vọng X</th>
              <th scope="col">Các giá trị lặp Y (cách nhau bằng dấu phẩy / khoảng trắng)</th>
              {!disabled ? <th scope="col">Xóa</th> : null}
            </tr>
          </thead>
          <tbody>
            {levels.map((row, idx) => (
              <tr key={idx}>
                <th scope="row" className="font-medium">Mức {idx + 1}</th>
                <td className="p-1">
                  <Input type="number" step="any" disabled={disabled} aria-label={`Nồng độ X mức ${idx + 1}`} className="h-8 w-28 text-right tabular-nums" value={row.x} onChange={(e) => emit(levels.map((item, i) => (i === idx ? { ...item, x: toNum(e.target.value, 0) } : item)))} />
                </td>
                <td className="p-1">
                  <NumberListField
                    disabled={disabled}
                    aria-label={`Các lần lặp Y mức ${idx + 1}`}
                    className="h-8 font-mono text-xs"
                    values={row.replicates}
                    onChangeValues={(replicates) =>
                      emit(levels.map((item, i) => (i === idx ? { ...item, replicates } : item)))
                    }
                  />
                </td>
                {!disabled ? (
                  <td className="p-1">
                    <Button type="button" variant="ghost" size="icon" disabled={levels.length <= 5} aria-label={`Xóa mức ${idx + 1}`} onClick={() => emit(levels.filter((_, i) => i !== idx))}>
                      <Trash2 className="size-3.5 text-destructive" aria-hidden="true" />
                    </Button>
                  </td>
                ) : null}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
