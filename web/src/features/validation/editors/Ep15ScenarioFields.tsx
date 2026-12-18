import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";

function toNum(raw: string, fallback = 0): number {
  const n = Number(raw);
  return Number.isFinite(n) ? n : fallback;
}

export function defaultScenarioForType(type: string): Record<string, unknown> {
  switch (type) {
    case "A1_EXPANDED_K":
      return { type, expanded_u: 0.08, k_cov: 2 };
    case "A2_EXPANDED_COVERAGE":
      return { type, expanded_u: 0.08, coverage_pct: 95 };
    case "A3_INTERVAL_COVERAGE":
      return { type, lower: 5.4, upper: 5.6, coverage_pct: 95 };
    case "A4_STANDARD_U":
      return { type, standard_u: 0.04 };
    case "BC_PEER_GROUP":
      return { type, peer_sd: 0.12, n_labs: 45 };
    default:
      return { type: "DE_CONVENTIONAL" };
  }
}

export interface Ep15ScenarioFieldsProps {
  scenario?: Record<string, unknown>;
  allowableBias?: number;
  allowableBiasUnit: "ABSOLUTE" | "PERCENT";
  disabled: boolean;
  onScenarioChange: (scenario: Record<string, unknown>) => void;
  onBiasUnitChange: (unit: "ABSOLUTE" | "PERCENT") => void;
  onBiasChange: (val: number | undefined) => void;
}

export function Ep15ScenarioFields({
  scenario,
  allowableBias,
  allowableBiasUnit,
  disabled,
  onScenarioChange,
  onBiasUnitChange,
  onBiasChange,
}: Ep15ScenarioFieldsProps) {
  const scenType = String(scenario?.type ?? "DE_CONVENTIONAL");

  return (
    <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
      <label className="space-y-1 text-xs font-medium">
        <span>Kịch bản Độ đúng (6 kịch bản)</span>
        <Select
          disabled={disabled}
          value={scenType}
          onChange={(e) => onScenarioChange(defaultScenarioForType(e.target.value))}
        >
          <option value="DE_CONVENTIONAL">DE — Giá trị quy ước (không u_RM)</option>
          <option value="A1_EXPANDED_K">A1 — U mở rộng + hệ số k</option>
          <option value="A2_EXPANDED_COVERAGE">A2 — U mở rộng + % phủ</option>
          <option value="A3_INTERVAL_COVERAGE">A3 — Khoảng [L, U] + % phủ</option>
          <option value="A4_STANDARD_U">A4 — Độ KĐBĐ chuẩn u_RM</option>
          <option value="BC_PEER_GROUP">BC — Nhóm Peer Group (SD, n_labs)</option>
        </Select>
      </label>

      {scenType === "A1_EXPANDED_K" ? (
        <>
          <label className="space-y-1 text-xs font-medium">
            <span>U mở rộng (RM)</span>
            <Input type="number" step="any" disabled={disabled} value={Number(scenario?.expanded_u ?? 0)} onChange={(e) => onScenarioChange({ ...scenario, type: scenType, expanded_u: toNum(e.target.value) })} />
          </label>
          <label className="space-y-1 text-xs font-medium">
            <span>Hệ số phủ k</span>
            <Input type="number" step="any" disabled={disabled} value={Number(scenario?.k_cov ?? 2)} onChange={(e) => onScenarioChange({ ...scenario, type: scenType, k_cov: toNum(e.target.value, 2) })} />
          </label>
        </>
      ) : null}

      {scenType === "A2_EXPANDED_COVERAGE" ? (
        <>
          <label className="space-y-1 text-xs font-medium">
            <span>U mở rộng (RM)</span>
            <Input type="number" step="any" disabled={disabled} value={Number(scenario?.expanded_u ?? 0)} onChange={(e) => onScenarioChange({ ...scenario, type: scenType, expanded_u: toNum(e.target.value) })} />
          </label>
          <label className="space-y-1 text-xs font-medium">
            <span>% phủ (VD: 95)</span>
            <Input type="number" step="any" disabled={disabled} value={Number(scenario?.coverage_pct ?? 95)} onChange={(e) => onScenarioChange({ ...scenario, type: scenType, coverage_pct: toNum(e.target.value, 95) })} />
          </label>
        </>
      ) : null}

      {scenType === "A3_INTERVAL_COVERAGE" ? (
        <>
          <label className="space-y-1 text-xs font-medium">
            <span>Cận dưới L</span>
            <Input type="number" step="any" disabled={disabled} value={Number(scenario?.lower ?? 0)} onChange={(e) => onScenarioChange({ ...scenario, type: scenType, lower: toNum(e.target.value) })} />
          </label>
          <label className="space-y-1 text-xs font-medium">
            <span>Cận trên U</span>
            <Input type="number" step="any" disabled={disabled} value={Number(scenario?.upper ?? 0)} onChange={(e) => onScenarioChange({ ...scenario, type: scenType, upper: toNum(e.target.value) })} />
          </label>
          <label className="space-y-1 text-xs font-medium">
            <span>% phủ (VD: 95)</span>
            <Input type="number" step="any" disabled={disabled} value={Number(scenario?.coverage_pct ?? 95)} onChange={(e) => onScenarioChange({ ...scenario, type: scenType, coverage_pct: toNum(e.target.value, 95) })} />
          </label>
        </>
      ) : null}

      {scenType === "A4_STANDARD_U" ? (
        <label className="space-y-1 text-xs font-medium">
          <span>u_RM chuẩn</span>
          <Input type="number" step="any" disabled={disabled} value={Number(scenario?.standard_u ?? 0)} onChange={(e) => onScenarioChange({ type: scenType, standard_u: toNum(e.target.value) })} />
        </label>
      ) : null}

      {scenType === "BC_PEER_GROUP" ? (
        <>
          <label className="space-y-1 text-xs font-medium">
            <span>Peer SD</span>
            <Input type="number" step="any" disabled={disabled} value={Number(scenario?.peer_sd ?? 0)} onChange={(e) => onScenarioChange({ ...scenario, type: scenType, peer_sd: toNum(e.target.value) })} />
          </label>
          <label className="space-y-1 text-xs font-medium">
            <span>Số Lab (n_labs)</span>
            <Input type="number" step="1" disabled={disabled} value={Number(scenario?.n_labs ?? 30)} onChange={(e) => onScenarioChange({ ...scenario, type: scenType, n_labs: Math.max(1, Math.round(toNum(e.target.value, 1))) })} />
          </label>
        </>
      ) : null}

      <label className="space-y-1 text-xs font-medium">
        <span>Đơn vị Bias cho phép</span>
        <Select
          disabled={disabled}
          value={allowableBiasUnit}
          onChange={(e) => onBiasUnitChange(e.target.value === "PERCENT" ? "PERCENT" : "ABSOLUTE")}
        >
          <option value="ABSOLUTE">Tuyệt đối</option>
          <option value="PERCENT">Phần trăm (%)</option>
        </Select>
      </label>

      <label className="space-y-1 text-xs font-medium">
        <span>Bias cho phép ({allowableBiasUnit === "PERCENT" ? "%" : "tuyệt đối"})</span>
        <Input
          type="number"
          step="any"
          disabled={disabled}
          value={allowableBias ?? ""}
          onChange={(e) => onBiasChange(e.target.value === "" ? undefined : toNum(e.target.value))}
        />
      </label>
    </div>
  );
}
