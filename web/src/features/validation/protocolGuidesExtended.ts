import type { ProtocolGuideEntry } from "./protocolGuides";

const guide = (
  code: string, shortLabel: string, sectionRef: string, samplePrepTitle: string,
  principles: string[], recordsToKeep: string[], pullSourceHint: string,
): ProtocolGuideEntry => ({
  code, shortLabel, sectionRef, samplePrepTitle, principles, recordsToKeep, pullSourceHint,
  supportsExcelPaste: false,
  excelFormatHint: "Nhập dữ liệu qua các trường có cấu trúc, theo đúng đơn vị và trình tự mẫu đã chọn.",
  videoTitle: `Thực hành ${shortLabel} theo hướng dẫn CLSI/ISO`,
  videoDurationHint: "06:00",
});

export const EXTENDED_PROTOCOL_GUIDES: Record<string, ProtocolGuideEntry> = {
  EP05_A3: guide("EP05_A3", "09. Độ chụm mở rộng", "CLSI EP05-A3 §5–§7", "Thiết kế nghiên cứu 5 ngày × 2 lượt × 2 lần lặp", [
    "Chọn ít nhất hai mức vật liệu QC ổn định, đại diện khoảng đo và ngưỡng quyết định y khoa.",
    "Mỗi ngày chạy hai lượt độc lập, mỗi lượt đo lặp hai lần. Giữ điều kiện vận hành và thứ tự xử lý nhất quán.",
    "Không loại điểm ngoại lai chỉ dựa trên thống kê. Đối chiếu nhật ký thiết bị, lô thuốc thử và thao tác trước khi kết luận.",
  ], ["Dữ liệu thô theo ngày, lượt, lần lặp và mã QC ẩn danh.", "Lô vật liệu QC, điều kiện bảo quản và hồ sơ hiệu chuẩn thiết bị.", "Giới hạn công bố độ lặp lại và độ chụm trong phòng xét nghiệm."], "Nhập các kết quả theo từng ngày, lượt và lần lặp."),
  EP07_EP37: guide("EP07_EP37", "10. Gây nhiễu HIL & thu hồi", "CLSI EP07-Ed3 §5–§7; EP37 §4–§6", "Chuẩn bị mẫu đối chứng, mẫu gây nhiễu và mẫu thêm chuẩn", [
    "Ghép cặp mẫu nền với mẫu có yếu tố tan máu, vàng da hoặc đục mỡ ở các mức phù hợp.",
    "Giữ nền mẫu tương đồng, kiểm soát thể tích thêm và trộn đồng nhất trước phân tích.",
    "Tính thu hồi từ mẫu nền, mẫu thêm chuẩn và lượng chuẩn kỳ vọng; lưu giới hạn chấp nhận đã phê duyệt.",
  ], ["Sơ đồ pha, nồng độ chất gây nhiễu và vật liệu thêm chuẩn.", "Kết quả ghép cặp, lô thuốc thử, máy và thời điểm chạy."], "Nhập các cặp đối chứng–thử và mức thu hồi theo cấu trúc từng mục."),
  EP10_A3: guide("EP10_A3", "11. Đánh giá sơ bộ phương pháp", "CLSI EP10-A3 §5–§8", "Thu thập chuỗi kết quả trong nghiên cứu sơ bộ đa yếu tố", [
    "Chạy các mức thấp, trung bình, cao theo trình tự đã định và ghi đủ mười vị trí đo mỗi ngày.",
    "Duy trì thiết kế tối thiểu năm ngày, ghi nhận lô thuốc thử, hiệu chuẩn và điều kiện môi trường.",
    "Đối chiếu sai lệch, độ chụm, phi tuyến, nhiễm chéo và trôi theo ngày với giới hạn chất lượng áp dụng.",
  ], ["Bản in kết quả theo ngày và vị trí chạy.", "Lịch hiệu chuẩn, thay lô và sự kiện bảo trì trong thời gian nghiên cứu."], "Nhập mỗi ngày thành một hàng gồm mười kết quả theo đúng thứ tự chạy."),
  CARRYOVER: guide("CARRYOVER", "12. Nhiễm chéo Carry-over", "Broughton; IUPAC §3–§5", "Chạy chuỗi mẫu nồng độ cao và thấp theo trình tự H1–H3, L1–L3", [
    "Chọn mẫu nồng độ cao và thấp có chênh lệch đủ lớn, ổn định trong toàn bộ chuỗi chạy.",
    "Giữ nguyên trình tự H1, H2, H3, L1, L2, L3; tránh rửa hoặc can thiệp ngoài quy trình thường quy.",
    "So sánh tỷ lệ carry-over và sai khác tuyệt đối với giới hạn đã xác lập cho xét nghiệm.",
  ], ["Giá trị từng vị trí H/L, thứ tự chạy và mã vật liệu ẩn danh.", "Bản in thiết bị và quy trình rửa kim/máng mẫu liên quan."], "Mỗi hàng tương ứng một chu kỳ sáu vị trí H1–H3 và L1–L3."),
  EP21_ED2: guide("EP21_ED2", "13. Sai số phân tích toàn phần", "CLSI EP21-Ed2 §4–§7", "So sánh mẫu bệnh phẩm ẩn danh với phương pháp tham chiếu", [
    "Thu thập tối thiểu 40 cặp kết quả trải đều dải nồng độ thường gặp.",
    "Đo hai phương pháp trong khoảng thời gian đủ ngắn để hạn chế biến đổi mẫu và ghi rõ mẫu số không bằng không.",
    "Tính sai khác tương đối theo giá trị tham chiếu và đối chiếu khoảng tin cậy với TEa đã phê duyệt.",
  ], ["Bảng cặp số liệu tham chiếu–đánh giá đã loại định danh cá nhân.", "Nguồn và phiên bản giới hạn TEa, mã thiết bị và thời điểm đo."], "Nhập hai danh sách ghép cặp có cùng số phần tử."),
  EP24_A2: guide("EP24_A2", "14. Đường cong ROC", "CLSI EP24-A2 §4–§6", "Phân nhóm kết quả theo tình trạng bệnh tham chiếu", [
    "Xác định tiêu chuẩn tham chiếu độc lập và tiêu chí phân nhóm bệnh/không bệnh trước phân tích.",
    "Dùng kết quả liên tục, giữ đủ phổ bệnh và nhóm đối chứng, loại thông tin định danh khỏi tập dữ liệu.",
    "Đọc AUC cùng khoảng tin cậy 95%, độ nhạy, độ đặc hiệu và điểm Youden tối ưu; xác nhận ngưỡng theo bối cảnh lâm sàng.",
  ], ["Định nghĩa tiêu chuẩn tham chiếu và quy tắc tuyển chọn mẫu.", "Danh sách kết quả số theo hai nhóm, không chứa PII."], "Nhập giá trị hai nhóm độc lập và hướng xác định kết quả dương tính."),
  EP34_DILUTION: guide("EP34_DILUTION", "15. Pha loãng mở rộng", "CLSI EP34 §4–§6", "Pha các mức bằng hệ số đã định và đo lặp sau pha", [
    "Chọn mẫu nồng độ cao ổn định và chất pha loãng tương thích với nền xét nghiệm.",
    "Ghi hệ số pha loãng, nồng độ kỳ vọng sau hiệu chỉnh và ít nhất hai kết quả lặp mỗi mức.",
    "Đánh giá %Recovery, bias và hệ số pha loãng tối đa liên tục còn đạt tiêu chuẩn.",
  ], ["Công thức pha, thể tích, mã chất pha loãng và thiết bị sử dụng.", "Kết quả lặp từng mức và giới hạn bias áp dụng."], "Thêm từng mức pha loãng, số đo lặp và nồng độ kỳ vọng."),
  EP35_EP25_SAMPLE: guide("EP35_EP25_SAMPLE", "16. Ống mẫu & ổn định mẫu", "CLSI EP35 §5–§7; EP25-A §6–§8", "So sánh loại ống hoặc khảo sát ổn định theo thời gian", [
    "Chọn một chế độ: tương đương ống mẫu ghép cặp hoặc ổn định mẫu theo các mốc thời gian.",
    "Bảo quản mẫu đúng nhiệt độ, ghi thời gian thực và phân bố phép đo lặp tại tối thiểu ba mốc ổn định.",
    "Đối chiếu sai khác với bias cho phép hoặc độ trôi với thời gian mục tiêu.",
  ], ["Mã loại ống, chất phụ gia, điều kiện ly tâm và thời gian xử lý.", "Nhiệt độ bảo quản, mốc giờ, kết quả đo lặp và tiêu chí ổn định."], "Chọn chế độ phù hợp, sau đó nhập cặp mẫu hoặc mốc thời gian."),
  REAGENT_EP26_LOT: guide("REAGENT_EP26_LOT", "17. Nghiệm thu lô hóa chất", "CLSI EP26-A §5–§8; QĐ 2429-BYT", "So sánh song song lô hiện tại và lô mới", [
    "Chọn ít nhất ba mẫu QC hoặc mẫu gộp ẩn danh đại diện các mức nồng độ quyết định.",
    "Đo cặp trên hai lô trong cùng điều kiện, cùng thiết bị và khoảng thời gian ngắn.",
    "Đặt RL không lớn hơn CD và rà soát kết quả từng mức trước khi nghiệm thu.",
  ], ["COA lô mới, ngày mở nắp và điều kiện vận chuyển/bảo quản.", "Kết quả ghép cặp lô, RL/CD và hồ sơ xử lý chênh lệch."], "Thêm từng mức lô, nhập hai danh sách ghép cặp và giới hạn CD/RL."),
  REAGENT_EP12_RAPID: guide("REAGENT_EP12_RAPID", "18. Nghiệm thu test nhanh", "CLSI EP12-Ed3 §5–§8; QĐ 2429-BYT", "Lập bảng 2×2 so với phương pháp tham chiếu", [
    "Chọn mẫu dương và âm đã xác định bằng phương pháp tham chiếu độc lập.",
    "Ghi riêng TP, FP, FN, TN và số kết quả invalid, không gộp mẫu không hợp lệ vào ô chéo.",
    "Đánh giá PPA/NPA/OPA kèm Wilson 95% CI, Kappa và tỷ lệ invalid theo ngưỡng nghiệm thu.",
  ], ["Bảng đối chiếu ẩn danh, tiêu chuẩn tham chiếu và tiêu chí tuyển mẫu.", "Số lô test, người đọc đã mã hóa, thời gian đọc và kết quả invalid."], "Nhập bốn ô bảng 2×2 cùng số kết quả invalid và ngưỡng chấp nhận."),
  REAGENT_EP25_STABILITY: guide("REAGENT_EP25_STABILITY", "19. Ổn định hóa chất mở nắp", "CLSI EP25-A §6–§9", "Theo dõi các mốc ngày sau mở nắp", [
    "Phân bổ phép đo trên ít nhất bốn mốc ngày, bao gồm thời điểm ban đầu và cuối hạn công bố.",
    "Giữ điều kiện bảo quản đúng nhãn, ghi thời gian mở nắp và đo lặp ở từng mốc.",
    "Ước lượng thời gian ổn định từ hồi quy toàn bộ số đo và giới hạn trôi đã xác định trước.",
  ], ["Ngày mở nắp, nhiệt độ bảo quản và số lô hóa chất.", "Dữ liệu đo lặp theo mốc, giới hạn trôi và số ngày công bố."], "Thêm mốc ngày và kết quả lặp, tối thiểu bốn mốc."),
  REAGENT_ISO11133_MEDIA: guide("REAGENT_ISO11133_MEDIA", "20. Môi trường vi sinh", "ISO 11133 §5–§7; CLSI M22", "Kiểm tra vô khuẩn, năng suất, chọn lọc và đặc hiệu", [
    "Dùng chủng kiểm soát phù hợp, truy xuất nguồn gốc và kiểm soát số lần cấy chuyền.",
    "Định lượng trên môi trường thử và đối chứng, ghi rõ môi trường chọn lọc và ngưỡng PR đã áp dụng.",
    "Đánh giá riêng vô khuẩn, năng suất, chọn lọc và đặc hiệu, không thay thế một tiêu chí bằng tiêu chí khác.",
  ], ["Chủng ATCC/chuẩn, chứng nhận, số lần cấy chuyền và điều kiện ủ.", "Số khuẩn lạc, đường kính vùng ức chế và hồ sơ đặc hiệu."], "Nhập số khuẩn lạc vô khuẩn và từng phép thử năng suất/chọn lọc."),
  REAGENT_M100_AST: guide("REAGENT_M100_AST", "21. Đĩa kháng sinh & AST", "CLSI M100 §1–§2; CLSI M02/M07", "Đo chủng QC ATCC theo phương pháp AST đã chọn", [
    "Chọn đúng chủng ATCC, môi trường, mật độ huyền dịch và điều kiện ủ theo phương pháp.",
    "Chọn khuếch tán đĩa hoặc MIC, nhập dải QC phiên bản CLSI tương ứng với thuốc và chủng.",
    "Xem số phép đo ngoài dải theo cỡ mẫu và điều tra sai lệch trước khi sử dụng kết quả lâm sàng.",
  ], ["Chủng QC, số lô môi trường/đĩa/kháng sinh và ngày hiệu lực CLSI M100.", "Đường kính vòng vô khuẩn hoặc MIC từng lần đo, dải QC và điều kiện ủ."], "Chọn phương pháp AST rồi nhập từng giá trị QC ATCC và giới hạn."),
  REAGENT_MM03_PCR: guide("REAGENT_MM03_PCR", "22. Sinh phẩm PCR", "CLSI MM03 §5–§8; EP17-A2 §6–§7", "Thiết lập đường chuẩn, độ lặp Ct, NTC và LoD", [
    "Dùng dãy chuẩn có ít nhất bốn mức log₁₀ bản sao, có phép đo lặp và kiểm soát không khuôn.",
    "Chuẩn bị mẫu LoD độc lập, ghi số phát hiện trên tổng số lần thử và tránh nhiễm chéo amplicon.",
    "Đánh giá hiệu suất, R², LoD hit rate, NTC và độ lặp Ct cùng tiêu chí đã định trước.",
  ], ["COA sinh phẩm, trình tự chuẩn, lô chiết tách và cấu hình chu trình PCR.", "Ct theo từng mức chuẩn, NTC, mẫu lặp và số liệu LoD đã ẩn danh."], "Thêm mức đường chuẩn và Ct lặp, sau đó nhập NTC, LoD và giới hạn lặp."),
};
