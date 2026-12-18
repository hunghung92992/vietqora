import { StructuredProtocolEditor, type ProtocolField } from "./StructuredProtocolEditor";
import type { EditorProps } from "./Ep15Editor";

const ep26Fields: ProtocolField[] = [{ kind: "objects", key: "levels", label: "Mức kiểm tra lô", fields: [
  { kind: "numbers", key: "current_lot_values", label: "Kết quả lô hiện tại" },
  { kind: "numbers", key: "new_lot_values", label: "Kết quả lô mới" },
  { kind: "number", key: "critical_difference", label: "Sai khác tới hạn (CD)", initial: 4 },
  { kind: "number", key: "rejection_limit", label: "Giới hạn bác bỏ (RL)", initial: 2 },
]}];
const rapidFields: ProtocolField[] = [
  { kind: "number", key: "tp", label: "Dương tính thật (TP)", initial: 0, step: 1, integer: true, min: 0 },
  { kind: "number", key: "fp", label: "Dương tính giả (FP)", initial: 0, step: 1, integer: true, min: 0 },
  { kind: "number", key: "fn", label: "Âm tính giả (FN)", initial: 0, step: 1, integer: true, min: 0 },
  { kind: "number", key: "tn", label: "Âm tính thật (TN)", initial: 0, step: 1, integer: true, min: 0 },
  { kind: "number", key: "invalid_count", label: "Số kết quả không hợp lệ", initial: 0, step: 1, integer: true, min: 0 },
  { kind: "number", key: "min_ppa", label: "PPA tối thiểu (%)", initial: 85 },
  { kind: "number", key: "min_npa", label: "NPA tối thiểu (%)", initial: 85 },
  { kind: "number", key: "max_invalid_rate", label: "Tỷ lệ không hợp lệ tối đa (%)", initial: 5 },
];
const stabilityFields: ProtocolField[] = [
  { kind: "objects", key: "timepoints", label: "Mốc đánh giá ổn định", fields: [
    { kind: "number", key: "elapsed_days", label: "Số ngày đã mở", initial: 0 },
    { kind: "numbers", key: "values", label: "Kết quả đo lặp lại" },
  ] },
  { kind: "number", key: "drift_limit", label: "Giới hạn độ trôi tối đa (đơn vị đo)", initial: 5 },
  { kind: "number", key: "claimed_days", label: "Số ngày công bố", initial: 4 },
];

export function ReagentEp26Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={ep26Fields} />; }
export function ReagentEp12Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={rapidFields} />; }
export function ReagentEp25Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={stabilityFields} />; }
