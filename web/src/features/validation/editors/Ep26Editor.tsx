import { Plus, Trash2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import type { EditorProps } from "./Ep15Editor";
import { NumberListField } from "./NumberListField";

function toNum(raw: string, fallback = 0): number {
  const n = Number(raw);
  return Number.isFinite(n) ? n : fallback;
}

function toOptNum(raw: string): number | undefined {
  if (!raw.trim()) return undefined;
  const n = Number(raw);
  return Number.isFinite(n) ? n : undefined;
}

function toNumArr(raw: unknown): number[] {
  return Array.isArray(raw)
    ? raw.filter((v): v is number => typeof v === "number" && Number.isFinite(v))
    : [];
}

export function Ep26Editor({ value, disabled, onChange }: EditorProps) {
  const xArr = toNumArr(value.x_current);
  const yArr = toNumArr(value.y_candidate);
  const hasPairs = xArr.length > 0 || yArr.length > 0;
  const pairCount = hasPairs ? Math.max(xArr.length, yArr.length) : 3;
  const pairs = Array.from({ length: pairCount }, (_, i) => ({
    x: hasPairs ? xArr[i] : undefined,
    y: hasPairs ? yArr[i] : undefined,
  }));
  const mode = value.mode === "PERCENT" ? "PERCENT" : "ABSOLUTE";
  const cd = typeof value.cd === "number" ? value.cd : 4;
  const rl = typeof value.rl === "number" ? value.rl : 2.6;
  const priorDrifts = toNumArr(value.prior_lot_drifts);
  const designedN = typeof value.designed_n === "number" ? value.designed_n : "";

  const emit = (
    nextPairs: Array<{ x?: number; y?: number }>,
    extra?: Record<string, unknown>,
  ) => {
    const validPairs = nextPairs.filter(
      (p): p is { x: number; y: number } => typeof p.x === "number" && typeof p.y === "number",
    );
    onChange({
      ...value,
      mode,
      cd,
      rl,
      prior_lot_drifts: priorDrifts,
      x_current: validPairs.map((p) => p.x),
      y_candidate: validPairs.map((p) => p.y),
      ...extra,
    });
  };

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
        <label className="space-y-1 text-xs font-medium">
          <span>Đơn vị sai khác</span>
          <Select disabled={disabled} value={mode} onChange={(e) => emit(pairs, { mode: e.target.value })}>
            <option value="ABSOLUTE">Tuyệt đối (Y − X)</option>
            <option value="PERCENT">Phần trăm (%)</option>
          </Select>
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Sai khác tới hạn (CD)</span>
          <Input type="number" step="any" disabled={disabled} value={cd} onChange={(e) => emit(pairs, { cd: toNum(e.target.value, 4) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Giới hạn bác bỏ (RL &lt;= CD)</span>
          <Input type="number" step="any" disabled={disabled} value={rl} onChange={(e) => emit(pairs, { rl: toNum(e.target.value, 2.6) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Cỡ mẫu thiết kế (designed_n)</span>
          <Input type="number" step="1" disabled={disabled} value={designedN} onChange={(e) => { const n = toOptNum(e.target.value); emit(pairs, { designed_n: n !== undefined ? Math.max(1, Math.round(n)) : undefined }); }} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Độ trôi các lô trước</span>
          <NumberListField
            disabled={disabled}
            className="font-mono text-xs"
            values={priorDrifts}
            onChangeValues={(vals) => emit(pairs, { prior_lot_drifts: vals })}
            placeholder="VD: 0.5, 0.5"
          />
        </label>
      </div>

      <div className="flex items-center justify-between">
        <span className="text-xs font-semibold text-foreground">
          Cặp mẫu đo song song Lô hiện hành (X) &amp; Lô mới (Y)
        </span>
        {!disabled ? (
          <Button type="button" variant="outline" size="sm" onClick={() => emit([...pairs, { x: 0, y: 0 }])}>
            <Plus className="size-3.5" aria-hidden="true" />
            <span>Thêm cặp mẫu</span>
          </Button>
        ) : null}
      </div>

      <div className="clinical-table-wrap max-h-80" tabIndex={0}>
        <table className="clinical-table">
          <caption className="sr-only">Bảng so sánh lô cũ và lô mới CLSI EP26-Ed2</caption>
          <thead>
            <tr>
              <th scope="col">Mẫu</th>
              <th scope="col" className="num-col">Lô hiện hành (X)</th>
              <th scope="col" className="num-col">Lô mới (Y)</th>
              <th scope="col" className="num-col">Chênh lệch</th>
              {!disabled ? <th scope="col">Xóa</th> : null}
            </tr>
          </thead>
          <tbody>
            {pairs.map((p, idx) => {
              const hasBoth = p.x !== undefined && p.y !== undefined;
              const diff =
                hasBoth && mode === "PERCENT" && p.x !== 0
                  ? ((p.y! - p.x!) / p.x!) * 100
                  : hasBoth
                    ? p.y! - p.x!
                    : null;
              return (
                <tr key={idx}>
                  <th scope="row" className="tabular-nums font-medium">M{idx + 1}</th>
                  <td className="p-1"><Input type="number" step="any" disabled={disabled} aria-label={`Lô cũ mẫu ${idx + 1}`} className="h-8 text-right tabular-nums" value={p.x ?? ""} onChange={(e) => emit(pairs.map((item, i) => (i === idx ? { x: toOptNum(e.target.value), y: item.y ?? 0 } : item)))} /></td>
                  <td className="p-1"><Input type="number" step="any" disabled={disabled} aria-label={`Lô mới mẫu ${idx + 1}`} className="h-8 text-right tabular-nums" value={p.y ?? ""} onChange={(e) => emit(pairs.map((item, i) => (i === idx ? { x: item.x ?? 0, y: toOptNum(e.target.value) } : item)))} /></td>
                  <td className="num-col">{diff !== null ? `${Number(diff.toFixed(3))}${mode === "PERCENT" ? "%" : ""}` : "—"}</td>
                  {!disabled ? (
                    <td className="p-1">
                      <Button type="button" variant="ghost" size="icon" disabled={pairs.length <= 3} aria-label={`Xóa mẫu ${idx + 1}`} onClick={() => emit(pairs.filter((_, i) => i !== idx))}>
                        <Trash2 className="size-3.5 text-destructive" aria-hidden="true" />
                      </Button>
                    </td>
                  ) : null}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
