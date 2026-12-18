export interface ProtocolGuideEntry {
  code: string;
  shortLabel: string;
  sectionRef: string;
  samplePrepTitle: string;
  principles: string[];
  recordsToKeep: string[];
  pullSourceHint: string;
  supportsExcelPaste: boolean;
  excelFormatHint: string;
  videoTitle: string;
  videoDurationHint: string;
}

export interface PlannedProtocolStub {
  code: string;
  name_vi: string;
  standard_ref: string;
}

/**
 * Bản đồ hướng dẫn mở sẵn theo `protocol_code` để Gói 3.4B cắm thêm 14 chuẩn Nhóm B & C
 * mà không cần thay đổi cấu trúc Khung 9 Khối dọc.
 */
export const PROTOCOL_GUIDES: Record<string, ProtocolGuideEntry> = {
  EP15_A3: {
    code: "EP15_A3",
    shortLabel: "01. Độ chụm & Độ đúng",
    sectionRef: "CLSI EP15-A3 §2.2–§3.3",
    samplePrepTitle: "Chuẩn bị mẫu kiểm tra độ chụm 5×5 và ước lượng độ đúng",
    principles: [
      "Chạy tối thiểu 2 mức nồng độ đại diện (bình thường & bất thường/ngưỡng quyết định lâm sàng), 5 ngày × 5 lần lặp/ngày (25 lần đo/mức).",
      "Mẫu QC ổn định hoặc mẫu gộp bệnh phẩm không mang định danh bệnh nhân (Zero-PII); bảo quản đồng nhất giữa các ngày chạy.",
      "Không tự ý xóa điểm ngoại lai khi chưa điều tra nguyên nhân phân tích; Grubbs chỉ gắn cờ cảnh báo để xem xét hồ sơ gốc.",
    ],
    recordsToKeep: [
      "Bảng kết quả thô 5 ngày × 5 lần lặp in từ máy xét nghiệm (đính kèm S3 mục này).",
      "Tờ hướng dẫn sinh phẩm / công bố độ chụm (Repeatability & Within-Lab SD/CV%) của nhà sản xuất.",
      "Chứng chỉ giá trị đích (COA/ERM/Peer Group) tương ứng với 1 trong 6 kịch bản độ đúng A1–DE.",
    ],
    pullSourceHint: "Với EP15-A3, nhập trực tiếp hoặc dán ma trận 5×5 từ Excel/bản xuất máy phân tích.",
    supportsExcelPaste: true,
    excelFormatHint: "Mỗi dòng là 1 ngày, các lần lặp cách nhau bằng Tab hoặc dấu phẩy (VD: 5.40<Tab>5.44<Tab>5.48<Tab>5.52<Tab>5.56).",
    videoTitle: "Quy trình thực hành CLSI EP15-A3 (5 ngày × 5 lần lặp)",
    videoDurationHint: "08:30",
  },
  ISO_20914_MU: {
    code: "ISO_20914_MU",
    shortLabel: "02. Độ KĐBĐ (MU)",
    sectionRef: "ISO/TS 20914:2019 §6–§8",
    samplePrepTitle: "Tổng hợp nguồn dữ liệu ước tính Độ không đảm bảo đo Top-Down",
    principles: [
      "Kéo u_Rw từ chuỗi Nội kiểm IQC dài hạn (>= 30 điểm, lý tưởng 6 tháng qua nhiều lô thuốc thử/hiệu chuẩn) với điều kiện đã loại điểm bị exclude.",
      "Thu thập u_cal từ chứng chỉ chất chuẩn (U_cal và hệ số phủ k_cal) của nhà sản xuất hóa chất/máy phân tích.",
      "Kéo u_bias từ Ngoại kiểm EQA ở trạng thái Đánh giá/Đã khóa (tự động loại toàn bộ đợt VOID) khi độ chệch chưa hiệu chỉnh.",
    ],
    recordsToKeep: [
      "Báo cáo thống kê chuỗi IQC nguồn đã kéo (số lô QC, số điểm n, Mean, SD/CV%).",
      "Chứng chỉ hiệu chuẩn / Certificate of Analysis ghi rõ U_cal và k_cal.",
      "Báo cáo EQA nguồn (chỉ tính các đợt đã đánh giá/đã khóa) và giới hạn mục tiêu u_max.",
    ],
    pullSourceHint: "Kéo tự động u_Rw từ Nội kiểm IQC và u_bias từ Ngoại kiểm EQA (loại đợt VOID).",
    supportsExcelPaste: false,
    excelFormatHint: "ISO/TS 20914 ưu tiên kéo dữ liệu sống từ IQC & EQA hoặc nhập trực tiếp các thành phần u_Rw, u_cal, u_bias.",
    videoTitle: "Ước tính MU theo ISO/TS 20914 từ IQC dài hạn và EQA",
    videoDurationHint: "07:15",
  },
  EP06_ED2: {
    code: "EP06_ED2",
    shortLabel: "03. Tuyến tính (WLS)",
    sectionRef: "CLSI EP06-Ed2 §4–§6",
    samplePrepTitle: "Pha dãy nồng độ và đánh giá độ lệch tuyến tính WLS",
    principles: [
      "Chuẩn bị tối thiểu 5 mức nồng độ phủ đều khoảng đo công bố (AMR), mỗi mức đo lặp tối thiểu 2–3 lần trong cùng 1 đợt ổn định.",
      "Dùng mẫu chuẩn thương mại tuyến tính hoặc pha trộn tỷ lệ chính xác giữa mẫu nền nồng độ thấp và mẫu nồng độ cao.",
      "Đánh giá sai lệch tuyến tính (%DL) cùng khoảng tin cậy 90% CI so với giới hạn chấp nhận ADL.",
    ],
    recordsToKeep: [
      "Sơ đồ pha loãng / chứng chỉ bộ chuẩn tuyến tính và số lô sử dụng.",
      "Bản in kết quả lặp từng mức nồng độ từ thiết bị xét nghiệm.",
    ],
    pullSourceHint: "Dán bảng mức nồng độ (cột 1 = X, các cột sau = lần lặp Y) từ Excel vào ma trận tuyến tính.",
    supportsExcelPaste: true,
    excelFormatHint: "Mỗi dòng: X<Tab>Y1<Tab>Y2<Tab>Y3 (tối thiểu 5 mức nồng độ, mỗi mức >= 2 lần lặp).",
    videoTitle: "Thực hành đánh giá Khoảng tuyến tính CLSI EP06-Ed2",
    videoDurationHint: "06:40",
  },
  EP28_A3C: {
    code: "EP28_A3C",
    shortLabel: "04. Khoảng tham chiếu",
    sectionRef: "CLSI EP28-A3c §7–§11",
    samplePrepTitle: "Xác nhận chuyển giao (n = 20) hoặc thiết lập mới (n >= 120)",
    principles: [
      "Xác nhận chuyển giao: tuyển chọn đúng 20 mẫu người khỏe mạnh đại diện quần thể tham chiếu (Zero-PII, chỉ lưu giá trị số).",
      "Vòng 1: <= 2/20 mẫu ngoài khoảng [L, U] → Chấp nhận; 3–4 mẫu → Thu thập tiếp vòng 2 (20 mẫu mới); >= 5 mẫu → Loại bỏ.",
      "Thiết lập mới: cần tối thiểu 120 mẫu độc lập để tính phân vị phi tham số 2.5% – 97.5% và 90% CI nhị thức.",
    ],
    recordsToKeep: [
      "Tiêu chuẩn chọn/loại quần thể tham chiếu và tài liệu công bố khoảng tham chiếu gốc.",
      "Danh sách giá trị đo đã mã hóa ẩn danh (Zero-PII) và ghi nhận điểm ngoại lai Dixon-Reed.",
    ],
    pullSourceHint: "Dán cột giá trị kết quả (20 mẫu cho chế độ xác nhận hoặc >= 120 mẫu cho thiết lập mới) từ Excel.",
    supportsExcelPaste: true,
    excelFormatHint: "Dán 1 cột hoặc nhiều số cách nhau bởi xuống dòng, Tab hoặc dấu phẩy.",
    videoTitle: "Xác nhận & thiết lập Khoảng tham chiếu theo CLSI EP28-A3c",
    videoDurationHint: "07:00",
  },
  EP17_A2: {
    code: "EP17_A2",
    shortLabel: "05. LoB / LoD / LoQ",
    sectionRef: "CLSI EP17-A2 §5–§7",
    samplePrepTitle: "Kiểm chứng năng lực phát hiện giới hạn trắng, phát hiện và định lượng",
    principles: [
      "Chế độ xác nhận: chạy tối thiểu 20 phép đo mẫu trắng (blank) và 20 phép đo mẫu nồng độ thấp gần LoD công bố.",
      "Tỷ lệ mẫu trắng <= LoB công bố và mẫu thấp >= LoB phải đạt ngưỡng nhị thức tối thiểu (ví dụ >= 17/20 ở alpha = 0.05).",
      "Có thể bổ sung các mức LoQ để đánh giá Sai số toàn phần (Westgard 2SD / RMS / CV%) bảo đảm LoQ >= LoD.",
    ],
    recordsToKeep: [
      "Chứng chỉ mẫu trắng (matrix blank) và hồ sơ pha mẫu nồng độ thấp.",
      "Công bố LoB/LoD/LoQ của nhà sản xuất và dữ liệu lặp thô.",
    ],
    pullSourceHint: "Dán dãy giá trị mẫu trắng hoặc mẫu thấp từ Excel (dòng 1 = mẫu trắng, dòng 2 = mẫu thấp).",
    supportsExcelPaste: true,
    excelFormatHint: "Dòng 1: các giá trị mẫu trắng (cách nhau bằng Tab/phẩy). Dòng 2: các giá trị mẫu thấp.",
    videoTitle: "Kiểm chứng LoB, LoD và LoQ theo CLSI EP17-A2",
    videoDurationHint: "06:20",
  },
  EP12_ED3: {
    code: "EP12_ED3",
    shortLabel: "06. Định tính 2×2",
    sectionRef: "CLSI EP12-Ed3 §5–§8",
    samplePrepTitle: "Đánh giá xét nghiệm định tính nhị phân qua bảng chéo 2×2",
    principles: [
      "Phân biệt rõ đối chiếu Chuẩn lâm sàng (Sensitivity / Specificity / LR / PPV-NPV) hay Phương pháp so sánh (PPA / NPA / OPA).",
      "Ghi nhận tách biệt số mẫu nghi ngờ / vùng xám (equivocal_count) để báo cáo minh bạch, không gộp vào dương/âm.",
      "Đánh giá cả ước lượng điểm và cận dưới khoảng tin cậy 95% Wilson Score CI cùng chỉ số đồng thuận Cohen's Kappa.",
    ],
    recordsToKeep: [
      "Bảng mã hóa ẩn danh cặp kết quả phương pháp mới và phương pháp tham chiếu (Zero-PII).",
      "Hồ sơ xử lý các mẫu bất đồng hoặc mẫu vùng xám (nếu có).",
    ],
    pullSourceHint: "Nhập trực tiếp 4 ô bảng chéo (a, b, c, d) và ngưỡng chấp nhận tối thiểu.",
    supportsExcelPaste: false,
    excelFormatHint: "Nhập trực tiếp số đếm a (TP), b (FP), c (FN), d (TN) vào ma trận 2×2.",
    videoTitle: "Đánh giá xét nghiệm định tính & khoảng tin cậy Wilson (EP12-Ed3)",
    videoDurationHint: "05:50",
  },
  EP09C: {
    code: "EP09C",
    shortLabel: "07. So sánh PP",
    sectionRef: "CLSI EP09c Ed3 §4–§7",
    samplePrepTitle: "So sánh phương pháp / thiết bị bằng Passing-Bablok, Deming & Bland-Altman",
    principles: [
      "Khuyến nghị tối thiểu 40 cặp mẫu đại diện toàn dải đo lâm sàng (tối thiểu kỹ thuật >= 3 cặp để chạy kiểm tra sơ bộ).",
      "Chạy song song trên phương pháp tham chiếu (X) và phương pháp đánh giá (Y) trong cùng điều kiện thời gian để tránh sai lệch ổn định mẫu.",
      "Đánh giá độ chệch Bias tại các ngưỡng quyết định y khoa (MDL / X_c) so với giới hạn Bias cho phép.",
    ],
    recordsToKeep: [
      "Bảng cặp kết quả (X, Y) đã ẩn danh hoàn toàn (Zero-PII) từ hai thiết bị/phương pháp.",
      "Biên bản đối chiếu ngưỡng quyết định y khoa (MDL) và tiêu chuẩn TEa/Bias áp dụng.",
    ],
    pullSourceHint: "Dán trực tiếp 2 cột X (tham chiếu) và Y (phương pháp mới) từ Excel.",
    supportsExcelPaste: true,
    excelFormatHint: "Mỗi dòng 2 cột: X<Tab>Y (VD: 10.0<Tab>10.2).",
    videoTitle: "Phân tích Passing-Bablok & Bland-Altman theo CLSI EP09c",
    videoDurationHint: "09:10",
  },
  EP26_ED2: {
    code: "EP26_ED2",
    shortLabel: "08. So sánh Lô HC",
    sectionRef: "CLSI EP26-Ed2 §5–§8",
    samplePrepTitle: "Nghiệm thu thay đổi lô thuốc thử và giám sát độ trôi tích lũy đa lô",
    principles: [
      "Chạy song song tối thiểu 3–6 mẫu bệnh phẩm ẩn danh (Zero-PII) trên Lô hiện tại (X) và Lô mới cần nghiệm thu (Y).",
      "So sánh chênh lệch trung bình với Giới hạn bác bỏ (RL) và tỷ lệ mẫu nằm trong Sai khác tới hạn (CD).",
      "Cộng dồn độ trôi tích lũy qua các lần đổi lô trước (prior_lot_drifts) để phát hiện sớm hiện tượng trôi hệ thống.",
    ],
    recordsToKeep: [
      "COA của lô thuốc thử mới và thông tin lô thuốc thử đối chiếu hiện hành.",
      "Kết quả đo song song và liên kết trực tiếp Lô Kho FEFO (tự động mở khóa Đã nghiệm thu hoặc Đang cách ly khi chốt).",
    ],
    pullSourceHint: "Dán trực tiếp 2 cột Lô cũ (X) và Lô mới (Y) từ Excel.",
    supportsExcelPaste: true,
    excelFormatHint: "Mỗi dòng 2 cột: Lô_cũ<Tab>Lô_mới (VD: 98.0<Tab>99.5).",
    videoTitle: "Nghiệm thu lô hóa chất & theo dõi độ trôi tích lũy (EP26-Ed2)",
    videoDurationHint: "06:45",
  },
};

