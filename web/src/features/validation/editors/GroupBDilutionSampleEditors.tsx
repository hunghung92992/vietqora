import { StructuredProtocolEditor, type ProtocolField } from "./StructuredProtocolEditor";
import type { EditorProps } from "./Ep15Editor";

const ep34Fields: ProtocolField[] = [
  { kind: "objects", key: "levels", label: "Mức pha loãng", fields: [
    { kind: "number", key: "dilution_factor", label: "Hệ số pha loãng", initial: 2 },
    { kind: "number", key: "expected", label: "Nồng độ kỳ vọng sau hiệu chỉnh", initial: 100 },
    { kind: "numbers", key: "diluted_replicates", label: "Kết quả mẫu pha loãng lặp lại" },
  ] },
  { kind: "number", key: "allowable_bias_pct", label: "Bias cho phép (%)", initial: 10 },
];
const ep35Fields: ProtocolField[] = [
  { kind: "select", key: "mode", label: "Chế độ đánh giá", initial: "TUBE_EQUIVALENCE", options: [
    { value: "TUBE_EQUIVALENCE", label: "Tương đương ống mẫu" },
    { value: "SAMPLE_STABILITY", label: "Ổn định mẫu theo thời gian" },
  ] },
  { kind: "numbers", key: "primary", label: "Mẫu / ống chính", visibleWhen: { key: "mode", value: "TUBE_EQUIVALENCE" } },
  { kind: "numbers", key: "candidate", label: "Mẫu / ống so sánh", visibleWhen: { key: "mode", value: "TUBE_EQUIVALENCE" } },
  { kind: "objects", key: "timepoints", label: "Mốc thời gian ổn định", visibleWhen: { key: "mode", value: "SAMPLE_STABILITY" }, fields: [
    { kind: "number", key: "time_hours", label: "Thời gian (giờ)", initial: 0 },
    { kind: "numbers", key: "values", label: "Kết quả đo tại mốc thời gian" },
  ] },
  { kind: "number", key: "target_hours", label: "Thời gian mục tiêu (giờ, ổn định mẫu)", initial: 24, visibleWhen: { key: "mode", value: "SAMPLE_STABILITY" } },
  { kind: "number", key: "max_drift", label: "Độ trôi tối đa", initial: 5, visibleWhen: { key: "mode", value: "SAMPLE_STABILITY" } },
  { kind: "number", key: "allowable_bias", label: "Bias cho phép", initial: 2, visibleWhen: { key: "mode", value: "TUBE_EQUIVALENCE" } },
];

export function Ep34Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={ep34Fields} />; }
export function Ep35Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={ep35Fields} />; }
