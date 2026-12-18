import { StructuredProtocolEditor, type ProtocolField } from "./StructuredProtocolEditor";
import type { EditorProps } from "./Ep15Editor";

const ep05Fields: ProtocolField[] = [
  { kind: "cube", key: "days", label: "Ngày × lượt × lần lặp", initial: [] },
  { kind: "optionalNumber", key: "claim_r", label: "Giới hạn độ lặp lại (claim_r)", initial: 1 },
  { kind: "optionalNumber", key: "claim_wl", label: "Giới hạn độ chụm trong phòng (claim_wl)", initial: 2 },
];
const ep10Fields: ProtocolField[] = [
  { kind: "matrix", key: "days", label: "Mỗi ngày có 10 kết quả theo thứ tự quy trình", columns: Array.from({ length: 10 }, (_, index) => `Vị trí ${index + 1}`), initial: Array.from({ length: 5 }, () => Array.from({ length: 10 }, () => 0)) },
  { kind: "number", key: "low", label: "Mức thấp", initial: 90 },
  { kind: "number", key: "mid", label: "Mức trung bình", initial: 100 },
  { kind: "number", key: "high", label: "Mức cao", initial: 110 },
  { kind: "number", key: "allowable_bias", label: "Bias cho phép", initial: 5 },
];
const carryoverFields: ProtocolField[] = [
  { kind: "tuples", key: "cycles", label: "Chu kỳ H1–H3, L1–L3", columns: ["H1", "H2", "H3", "L1", "L2", "L3"], initial: [] },
  { kind: "number", key: "max_carryover_pct", label: "Carry-over tối đa (%)", initial: 5 },
  { kind: "number", key: "error_limit", label: "Giới hạn sai khác tuyệt đối", initial: 2 },
];

export function Ep05Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={ep05Fields} />; }
export function Ep10Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={ep10Fields} />; }
export function CarryoverEditor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={carryoverFields} />; }
