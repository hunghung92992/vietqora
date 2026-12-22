export interface ChapterMeta {
  no: number;
  code: string;
  roman: string;
  title: string;
  shortTitle: string;
  hint: string;
}

export const ISO2429_CHAPTERS: readonly ChapterMeta[] = [
  { no: 1, code: "CH01", roman: "I", title: "Tổ chức và Quản lý Phòng Xét nghiệm", shortTitle: "Tổ chức & Quản lý", hint: "Sơ đồ tổ chức, JD đa năm và mục tiêu chất lượng hằng năm." },
  { no: 2, code: "CH02", roman: "II", title: "Quản lý Tài liệu và Hồ sơ", shortTitle: "Tài liệu & Hồ sơ", hint: "Danh mục SOP đang hiệu lực, rà soát năm và lưu giữ hồ sơ." },
  { no: 3, code: "CH03", roman: "III", title: "Quản lý Nhân sự", shortTitle: "Nhân sự", hint: "Ma trận nhân sự 12 mục hồ sơ (8 đa năm + 4 định kỳ hằng năm)." },
  { no: 4, code: "CH04", roman: "IV", title: "Cung cấp Dịch vụ và Quản lý Khách hàng", shortTitle: "Dịch vụ & Khách hàng", hint: "Khảo sát hài lòng không PII và danh mục Lab chuyển gửi mẫu." },
  { no: 5, code: "CH05", roman: "V", title: "Quản lý Trang thiết bị", shortTitle: "Trang thiết bị", hint: "Hồ sơ gốc thiết bị, lịch hiệu chuẩn và bảo trì MOD-014." },
  { no: 6, code: "CH06", roman: "VI", title: "Đánh giá Nội bộ", shortTitle: "Đánh giá Nội bộ", hint: "Đợt tự đánh giá 169 tiêu chí và liên kết SKPH / CAPA." },
  { no: 7, code: "CH07", roman: "VII", title: "Mua sắm, Vật tư, Hóa chất & Sinh phẩm", shortTitle: "Mua sắm & Hóa chất", hint: "Giấy phép lưu hành, CO/CQ hóa chất (ẩn giá tiền ở Inspector View)." },
  { no: 8, code: "CH08", roman: "VIII", title: "Quản lý Quá trình Xét nghiệm", shortTitle: "Quá trình XN", hint: "Nội kiểm IQC, Ngoại kiểm EQA, XNGTSD, từ chối mẫu & giá trị nguy kịch." },
  { no: 9, code: "CH09", roman: "IX", title: "Quản lý Thông tin", shortTitle: "Quản lý Thông tin", hint: "Kiểm tra truyền dữ liệu máy XN ↔ LIS ↔ HIS và bảo mật thông tin." },
  { no: 10, code: "CH10", roman: "X", title: "Sự không phù hợp, Khắc phục & Phòng ngừa", shortTitle: "SKPH & Rủi ro", hint: "Sổ rủi ro P×S, chỉ số QI tùy chỉnh và dự án cải tiến PDCA." },
  { no: 11, code: "CH11", roman: "XI", title: "Cải tiến Liên tục", shortTitle: "Cải tiến Liên tục", hint: "Báo cáo BI 6 trụ cột và Gói Xem xét của Lãnh đạo." },
  { no: 12, code: "CH12", roman: "XII", title: "Cơ sở Vật chất và An toàn", shortTitle: "CSVC & An toàn", hint: "Sổ nhiệt độ – độ ẩm hằng ngày, thiết bị an toàn và phiếu MSDS." },
];

export const PERSONNEL_DOSSIER_KINDS: readonly { kind: string; label: string; scope: "MULTI_YEAR" | "ANNUAL" }[] = [
  { kind: "DEGREE", label: "Bằng cấp", scope: "MULTI_YEAR" },
  { kind: "LICENSE", label: "CCHN", scope: "MULTI_YEAR" },
  { kind: "APPOINTMENT", label: "Bổ nhiệm", scope: "MULTI_YEAR" },
  { kind: "JOB_DESCRIPTION", label: "Mô tả CV", scope: "MULTI_YEAR" },
  { kind: "PROBATION_ORIENTATION", label: "Đào tạo mới", scope: "MULTI_YEAR" },
  { kind: "SIGN_AUTHORIZATION", label: "Ủy quyền ký", scope: "MULTI_YEAR" },
  { kind: "SIGNATURE_SPECIMEN", label: "Mẫu chữ ký", scope: "MULTI_YEAR" },
  { kind: "FOUNDATION_TRAINING", label: "Đào tạo ATSH", scope: "MULTI_YEAR" },
  { kind: "HEALTH_CHECK", label: "Khám SK năm", scope: "ANNUAL" },
  { kind: "COMPETENCE_ASSESSMENT", label: "Đánh giá NL", scope: "ANNUAL" },
  { kind: "CME", label: "CME năm", scope: "ANNUAL" },
  { kind: "VACCINATION_EXPOSURE", label: "Tiêm phòng", scope: "ANNUAL" },
];

export const QUALITY_LEVEL_LABELS: Record<string, string> = {
  ChuaXepMuc: "Chưa xếp mức",
  CHUA_XEP_MUC: "Chưa xếp mức",
  Muc1: "Mức 1",
  MUC_1: "Mức 1",
  Muc2: "Mức 2",
  MUC_2: "Mức 2",
  Muc3: "Mức 3",
  MUC_3: "Mức 3",
  Muc4: "Mức 4",
  MUC_4: "Mức 4",
  Muc5: "Mức 5",
  MUC_5: "Mức 5",
};

export const CRITERION_STATUS_LABELS: Record<string, string> = {
  D: "Đạt (Đ)",
  MP: "Một phần (MP)",
  K: "Không đạt (K)",
  KAD: "Không áp dụng (KAD)",
};

export const EVIDENCE_STATUS_LABELS: Record<string, string> = {
  ACTIVE: "Đang hiệu lực",
  SUPERSEDED: "Đã thay thế",
  ARCHIVED: "Đã lưu trữ",
  MISSING: "Còn thiếu",
};

export const FISCAL_YEAR_OPTIONS = [2024, 2025, 2026, 2027, 2028, 2029, 2030] as const;

export function formatQualityLevel(raw: string | null | undefined): string {
  if (!raw) return "Chưa xếp mức";
  return QUALITY_LEVEL_LABELS[raw] ?? raw;
}

export function formatPct(value: number | null | undefined): string {
  if (typeof value !== "number" || !Number.isFinite(value)) return "0.0%";
  return `${value.toFixed(1)}%`;
}

export function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}