export const PLANNED_EXTENDED_B: PlannedProtocolStub[] = [
  { code: "EP05_A3", name_vi: "09. Độ chụm thiết lập 20×2×2", standard_ref: "CLSI EP05-A3" },
  { code: "EP07_EP37", name_vi: "10. Yếu tố nhiễu HIL & Recovery", standard_ref: "CLSI EP07 / EP37" },
  { code: "EP10_A3", name_vi: "11. Đánh giá sơ bộ đa tham số", standard_ref: "CLSI EP10-A3" },
  { code: "CARRYOVER", name_vi: "12. Nhiễm chéo Carry-over", standard_ref: "Broughton / IUPAC" },
  { code: "EP21_ED2", name_vi: "13. Sai số phân tích toàn phần TAE", standard_ref: "CLSI EP21-Ed2" },
  { code: "EP24_A2", name_vi: "14. Đường cong ROC & Cut-off", standard_ref: "CLSI EP24-A2" },
  { code: "EP34_ED1", name_vi: "15. Khoảng đo pha loãng mở rộng", standard_ref: "CLSI EP34" },
  { code: "EP35_EP25", name_vi: "16. Tương đương ống mẫu & Ổn định", standard_ref: "CLSI EP35 / EP25" },
];

export const PLANNED_REAGENT_C: PlannedProtocolStub[] = [
  { code: "EP26_A_LOT", name_vi: "17. Nghiệm thu lô HC định lượng", standard_ref: "CLSI EP26-A / 2429" },
  { code: "EP12_RAPID", name_vi: "18. Test nhanh / Que thử IVD", standard_ref: "CLSI EP12 / 2429" },
  { code: "EP25_OPEN", name_vi: "19. Ổn định hóa chất mở nắp", standard_ref: "CLSI EP25-A" },
  { code: "ISO_11133", name_vi: "20. Môi trường nuôi cấy Vi sinh", standard_ref: "ISO 11133 / M22" },
  { code: "CLSI_M100", name_vi: "21. Đĩa kháng sinh & AST", standard_ref: "CLSI M100" },
  { code: "CLSI_MM03", name_vi: "22. Sinh phẩm Sinh học phân tử PCR", standard_ref: "CLSI MM03 / EP17" },
];

export function getProtocolGuide(code: string): ProtocolGuideEntry {
  const upper = code.trim().toUpperCase();
  return (
    PROTOCOL_GUIDES[upper] ?? {
      code: upper,
      shortLabel: upper,
      sectionRef: "CLSI / ISO",
      samplePrepTitle: `Hướng dẫn chuẩn bị mẫu cho ${upper}`,
      principles: [
        "Thực hiện theo SOP xác nhận phương pháp hiện hành của phòng xét nghiệm và đảm bảo Zero-PII.",
      ],
      recordsToKeep: ["Lưu đầy đủ bảng dữ liệu gốc và chứng chỉ vật liệu kiểm chứng."],
      pullSourceHint: "Nhập dữ liệu trực tiếp theo mẫu cấu hình của chuẩn.",
      supportsExcelPaste: false,
      excelFormatHint: "Nhập từng dòng số liệu phù hợp với chuẩn đã chọn.",
      videoTitle: `Video hướng dẫn chuẩn ${upper}`,
      videoDurationHint: "05:00",
    }
  );
}
