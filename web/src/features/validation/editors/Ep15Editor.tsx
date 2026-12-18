import { Plus } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { isRecord } from "../utils";
import { Ep15LevelCard, type Ep15LevelForm } from "./Ep15LevelCard";

export interface EditorProps {
  value: Record<string, unknown>;
  disabled: boolean;
  onChange: (next: Record<string, unknown>) => void;
}

function toNum(raw: string, fallback = 0): number {
  const n = Number(raw);
  return Number.isFinite(n) ? n : fallback;
}

function emptyLevel(index: number): Ep15LevelForm {
  return {
    level_name: `QC Mức ${index + 1}`,
    days: Array.from({ length: 5 }, () => []),
    claim: { unit: "SD", repeatability: 0.1, within_lab: 0.12 },
    target_value: undefined,
    scenario: { type: "DE_CONVENTIONAL" },
    allowable_bias: undefined,
    allowable_bias_unit: "ABSOLUTE",
  };
}

function normalizeLevels(raw: Record<string, unknown>): Ep15LevelForm[] {
  const arr = Array.isArray(raw.levels) ? raw.levels : [];
  if (arr.length === 0) return [emptyLevel(0)];
  return arr.filter(isRecord).map((lvl, idx) => {
    const claim = isRecord(lvl.claim) ? lvl.claim : {};
    const daysRaw = Array.isArray(lvl.days) ? lvl.days : [];
    const days = daysRaw.map((row) =>
      Array.isArray(row)
        ? row.filter((v): v is number => typeof v === "number" && Number.isFinite(v))
        : [],
    );
    return {
      level_name: typeof lvl.level_name === "string" ? lvl.level_name : `QC Mức ${idx + 1}`,
      days: days.length > 0 ? days : Array.from({ length: 5 }, () => []),
      claim: {
        unit: claim.unit === "CV_PCT" ? "CV_PCT" : "SD",
        repeatability: typeof claim.repeatability === "number" ? claim.repeatability : 0.1,
        within_lab: typeof claim.within_lab === "number" ? claim.within_lab : 0.12,
      },
      target_value: typeof lvl.target_value === "number" ? lvl.target_value : undefined,
      scenario: isRecord(lvl.scenario) ? lvl.scenario : { type: "DE_CONVENTIONAL" },
      allowable_bias: typeof lvl.allowable_bias === "number" ? lvl.allowable_bias : undefined,
      allowable_bias_unit: lvl.allowable_bias_unit === "PERCENT" ? "PERCENT" : "ABSOLUTE",
    };
  });
}

export function Ep15Editor({ value, disabled, onChange }: EditorProps) {
  const alpha = typeof value.alpha === "number" ? value.alpha : 0.05;
  const grubbsAlpha = typeof value.grubbs_alpha === "number" ? value.grubbs_alpha : 0.01;
  const levels = normalizeLevels(value);

  const emit = (nextLevels: Ep15LevelForm[], nextAlpha = alpha, nextGrubbs = grubbsAlpha) => {
    onChange({
      alpha: nextAlpha,
      grubbs_alpha: nextGrubbs,
      n_sample: nextLevels.length,
      levels: nextLevels,
    });
  };

  return (
    <div className="space-y-4">
      <div className="grid gap-3 rounded-md border border-border bg-background/50 p-3 sm:grid-cols-3">
        <label className="space-y-1 text-xs font-medium">
          <span>Mức ý nghĩa α (UVL/Độ đúng)</span>
          <Input
            type="number"
            step="0.01"
            disabled={disabled}
            value={alpha}
            onChange={(e) => emit(levels, toNum(e.target.value, 0.05), grubbsAlpha)}
          />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Mức ý nghĩa Grubbs (α_G)</span>
          <Input
            type="number"
            step="0.005"
            disabled={disabled}
            value={grubbsAlpha}
            onChange={(e) => emit(levels, alpha, toNum(e.target.value, 0.01))}
          />
        </label>
        <div className="flex items-end justify-end">
          {!disabled ? (
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => emit([...levels, emptyLevel(levels.length)])}
            >
              <Plus className="size-3.5" aria-hidden="true" />
              <span>Thêm mức QC</span>
            </Button>
          ) : null}
        </div>
      </div>

      {levels.map((lvl, idx) => (
        <Ep15LevelCard
          key={idx}
          level={lvl}
          index={idx}
          canRemove={levels.length > 1}
          disabled={disabled}
          onUpdate={(patch) =>
            emit(levels.map((item, i) => (i === idx ? { ...item, ...patch } : item)))
          }
          onRemove={() => emit(levels.filter((_, i) => i !== idx))}
        />
      ))}
    </div>
  );
}
