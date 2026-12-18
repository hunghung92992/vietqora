import { Plus, Trash2 } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { isRecord } from "../utils";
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

interface LowSample {
  sample_id: string;
  values: number[];
}

interface LoqRow {
  target_value?: number;
  values: number[];
}

export function Ep17Editor({ value, disabled, onChange }: EditorProps) {
  const det = isRecord(value.detection) ? value.detection : {};
  const mode =
    det.mode === "ESTABLISH_PARAMETRIC" || det.mode === "ESTABLISH_NON_PARAMETRIC"
      ? det.mode
      : "VERIFY";
  const blankValues = Array.isArray(det.blank_values)
    ? det.blank_values.filter((v): v is number => typeof v === "number" && Number.isFinite(v))
    : [];
  const lowSamples: LowSample[] =
    Array.isArray(det.low_samples) && det.low_samples.length > 0
      ? det.low_samples.filter(isRecord).map((s, idx) => ({
          sample_id: typeof s.sample_id === "string" ? s.sample_id : `LOW-${idx + 1}`,
          values: Array.isArray(s.values)
            ? s.values.filter((v): v is number => typeof v === "number" && Number.isFinite(v))
            : [],
        }))
      : [{ sample_id: "LOW-1", values: [] }];

  const loqLevels: LoqRow[] = Array.isArray(value.loq_levels)
    ? value.loq_levels.filter(isRecord).map((row) => ({
        target_value: typeof row.target_value === "number" ? row.target_value : undefined,
        values: Array.isArray(row.values)
          ? row.values.filter((v): v is number => typeof v === "number" && Number.isFinite(v))
          : [],
      }))
    : [];
  const loqModel =
    value.loq_model === "RMS" || value.loq_model === "CV_ONLY"
      ? value.loq_model
      : "WESTGARD2_SD";
  const loqGoalPct = typeof value.loq_goal_pct === "number" ? value.loq_goal_pct : "";

  const baseDetection = () => ({
    mode,
    alpha: typeof det.alpha === "number" ? det.alpha : 0.05,
    beta: typeof det.beta === "number" ? det.beta : 0.05,
    claimed_lob: det.claimed_lob,
    claimed_lod: det.claimed_lod,
    blank_values: blankValues,
    low_samples: lowSamples,
  });

  const updateDet = (patch: Record<string, unknown>) => {
    onChange({
      ...value,
      detection: {
        ...baseDetection(),
        ...patch,
      },
    });
  };

  const updateLoq = (patch: Record<string, unknown>) => {
    onChange({
      ...value,
      detection: baseDetection(),
      ...patch,
    });
  };

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
        <label className="space-y-1 text-xs font-medium">
          <span>Chế độ EP17-A2</span>
          <Select disabled={disabled} value={mode} onChange={(e) => updateDet({ mode: e.target.value })}>
            <option value="VERIFY">Xác nhận (VERIFY)</option>
            <option value="ESTABLISH_PARAMETRIC">Thiết lập tham số</option>
            <option value="ESTABLISH_NON_PARAMETRIC">Thiết lập phi tham số</option>
          </Select>
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>LoB công bố</span>
          <Input type="number" step="any" disabled={disabled} value={typeof det.claimed_lob === "number" ? det.claimed_lob : ""} onChange={(e) => updateDet({ claimed_lob: toOptNum(e.target.value) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>LoD công bố (tùy chọn)</span>
          <Input type="number" step="any" disabled={disabled} value={typeof det.claimed_lod === "number" ? det.claimed_lod : ""} onChange={(e) => updateDet({ claimed_lod: toOptNum(e.target.value) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>α (Blank)</span>
          <Input type="number" step="0.01" disabled={disabled} value={typeof det.alpha === "number" ? det.alpha : 0.05} onChange={(e) => updateDet({ alpha: toNum(e.target.value, 0.05) })} />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>β (Low)</span>
          <Input type="number" step="0.01" disabled={disabled} value={typeof det.beta === "number" ? det.beta : 0.05} onChange={(e) => updateDet({ beta: toNum(e.target.value, 0.05) })} />
        </label>
      </div>

      <div className="space-y-1.5">
        <div className="flex items-center justify-between text-xs">
          <label htmlFor="ep17-blanks" className="font-medium text-foreground">Dãy giá trị Mẫu trắng (Blank)</label>
          <Badge variant="secondary" className="tabular-nums">n = {blankValues.length}</Badge>
        </div>
        <NumberListField
          id="ep17-blanks"
          multiline
          rows={2}
          disabled={disabled}
          className="font-mono text-xs"
          values={blankValues}
          onChangeValues={(vals) => updateDet({ blank_values: vals })}
        />
      </div>

      <div className="space-y-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-semibold text-foreground">Chuỗi Mẫu nồng độ thấp (Low Samples)</span>
          {!disabled ? (
            <Button type="button" variant="outline" size="sm" onClick={() => updateDet({ low_samples: [...lowSamples, { sample_id: `LOW-${lowSamples.length + 1}`, values: [] }] })}>
              <Plus className="size-3.5" aria-hidden="true" />
              <span>Thêm chuỗi mẫu thấp</span>
            </Button>
          ) : null}
        </div>
        {lowSamples.map((series, idx) => (
          <div key={idx} className="grid gap-2 rounded-md border border-border p-2.5 sm:grid-cols-[140px_1fr_auto]">
            <Input disabled={disabled} aria-label={`Mã mẫu thấp ${idx + 1}`} value={series.sample_id} onChange={(e) => updateDet({ low_samples: lowSamples.map((s, i) => (i === idx ? { ...s, sample_id: e.target.value } : s)) })} />
            <NumberListField
              disabled={disabled}
              aria-label={`Giá trị chuỗi ${series.sample_id}`}
              className="font-mono text-xs"
              values={series.values}
              onChangeValues={(vals) =>
                updateDet({
                  low_samples: lowSamples.map((s, i) => (i === idx ? { ...s, values: vals } : s)),
                })
              }
              placeholder="0.08, 0.09, 0.07..."
            />
            {!disabled && lowSamples.length > 1 ? (
              <Button type="button" variant="ghost" size="icon" aria-label={`Xóa chuỗi ${series.sample_id}`} onClick={() => updateDet({ low_samples: lowSamples.filter((_, i) => i !== idx) })}>
                <Trash2 className="size-3.5 text-destructive" aria-hidden="true" />
              </Button>
            ) : null}
          </div>
        ))}
      </div>

      <details className="rounded-md border border-border bg-background/50 p-3 text-xs">
        <summary className="cursor-pointer font-medium text-foreground">
          Mở rộng đánh giá LoQ (tùy chọn — {loqLevels.length} mức)
        </summary>
        <div className="mt-3 space-y-3">
          <div className="grid gap-3 sm:grid-cols-3">
            <label className="space-y-1 font-medium">
              <span>Mô hình LoQ</span>
              <Select disabled={disabled} value={loqModel} onChange={(e) => updateLoq({ loq_model: e.target.value })}>
                <option value="WESTGARD2_SD">Westgard |Bias| + 2SD</option>
                <option value="RMS">RMS (Sai số toàn phần)</option>
                <option value="CV_ONLY">Chỉ theo CV%</option>
              </Select>
            </label>
            <label className="space-y-1 font-medium">
              <span>Mục tiêu LoQ (%)</span>
              <Input type="number" step="any" disabled={disabled} value={loqGoalPct} onChange={(e) => updateLoq({ loq_goal_pct: toOptNum(e.target.value) })} />
            </label>
            <div className="flex items-end">
              {!disabled ? (
                <Button type="button" variant="outline" size="sm" onClick={() => updateLoq({ loq_goal_pct: typeof value.loq_goal_pct === "number" ? value.loq_goal_pct : 20, loq_levels: [...loqLevels, { target_value: 0.1, values: [] }] })}>
                  + Thêm mức LoQ
                </Button>
              ) : null}
            </div>
          </div>
          {loqLevels.map((row, idx) => (
            <div key={idx} className="grid gap-2 sm:grid-cols-[120px_1fr_auto]">
              <Input type="number" step="any" disabled={disabled} aria-label={`Giá trị đích LoQ mức ${idx + 1}`} value={row.target_value ?? ""} onChange={(e) => updateLoq({ loq_levels: loqLevels.map((r, i) => (i === idx ? { ...r, target_value: toOptNum(e.target.value) } : r)) })} />
              <NumberListField
                disabled={disabled}
                aria-label={`Giá trị đo LoQ mức ${idx + 1}`}
                className="font-mono text-xs"
                values={row.values}
                onChangeValues={(vals) =>
                  updateLoq({
                    loq_levels: loqLevels.map((r, i) => (i === idx ? { ...r, values: vals } : r)),
                  })
                }
              />
              {!disabled ? (
                <Button type="button" variant="ghost" size="icon" aria-label={`Xóa mức LoQ ${idx + 1}`} onClick={() => updateLoq({ loq_levels: loqLevels.filter((_, i) => i !== idx) })}>
                  <Trash2 className="size-3.5 text-destructive" aria-hidden="true" />
                </Button>
              ) : null}
            </div>
          ))}
        </div>
      </details>
    </div>
  );
}
