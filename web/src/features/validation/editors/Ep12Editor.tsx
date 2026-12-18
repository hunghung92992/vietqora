import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import type { EditorProps } from "./Ep15Editor";

function toNum(raw: string, fallback = 0): number {
  const n = Number(raw);
  return Number.isFinite(n) ? n : fallback;
}

function toOptNum(raw: string): number | undefined {
  if (!raw.trim()) return undefined;
  const n = Number(raw);
  return Number.isFinite(n) ? n : undefined;
}

export function Ep12Editor({ value, disabled, onChange }: EditorProps) {
  const refType =
    value.reference_type === "CLINICAL_REFERENCE"
      ? "CLINICAL_REFERENCE"
      : "COMPARATIVE_METHOD";
  const a = typeof value.a === "number" ? value.a : 0;
  const b = typeof value.b === "number" ? value.b : 0;
  const c = typeof value.c === "number" ? value.c : 0;
  const d = typeof value.d === "number" ? value.d : 0;
  const equivocal = typeof value.equivocal_count === "number" ? value.equivocal_count : 0;
  const alpha = typeof value.alpha === "number" ? value.alpha : 0.05;
  const prevalence = typeof value.prevalence === "number" ? value.prevalence : "";
  const minPos = typeof value.min_pos_pct === "number" ? value.min_pos_pct : "";
  const minNeg = typeof value.min_neg_pct === "number" ? value.min_neg_pct : "";

  const patch = (updates: Record<string, unknown>) => {
    onChange({
      reference_type: refType,
      a,
      b,
      c,
      d,
      equivocal_count: equivocal,
      alpha,
      ...value,
      ...updates,
    });
  };

  const toCount = (raw: string) => Math.max(0, Math.round(toNum(raw, 0)));

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <label className="space-y-1 text-xs font-medium">
          <span>Loại tham chiếu đối chiếu</span>
          <Select disabled={disabled} value={refType} onChange={(e) => patch({ reference_type: e.target.value })}>
            <option value="COMPARATIVE_METHOD">Phương pháp so sánh (PPA / NPA / OPA)</option>
            <option value="CLINICAL_REFERENCE">Chuẩn lâm sàng (Sens / Spec / LR / PPV)</option>
          </Select>
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Ngưỡng tối thiểu Dương (%)</span>
          <Input type="number" step="any" disabled={disabled} value={minPos} onChange={(e) => patch({ min_pos_pct: toOptNum(e.target.value) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Ngưỡng tối thiểu Âm (%)</span>
          <Input type="number" step="any" disabled={disabled} value={minNeg} onChange={(e) => patch({ min_neg_pct: toOptNum(e.target.value) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Số mẫu vùng xám (Equivocal)</span>
          <Input type="number" step="1" disabled={disabled} value={equivocal} onChange={(e) => patch({ equivocal_count: toCount(e.target.value) })} />
        </label>
      </div>

      <div className="clinical-table-wrap" tabIndex={0}>
        <table className="clinical-table">
          <caption className="sr-only">Bảng chéo 2x2 định tính CLSI EP12-Ed3</caption>
          <thead>
            <tr>
              <th scope="col">Phương pháp đánh giá \ Tham chiếu</th>
              <th scope="col" className="num-col">Tham chiếu Dương (+)</th>
              <th scope="col" className="num-col">Tham chiếu Âm (−)</th>
              <th scope="col" className="num-col">Tổng dòng</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row" className="font-medium">Phương pháp mới Dương (+)</th>
              <td className="p-1.5"><Input type="number" min={0} step={1} disabled={disabled} aria-label="Ô a (Dương thật)" className="h-8 text-right tabular-nums" value={a} onChange={(e) => patch({ a: toCount(e.target.value) })} /></td>
              <td className="p-1.5"><Input type="number" min={0} step={1} disabled={disabled} aria-label="Ô b (Dương giả)" className="h-8 text-right tabular-nums" value={b} onChange={(e) => patch({ b: toCount(e.target.value) })} /></td>
              <td className="num-col font-medium">{a + b}</td>
            </tr>
            <tr>
              <th scope="row" className="font-medium">Phương pháp mới Âm (−)</th>
              <td className="p-1.5"><Input type="number" min={0} step={1} disabled={disabled} aria-label="Ô c (Âm giả)" className="h-8 text-right tabular-nums" value={c} onChange={(e) => patch({ c: toCount(e.target.value) })} /></td>
              <td className="p-1.5"><Input type="number" min={0} step={1} disabled={disabled} aria-label="Ô d (Âm thật)" className="h-8 text-right tabular-nums" value={d} onChange={(e) => patch({ d: toCount(e.target.value) })} /></td>
              <td className="num-col font-medium">{c + d}</td>
            </tr>
          </tbody>
        </table>
      </div>

      {refType === "CLINICAL_REFERENCE" ? (
        <div className="max-w-xs">
          <label className="space-y-1 text-xs font-medium">
            <span>Tỷ lệ hiện mắc Prevalence (0–1, tính PPV/NPV)</span>
            <Input type="number" step="0.01" disabled={disabled} value={prevalence} onChange={(e) => patch({ prevalence: toOptNum(e.target.value) })} placeholder="VD: 0.15" />
          </label>
        </div>
      ) : null}
    </div>
  );
}
