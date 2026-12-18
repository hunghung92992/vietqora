import { StructuredProtocolEditor, type ProtocolField } from "./StructuredProtocolEditor";
import type { EditorProps } from "./Ep15Editor";

const ep07Fields: ProtocolField[] = [
  { kind: "objects", key: "interference", label: "Cặp mẫu đánh giá gây nhiễu", minRows: 0, fields: [
    { kind: "numbers", key: "control", label: "Mẫu đối chứng" },
    { kind: "numbers", key: "test", label: "Mẫu có yếu tố nhiễu" },
    { kind: "number", key: "d_max", label: "Sai khác tối đa cho phép", initial: 1 },
  ] },
  { kind: "objects", key: "recovery", label: "Mẫu thêm chuẩn đánh giá thu hồi", minRows: 0, fields: [
    { kind: "number", key: "measured_base", label: "Nền đo được", initial: 10 },
    { kind: "number", key: "measured_spiked", label: "Mẫu thêm chuẩn đo được", initial: 20 },
    { kind: "number", key: "expected_spike", label: "Lượng thêm kỳ vọng", initial: 10 },
    { kind: "number", key: "min_pct", label: "Thu hồi tối thiểu (%)", initial: 90 },
    { kind: "number", key: "max_pct", label: "Thu hồi tối đa (%)", initial: 110 },
  ] },
];
const ep21Fields: ProtocolField[] = [
  { kind: "numbers", key: "reference", label: "Kết quả phương pháp tham chiếu" },
  { kind: "numbers", key: "candidate", label: "Kết quả phương pháp đánh giá" },
  { kind: "number", key: "tea_pct", label: "Sai số toàn phần cho phép TEa (%)", initial: 5 },
];
const ep24Fields: ProtocolField[] = [
  { kind: "numbers", key: "diseased", label: "Giá trị nhóm có bệnh" },
  { kind: "numbers", key: "non_diseased", label: "Giá trị nhóm không bệnh" },
  { kind: "boolean", key: "higher_is_positive", label: "Giá trị cao hơn là dương tính", initial: true },
  { kind: "number", key: "min_auc", label: "AUC tối thiểu chấp nhận", initial: 0.75, step: 0.01 },
];

export function Ep07Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={ep07Fields} />; }
export function Ep21Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={ep21Fields} />; }
export function Ep24Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={ep24Fields} />; }
