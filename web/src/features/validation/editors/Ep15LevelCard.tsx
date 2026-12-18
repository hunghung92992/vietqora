import { Trash2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";
import { Ep15ScenarioFields } from "./Ep15ScenarioFields";

export interface Ep15LevelForm {
  level_name: string;
  days: number[][];
  claim: { unit: "SD" | "CV_PCT"; repeatability: number; within_lab: number };
  target_value?: number;
  scenario?: Record<string, unknown>;
  allowable_bias?: number;
  allowable_bias_unit: "ABSOLUTE" | "PERCENT";
}

function toNum(raw: string, fallback = 0): number {
  const n = Number(raw);
  return Number.isFinite(n) ? n : fallback;
}

export interface Ep15LevelCardProps {
  level: Ep15LevelForm;
  index: number;
  canRemove: boolean;
  disabled: boolean;
  onUpdate: (patch: Partial<Ep15LevelForm>) => void;
  onRemove: () => void;
}

export function Ep15LevelCard({
  level,
  index,
  canRemove,
  disabled,
  onUpdate,
  onRemove,
}: Ep15LevelCardProps) {
  const maxReps = Math.max(5, ...level.days.map((r) => r.length));

  return (
    <div className="space-y-3 rounded-md border border-border bg-card p-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-1 flex-wrap items-center gap-2">
          <Label htmlFor={`ep15-name-${index}`} className="text-xs">Tên mức</Label>
          <Input
            id={`ep15-name-${index}`}
            disabled={disabled}
            value={level.level_name}
            onChange={(e) => onUpdate({ level_name: e.target.value })}
            className="max-w-xs"
          />
        </div>
        {!disabled && canRemove ? (
          <Button type="button" variant="ghost" size="sm" onClick={onRemove}>
            <Trash2 className="size-3.5 text-destructive" aria-hidden="true" />
            <span>Xóa mức</span>
          </Button>
        ) : null}
      </div>

      <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
        <label className="space-y-1 text-xs font-medium">
          <span>Đơn vị công bố NSX</span>
          <Select
            disabled={disabled}
            value={level.claim.unit}
            onChange={(e) =>
              onUpdate({
                claim: { ...level.claim, unit: e.target.value === "CV_PCT" ? "CV_PCT" : "SD" },
              })
            }
          >
            <option value="SD">SD tuyệt đối</option>
            <option value="CV_PCT">CV (%)</option>
          </Select>
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Công bố Độ lặp lại (σ_R)</span>
          <Input
            type="number"
            step="any"
            disabled={disabled}
            value={level.claim.repeatability}
            onChange={(e) =>
              onUpdate({ claim: { ...level.claim, repeatability: toNum(e.target.value, 0) } })
            }
          />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Công bố Trong phòng (σ_WL)</span>
          <Input
            type="number"
            step="any"
            disabled={disabled}
            value={level.claim.within_lab}
            onChange={(e) =>
              onUpdate({ claim: { ...level.claim, within_lab: toNum(e.target.value, 0) } })
            }
          />
        </label>
        <label className="space-y-1 text-xs font-medium">
          <span>Giá trị đích TV (tùy chọn)</span>
          <Input
            type="number"
            step="any"
            disabled={disabled}
            value={level.target_value ?? ""}
            onChange={(e) =>
              onUpdate({ target_value: e.target.value === "" ? undefined : toNum(e.target.value) })
            }
          />
        </label>
      </div>

      <Ep15ScenarioFields
        scenario={level.scenario}
        allowableBias={level.allowable_bias}
        allowableBiasUnit={level.allowable_bias_unit}
        disabled={disabled}
        onScenarioChange={(scenario) => onUpdate({ scenario })}
        onBiasUnitChange={(allowable_bias_unit) => onUpdate({ allowable_bias_unit })}
        onBiasChange={(allowable_bias) => onUpdate({ allowable_bias })}
      />

      <div className="space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="text-xs font-semibold text-foreground">
            Ma trận đo lặp ({level.days.length} ngày × {maxReps} lần lặp)
          </span>
          {!disabled ? (
            <div className="flex gap-1.5">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => onUpdate({ days: [...level.days, []] })}
              >
                + Ngày
              </Button>
              {level.days.length > 2 ? (
                <Button type="button" variant="ghost" size="sm" onClick={() => onUpdate({ days: level.days.slice(0, -1) })}>
                  − Bớt ngày
                </Button>
              ) : null}
            </div>
          ) : null}
        </div>

        <div className="clinical-table-wrap" tabIndex={0}>
          <table className="clinical-table">
            <caption className="sr-only">Bảng số liệu lặp EP15-A3 cho {level.level_name}</caption>
            <thead>
              <tr>
                <th scope="col">Ngày</th>
                {Array.from({ length: maxReps }, (_, rIdx) => (
                  <th key={rIdx} scope="col" className="num-col">Lần {rIdx + 1}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {level.days.map((row, dayIdx) => (
                <tr key={dayIdx}>
                  <th scope="row" className="whitespace-nowrap font-medium">Ngày {dayIdx + 1}</th>
                  {Array.from({ length: maxReps }, (_, repIdx) => (
                    <td key={repIdx} className="p-1">
                      <Input
                        type="number"
                        step="any"
                        disabled={disabled || repIdx > row.length}
                        aria-label={`${level.level_name} ngày ${dayIdx + 1} lần ${repIdx + 1}`}
                        className="h-8 min-w-[72px] text-right tabular-nums"
                        value={row[repIdx] !== undefined ? Number(row[repIdx].toPrecision(12)) : ""}
                        onChange={(e) => {
                          const raw = e.target.value.trim();
                          const nextDays = level.days.map((d, di) => {
                            if (di !== dayIdx) return d;
                            const copy = [...d];
                            if (raw === "") {
                              if (repIdx === copy.length - 1) copy.pop();
                              return copy;
                            }
                            const parsed = toNum(raw, NaN);
                            if (!Number.isFinite(parsed)) return copy;
                            copy[repIdx] = parsed;
                            return copy;
                          });
                          onUpdate({ days: nextDays });
                        }}
                      />
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
