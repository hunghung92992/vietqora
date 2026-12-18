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

export function Ep09Editor({ value, disabled, onChange }: EditorProps) {
  const xArr = toNumArr(value.x);
  const yArr = toNumArr(value.y);
  const hasPairs = xArr.length > 0 || yArr.length > 0;
  const pairCount = hasPairs ? Math.max(xArr.length, yArr.length) : 3;
  const pairs = Array.from({ length: pairCount }, (_, i) => ({
    x: hasPairs ? xArr[i] : undefined,
    y: hasPairs ? yArr[i] : undefined,
  }));
  const method =
    value.method === "DEMING" || value.method === "WEIGHTED_DEMING"
      ? value.method
      : "PASSING_BABLOK";
  const lambdaRatio = typeof value.lambda_ratio === "number" ? value.lambda_ratio : 1;
  const mdlLevels = toNumArr(value.mdl_levels);
  const biasPct = typeof value.allowable_bias_pct === "number" ? value.allowable_bias_pct : "";
  const biasAbs = typeof value.allowable_bias_abs === "number" ? value.allowable_bias_abs : "";

  const emitPairs = (
    nextPairs: Array<{ x?: number; y?: number }>,
    extra?: Record<string, unknown>,
  ) => {
    const validPairs = nextPairs.filter(
      (p): p is { x: number; y: number } => typeof p.x === "number" && typeof p.y === "number",
    );
    onChange({
      ...value,
      method,
      lambda_ratio: lambdaRatio,
      mdl_levels: mdlLevels,
      x: validPairs.map((p) => p.x),
      y: validPairs.map((p) => p.y),
      ...extra,
    });
  };

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
        <label className="space-y-1 text-xs font-medium">
          <span>Thuật toán hồi quy</span>
          <Select disabled={disabled} value={method} onChange={(e) => emitPairs(pairs, { method: e.target.value })}>
            <option value="PASSING_BABLOK">Passing-Bablok</option>
            <option value="DEMING">Deming</option>
            <option value="WEIGHTED_DEMING">Weighted Deming</option>
          </Select>
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Tỷ số phương sai λ</span>
          <Input type="number" step="any" disabled={disabled} value={lambdaRatio} onChange={(e) => emitPairs(pairs, { lambda_ratio: toNum(e.target.value, 1) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Ngưỡng MDL (X_c)</span>
          <NumberListField
            disabled={disabled}
            className="font-mono text-xs"
            values={mdlLevels}
            onChangeValues={(vals) => emitPairs(pairs, { mdl_levels: vals })}
            placeholder="VD: 5.5, 7.0"
          />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Bias cho phép (%)</span>
          <Input type="number" step="any" disabled={disabled} value={biasPct} onChange={(e) => emitPairs(pairs, { allowable_bias_pct: toOptNum(e.target.value) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Bias cho phép tuyệt đối</span>
          <Input type="number" step="any" disabled={disabled} value={biasAbs} onChange={(e) => emitPairs(pairs, { allowable_bias_abs: toOptNum(e.target.value) })} />
        </label>
      </div>

      <div className="flex items-center justify-between">
        <span className="text-xs font-semibold text-foreground">
          Cặp mẫu đối chiếu ({pairs.length} cặp — dùng nút Dán Excel để nhập nhanh 40+ cặp)
        </span>
        {!disabled ? (
          <Button type="button" variant="outline" size="sm" onClick={() => emitPairs([...pairs, { x: 0, y: 0 }])}>
            <Plus className="size-3.5" aria-hidden="true" />
            <span>Thêm cặp mẫu</span>
          </Button>
        ) : null}
      </div>

      <div className="clinical-table-wrap max-h-80" tabIndex={0}>
        <table className="clinical-table">
          <caption className="sr-only">Bảng cặp giá trị X và Y cho CLSI EP09c</caption>
          <thead>
            <tr>
              <th scope="col">STT</th>
              <th scope="col" className="num-col">PP Tham chiếu (X)</th>
              <th scope="col" className="num-col">PP Đánh giá (Y)</th>
              <th scope="col" className="num-col">Chênh lệch (Y − X)</th>
              {!disabled ? <th scope="col">Xóa</th> : null}
            </tr>
          </thead>
          <tbody>
            {pairs.map((p, idx) => (
              <tr key={idx}>
                <th scope="row" className="tabular-nums font-medium">#{idx + 1}</th>
                <td className="p-1"><Input type="number" step="any" disabled={disabled} aria-label={`Giá trị X cặp ${idx + 1}`} className="h-8 text-right tabular-nums" value={p.x ?? ""} onChange={(e) => emitPairs(pairs.map((item, i) => (i === idx ? { x: toOptNum(e.target.value), y: item.y ?? 0 } : item)))} /></td>
                <td className="p-1"><Input type="number" step="any" disabled={disabled} aria-label={`Giá trị Y cặp ${idx + 1}`} className="h-8 text-right tabular-nums" value={p.y ?? ""} onChange={(e) => emitPairs(pairs.map((item, i) => (i === idx ? { x: item.x ?? 0, y: toOptNum(e.target.value) } : item)))} /></td>
                <td className="num-col">{p.x !== undefined && p.y !== undefined ? Number((p.y - p.x).toFixed(4)) : "—"}</td>
                {!disabled ? (
                  <td className="p-1">
                    <Button type="button" variant="ghost" size="icon" disabled={pairs.length <= 3} aria-label={`Xóa cặp ${idx + 1}`} onClick={() => emitPairs(pairs.filter((_, i) => i !== idx))}>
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
