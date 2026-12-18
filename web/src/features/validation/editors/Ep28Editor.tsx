import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import type { EditorProps } from "./Ep15Editor";
import { NumberListField } from "./NumberListField";

function toNum(raw: string, fallback = 0): number {
  const n = Number(raw);
  return Number.isFinite(n) ? n : fallback;
}

export function Ep28Editor({ value, disabled, onChange }: EditorProps) {
  const mode = value.mode === "ESTABLISH_120" ? "ESTABLISH_120" : "VERIFY_20";
  const values = Array.isArray(value.values)
    ? value.values.filter((v): v is number => typeof v === "number" && Number.isFinite(v))
    : [];
  const claimedLower = typeof value.claimed_lower === "number" ? value.claimed_lower : "";
  const claimedUpper = typeof value.claimed_upper === "number" ? value.claimed_upper : "";
  const roundNo = value.round_no === 2 ? 2 : 1;

  const update = (next: Record<string, unknown>) => {
    if (next.mode === "ESTABLISH_120") {
      onChange({ mode: "ESTABLISH_120", values: next.values ?? values });
    } else {
      onChange({
        mode: "VERIFY_20",
        claimed_lower: "claimed_lower" in next ? next.claimed_lower : value.claimed_lower,
        claimed_upper: "claimed_upper" in next ? next.claimed_upper : value.claimed_upper,
        round_no: "round_no" in next ? next.round_no : roundNo,
        values: "values" in next ? next.values : values,
      });
    }
  };

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <label className="space-y-1 text-xs font-medium">
          <span>Chế độ đánh giá</span>
          <Select
            disabled={disabled}
            value={mode}
            onChange={(e) =>
              update({ mode: e.target.value === "ESTABLISH_120" ? "ESTABLISH_120" : "VERIFY_20" })
            }
          >
            <option value="VERIFY_20">Xác nhận chuyển giao (n = 20)</option>
            <option value="ESTABLISH_120">Thiết lập phi tham số (n &gt;= 120)</option>
          </Select>
        </label>

        {mode === "VERIFY_20" ? (
          <>
            <label className="space-y-1 text-xs font-medium">
              <span>Cận dưới công bố (L)</span>
              <Input type="number" step="any" disabled={disabled} value={claimedLower} onChange={(e) => update({ mode: "VERIFY_20", claimed_lower: e.target.value === "" ? undefined : toNum(e.target.value) })} />
            </label>
            <label className="space-y-1 text-xs font-medium">
              <span>Cận trên công bố (U)</span>
              <Input type="number" step="any" disabled={disabled} value={claimedUpper} onChange={(e) => update({ mode: "VERIFY_20", claimed_upper: e.target.value === "" ? undefined : toNum(e.target.value) })} />
            </label>
            <label className="space-y-1 text-xs font-medium">
              <span>Vòng thu thập</span>
              <Select disabled={disabled} value={String(roundNo)} onChange={(e) => update({ mode: "VERIFY_20", round_no: e.target.value === "2" ? 2 : 1 })}>
                <option value="1">Vòng 1 (20 mẫu đầu)</option>
                <option value="2">Vòng 2 (20 mẫu bổ sung)</option>
              </Select>
            </label>
          </>
        ) : null}
      </div>

      <div className="space-y-1.5">
        <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
          <label htmlFor="ep28-values" className="font-medium text-foreground">
            Danh sách giá trị mẫu người khỏe mạnh (Zero-PII — cách nhau bởi dấu phẩy, Tab hoặc xuống dòng)
          </label>
          <Badge variant="secondary" className="tabular-nums">
            Hiện có: {values.length} mẫu {mode === "VERIFY_20" ? "(cần đúng 20)" : "(cần >= 120)"}
          </Badge>
        </div>
        <NumberListField
          id="ep28-values"
          multiline
          rows={5}
          disabled={disabled}
          className="font-mono text-xs"
          values={values}
          onChangeValues={(nextValues) => update({ mode, values: nextValues })}
          placeholder="3.85, 4.10, 4.20, 4.30..."
        />
      </div>
    </div>
  );
}
