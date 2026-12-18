import { StructuredProtocolEditor, type ProtocolField } from "./StructuredProtocolEditor";
import type { EditorProps } from "./Ep15Editor";

const mediaFields: ProtocolField[] = [
  { kind: "number", key: "sterility_colonies", label: "Số khuẩn lạc kiểm tra vô khuẩn", initial: 0, step: 1, integer: true, min: 0 },
  { kind: "objects", key: "productivity_tests", label: "Kiểm tra năng suất / chọn lọc", fields: [
    { kind: "boolean", key: "selective", label: "Môi trường chọn lọc", initial: true },
    { kind: "number", key: "n_s", label: "Số khuẩn lạc môi trường thử (Nₛ)", initial: 80, step: 1 },
    { kind: "number", key: "n_0", label: "Số khuẩn lạc môi trường đối chứng (N₀)", initial: 100, step: 1 },
    { kind: "number", key: "d_0", label: "Đường kính đối chứng (D₀)", initial: 4 },
    { kind: "number", key: "d_s", label: "Đường kính thử (Dₛ)", initial: 1 },
    { kind: "optionalNumber", key: "min_pr", label: "Ngưỡng PR tối thiểu (tùy chọn)", initial: 0.5 },
    { kind: "boolean", key: "specificity_passed", label: "Đạt kiểm tra đặc hiệu", initial: true },
  ] },
];
const m100Fields: ProtocolField[] = [
  { kind: "select", key: "mode", label: "Phương pháp", initial: "DISK_DIFFUSION", options: [
    { value: "DISK_DIFFUSION", label: "Khuếch tán đĩa" },
    { value: "MIC", label: "Nồng độ ức chế tối thiểu (MIC)" },
  ] },
  { kind: "numbers", key: "observed_values", label: "Giá trị QC ATCC quan sát được" },
  { kind: "number", key: "qc_min", label: "Cận dưới dải QC", initial: 27 },
  { kind: "number", key: "qc_max", label: "Cận trên dải QC", initial: 32 },
];
const pcrFields: ProtocolField[] = [
  { kind: "number", key: "ntc_positive_count", label: "Số NTC dương tính", initial: 0, step: 1, integer: true, min: 0 },
  { kind: "objects", key: "standard_curve", label: "Mức đường chuẩn PCR", fields: [
    { kind: "number", key: "log10_copies", label: "log₁₀ số bản sao", initial: 1 },
    { kind: "numbers", key: "ct_values", label: "Giá trị Ct lặp lại" },
  ] },
  { kind: "numbers", key: "ct_replicates", label: "Ct mẫu lặp lại" },
  { kind: "number", key: "lod_hits", label: "Số lần phát hiện tại LoD", initial: 0, step: 1, integer: true, min: 0 },
  { kind: "number", key: "lod_total", label: "Tổng số lần thử tại LoD", initial: 0, step: 1, integer: true, min: 0 },
  { kind: "optionalNumber", key: "max_sd_ct", label: "SD Ct tối đa (tùy chọn)", initial: 0.2 },
  { kind: "optionalNumber", key: "max_cv_ct_pct", label: "CV Ct tối đa (%) (tùy chọn)", initial: 1 },
];

export function Iso11133Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={mediaFields} />; }
export function M100Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={m100Fields} />; }
export function Mm03Editor(props: EditorProps) { return <StructuredProtocolEditor {...props} fields={pcrFields} />; }
