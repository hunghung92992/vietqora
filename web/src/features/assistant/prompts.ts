import type { RoleCode } from "@/lib/types";

export interface PromptSuggestion {
  label: string;
  prompt: string;
}

type RolePromptBuckets = {
  admin: PromptSuggestion[];
  staff: PromptSuggestion[];
  viewer: PromptSuggestion[];
};

const ROUTE_PROMPTS: Record<string, RolePromptBuckets> = {
  "/iqc": {
    admin: [
      { label: "Máy đang khóa cứng hôm nay?", prompt: "Kiểm tra các máy đang bị Hard-Lock và cảnh báo nội kiểm hôm nay." },
      { label: "Giải thích lỗi Westgard 1-3s", prompt: "Giải thích quy tắc Westgard 1-3s và hướng xử lý chuẩn khi vi phạm." },
      { label: "Cách mở khóa Hard-Lock", prompt: "Hướng dẫn quy trình xác minh và mở khóa Hard-Lock trên phân hệ Nội kiểm." },
    ],
    staff: [
      { label: "Cảnh báo nội kiểm hôm nay", prompt: "Hôm nay có máy nào bị khóa cứng hoặc cảnh báo nội kiểm cần chú ý không?" },
      { label: "Giải thích lỗi Westgard 1-3s", prompt: "Giải thích quy tắc Westgard 1-3s và các bước kỹ thuật viên cần làm khi gặp lỗi." },
      { label: "Cách nhập kết quả nội kiểm", prompt: "Hướng dẫn nhanh cách nhập kết quả nội kiểm định lượng trong ca trực." },
    ],
    viewer: [
      { label: "Tình trạng nội kiểm hôm nay", prompt: "Tóm tắt các cảnh báo nội kiểm và máy đang tạm dừng hôm nay." },
      { label: "Giải thích biểu đồ Levey-Jennings", prompt: "Giải thích ý nghĩa các đường SD và quy tắc Westgard trên biểu đồ Levey-Jennings." },
      { label: "Cách xem lịch sử nội kiểm", prompt: "Hướng dẫn cách tra cứu lịch sử nội kiểm ở chế độ chỉ xem." },
    ],
  },
  "/eqa": {
    admin: [
      { label: "Đợt ngoại kiểm sắp đến hạn", prompt: "Tổng hợp các đợt ngoại kiểm sắp hết hạn nộp kết quả hoặc có chỉ tiêu cảnh báo." },
      { label: "Giải thích Z-score và SDI", prompt: "Giải thích cách đánh giá Z-score, SDI và %Bias theo ISO 13528." },
      { label: "Quy trình khóa đợt EQA", prompt: "Hướng dẫn quy trình xem xét kết quả và khóa đợt ngoại kiểm." },
    ],
    staff: [
      { label: "Đợt ngoại kiểm sắp đến hạn", prompt: "Kiểm tra các đợt ngoại kiểm sắp đến hạn nộp kết quả." },
      { label: "Giải thích Z-score và SDI", prompt: "Giải thích ý nghĩa Z-score và SDI khi đọc báo cáo ngoại kiểm." },
      { label: "Cách nhập kết quả EQA", prompt: "Hướng dẫn các bước nhập kết quả mẫu ngoại kiểm cho kỹ thuật viên." },
    ],
    viewer: [
      { label: "Tổng quan ngoại kiểm hiện tại", prompt: "Tóm tắt tình trạng các đợt ngoại kiểm đang mở và kết quả cần lưu ý." },
      { label: "Giải thích Z-score theo ISO 13528", prompt: "Giải thích ngắn gọn thang đánh giá Z-score và SDI theo ISO 13528." },
      { label: "Cách tra cứu kết quả EQA", prompt: "Hướng dẫn cách xem thống kê và biểu đồ ngoại kiểm ở chế độ chỉ xem." },
    ],
  },
  "/equipment-inventory": {
    admin: [
      { label: "Lô cận HSD & tồn tối thiểu", prompt: "Liệt kê các lô hóa chất sắp hết hạn sử dụng hoặc dưới mức tồn tối thiểu." },
      { label: "Máy hỏng hoặc sắp hiệu chuẩn", prompt: "Kiểm tra các thiết bị đang bảo trì, hỏng hoặc sắp đến hạn hiệu chuẩn." },
      { label: "Nguyên tắc xuất kho FEFO", prompt: "Giải thích nguyên tắc FEFO và cách kiểm soát lô hóa chất chờ kiểm nhập." },
    ],
    staff: [
      { label: "Hóa chất cận HSD trong ca", prompt: "Kiểm tra các lô hóa chất sắp hết hạn hoặc sắp hết tồn kho." },
      { label: "Tình trạng máy & lịch hiệu chuẩn", prompt: "Có thiết bị nào đang hỏng hoặc sắp đến hạn hiệu chuẩn không?" },
      { label: "Cách ghi nhật ký sử dụng máy", prompt: "Hướng dẫn cách ghi nhận nhật ký vận hành thiết bị hằng ngày." },
    ],
    viewer: [
      { label: "Cảnh báo hạn sử dụng hóa chất", prompt: "Tóm tắt các lô hóa chất sắp hết hạn hoặc dưới mức tồn tối thiểu." },
      { label: "Tình trạng thiết bị hiện tại", prompt: "Tóm tắt tình trạng hoạt động và lịch hiệu chuẩn của các thiết bị." },
      { label: "Nguyên tắc FEFO là gì?", prompt: "Giải thích ngắn gọn nguyên tắc quản lý kho FEFO trong phòng xét nghiệm." },
    ],
  },
  "/capa": {
    admin: [
      { label: "Phiếu SKPH đang mở & quá hạn", prompt: "Liệt kê các phiếu sự cố không phù hợp (CAPA) đang mở hoặc có hành động quá hạn." },
      { label: "Phân tích nguyên nhân 5-Why / 5M", prompt: "Hướng dẫn áp dụng phương pháp 5-Why và 5M khi điều tra nguyên nhân gốc CAPA." },
      { label: "Quy trình đóng phiếu CAPA", prompt: "Hướng dẫn các bước đánh giá hiệu quả và đóng phiếu CAPA." },
    ],
    staff: [
      { label: "Phiếu sự cố đang mở", prompt: "Kiểm tra các phiếu sự cố không phù hợp đang mở cần theo dõi." },
      { label: "Cách báo cáo nhanh sự cố", prompt: "Hướng dẫn cách lập báo cáo nhanh sự cố không phù hợp khi phát hiện lỗi." },
      { label: "Giải thích phương pháp 5-Why", prompt: "Giải thích cách dùng 5-Why để tìm nguyên nhân gốc sự cố xét nghiệm." },
    ],
    viewer: [
      { label: "Tóm tắt phiếu sự cố đang mở", prompt: "Tóm tắt các phiếu sự cố không phù hợp hiện đang mở." },
      { label: "CAPA khác gì khắc phục tức thời?", prompt: "Phân biệt hành động khắc phục tức thời, hành động khắc phục và phòng ngừa." },
      { label: "Cách xem tiến độ xử lý sự cố", prompt: "Hướng dẫn cách tra cứu chi tiết và tiến độ phiếu sự cố ở chế độ chỉ xem." },
    ],
  },
  "/catalogs": {
    admin: [
      { label: "Cách cấu hình lô QC & giới hạn", prompt: "Hướng dẫn cách tạo lô QC mới và thiết lập Mean/SD mục tiêu." },
      { label: "Chuỗi xét nghiệm liên kết IQC", prompt: "Giải thích cách cấu hình chuỗi xét nghiệm nội kiểm và chính sách khóa cứng." },
      { label: "Tổng hợp ca trực hôm nay", prompt: "Tóm tắt nhanh tình hình nội kiểm, kho hóa chất và thiết bị hôm nay." },
    ],
    staff: [
      { label: "Cách tra cứu lô QC đang dùng", prompt: "Hướng dẫn cách xem thông tin lô QC và giới hạn Mean/SD đang áp dụng." },
      { label: "Tổng hợp ca trực hôm nay", prompt: "Hôm nay ca trực có những cảnh báo nào cần ưu tiên xử lý?" },
      { label: "Giải thích Six Sigma QC", prompt: "Giải thích chỉ số Six Sigma trong lựa chọn quy tắc Westgard." },
    ],
    viewer: [
      { label: "Tổng hợp tình hình phòng XN", prompt: "Tóm tắt nhanh các chỉ số vận hành chính của phòng xét nghiệm hôm nay." },
      { label: "Giải thích Mean, SD và CV%", prompt: "Giải thích ngắn gọn ý nghĩa Mean, SD và CV% trong kiểm soát chất lượng." },
      { label: "Cách tra cứu danh mục xét nghiệm", prompt: "Hướng dẫn cách tra cứu danh mục xét nghiệm và lô QC ở chế độ chỉ xem." },
    ],
  },
  "/lis-bridge": {
    admin: [
      { label: "Cách đồng bộ kết quả từ máy XN", prompt: "Hướng dẫn cách kiểm tra trạng thái kết nối máy xét nghiệm và ánh xạ mã chỉ tiêu." },
      { label: "Máy đang khóa cứng hôm nay?", prompt: "Kiểm tra các máy đang bị Hard-Lock và cảnh báo nội kiểm hôm nay." },
      { label: "Nguyên tắc lọc thông tin bệnh nhân", prompt: "Giải thích cơ chế lọc thông tin định danh người bệnh khi tiếp nhận bản tin ASTM/HL7 từ máy xét nghiệm." },
    ],
    staff: [
      { label: "Cảnh báo nội kiểm hôm nay", prompt: "Hôm nay có máy nào bị khóa cứng hoặc cảnh báo nội kiểm cần chú ý không?" },
      { label: "Cách kiểm tra kết quả chờ duyệt", prompt: "Hướng dẫn cách kiểm tra kết quả nội kiểm đồng bộ từ máy xét nghiệm." },
      { label: "Giải thích lỗi Westgard 1-3s", prompt: "Giải thích quy tắc Westgard 1-3s và bước xử lý khi gặp cảnh báo." },
    ],
    viewer: [
      { label: "Tóm tắt tình hình nội kiểm", prompt: "Tóm tắt nhanh tình trạng nội kiểm và thiết bị hôm nay." },
      { label: "Giải thích chuẩn kết nối ASTM/HL7", prompt: "Giải thích ngắn gọn cách kết quả nội kiểm được truyền tự động từ máy xét nghiệm." },
      { label: "Hướng dẫn tra cứu dữ liệu", prompt: "Hướng dẫn các mục tôi có thể tra cứu trên VIETQORA với quyền chỉ xem." },
    ],
  },
  "/system-admin": {
    admin: [
      { label: "Hướng dẫn phân quyền 2 lớp", prompt: "Giải thích cách cấp vai trò và 7 cờ quyền nhạy cảm cho nhân sự trong Khoa XN." },
      { label: "Tổng hợp ca trực hôm nay", prompt: "Tóm tắt nhanh tình trạng Hard-Lock, cảnh báo IQC, lô cận hạn, máy hỏng và CAPA hôm nay." },
      { label: "Kiểm tra phiếu SKPH đang mở", prompt: "Liệt kê các phiếu sự cố không phù hợp đang mở hoặc có hành động quá hạn." },
    ],
    staff: [
      { label: "Hôm nay cần chú ý gì?", prompt: "Tóm tắt các cảnh báo nội kiểm, hóa chất cận hạn và thiết bị cần lưu ý trong ca trực." },
      { label: "Giải thích lỗi Westgard 1-3s", prompt: "Giải thích quy tắc Westgard 1-3s và bước xử lý khi gặp cảnh báo." },
      { label: "Hướng dẫn nhập nội kiểm", prompt: "Hướng dẫn nhanh quy trình nhập kết quả nội kiểm trên VIETQORA." },
    ],
    viewer: [
      { label: "Tóm tắt tình hình hôm nay", prompt: "Tóm tắt nhanh tình trạng nội kiểm, thiết bị, hóa chất và ngoại kiểm hôm nay." },
      { label: "Giải thích Westgard & Six Sigma", prompt: "Giải thích ngắn gọn quy tắc Westgard và ý nghĩa chỉ số Six Sigma." },
      { label: "Hướng dẫn tra cứu dữ liệu", prompt: "Hướng dẫn các mục tôi có thể tra cứu nhanh trên VIETQORA với quyền chỉ xem." },
    ],
  },
  "/audit-logs": {
    admin: [
      { label: "Cách xác minh chuỗi nhật ký", prompt: "Hướng dẫn cách kiểm tra tính toàn vẹn chuỗi băm nhật ký kiểm toán." },
      { label: "Tổng hợp ca trực hôm nay", prompt: "Tóm tắt nhanh tình trạng Hard-Lock, cảnh báo IQC, lô cận hạn, máy hỏng và CAPA hôm nay." },
      { label: "Phiếu SKPH đang mở & quá hạn", prompt: "Liệt kê các phiếu sự cố không phù hợp đang mở hoặc quá hạn." },
    ],
    staff: [
      { label: "Hôm nay cần chú ý gì?", prompt: "Tóm tắt các cảnh báo nội kiểm, hóa chất cận hạn và thiết bị cần lưu ý trong ca trực." },
      { label: "Giải thích lỗi Westgard 1-3s", prompt: "Giải thích quy tắc Westgard 1-3s và bước xử lý khi gặp cảnh báo." },
      { label: "Hướng dẫn nhập nội kiểm", prompt: "Hướng dẫn nhanh quy trình nhập kết quả nội kiểm trên VIETQORA." },
    ],
    viewer: [
      { label: "Tóm tắt tình hình hôm nay", prompt: "Tóm tắt nhanh tình trạng nội kiểm, thiết bị, hóa chất và ngoại kiểm hôm nay." },
      { label: "Giải thích Westgard & Six Sigma", prompt: "Giải thích ngắn gọn quy tắc Westgard và ý nghĩa chỉ số Six Sigma." },
      { label: "Hướng dẫn tra cứu dữ liệu", prompt: "Hướng dẫn các mục tôi có thể tra cứu nhanh trên VIETQORA với quyền chỉ xem." },
    ],
  },
  "/validation": {
    admin: [
      { label: "Hướng dẫn 22 chuẩn XNGTSD", prompt: "Hướng dẫn sử dụng Khung 9 Khối và chọn đúng chuẩn CLSI/ISO trong Nhóm A, B hoặc C." },
      { label: "Rà soát hồ sơ xác nhận", prompt: "Tóm tắt hồ sơ xác nhận phương pháp đang soạn, đã duyệt hoặc đã khóa và các cảnh báo cần kiểm tra." },
      { label: "Kiểm tra MU & nghiệm thu lô", prompt: "Giải thích cách đối chiếu u_Rw từ IQC, u_bias từ EQA và kết quả nghiệm thu lô FEFO." },
    ],
    staff: [
      { label: "Cách nhập dữ liệu 22 chuẩn", prompt: "Hướng dẫn nhập dữ liệu và đọc kết quả của 22 chuẩn xác nhận phương pháp theo từng nhóm." },
      { label: "Dữ liệu ví dụ và lưu hồ sơ", prompt: "Hướng dẫn kiểm tra dữ liệu ví dụ, thay bằng dữ liệu thật và lưu bằng chứng cho từng mục." },
      { label: "Kéo dữ liệu MU", prompt: "Hướng dẫn kiểm tra nguồn u_Rw từ IQC và u_bias từ EQA khi lập nghiên cứu độ không đảm bảo đo." },
    ],
    viewer: [
      { label: "Tra cứu chuẩn CLSI/ISO", prompt: "Giải thích phạm vi của 22 chuẩn xác nhận phương pháp, sinh phẩm và hóa chất." },
      { label: "Xem kết quả và cảnh báo", prompt: "Hướng dẫn xem bảng tổng hợp, biểu đồ và cảnh báo của hồ sơ xác nhận ở chế độ chỉ đọc." },
      { label: "Kiểm tra trạng thái hồ sơ", prompt: "Giải thích trạng thái hồ sơ, dấu SHA-256 và liên kết nghiệm thu hoặc cách ly lô FEFO." },
    ],
  },
  "/documents": {
    admin: [
      { label: "Tra cứu nội dung SOP hiệu lực", prompt: "Tìm trong các SOP đang hiệu lực các quy định về kiểm soát nội kiểm và rà soát tài liệu." },
      { label: "SOP sắp đến hạn rà soát", prompt: "Kiểm tra các tài liệu SOP đang hiệu lực cần lưu ý rà soát định kỳ và đồng bộ 2429-BYT." },
      { label: "Cách lập chỉ mục AI cho SOP", prompt: "Hướng dẫn quy trình ban hành bản sao có kiểm soát và lập chỉ mục AI cho tài liệu SOP." },
    ],
    staff: [
      { label: "Tra cứu quy trình SOP trong ca", prompt: "Tìm trong các SOP đang hiệu lực hướng dẫn xử lý vi phạm nội kiểm trong ca trực." },
      { label: "Cách xác nhận đã đọc SOP", prompt: "Hướng dẫn cách mở bản sao có kiểm soát và xác nhận đã đọc tài liệu SOP mới." },
      { label: "Phân biệt bản hiệu lực & thu hồi", prompt: "Giải thích nguyên tắc chỉ áp dụng bản SOP đang hiệu lực (Active) trong xét nghiệm." },
    ],
    viewer: [
      { label: "Tra cứu SOP đang hiệu lực", prompt: "Tìm trong các tài liệu SOP đang hiệu lực nội dung liên quan đến kiểm soát chất lượng." },
      { label: "Xem bản sao có kiểm soát", prompt: "Hướng dẫn cách xem bản sao có kiểm soát và kiểm tra mã SHA-256 ở chế độ chỉ đọc." },
      { label: "Liên kết SOP với 2429-BYT", prompt: "Giải thích cách tài liệu SOP đang hiệu lực được đồng bộ sang Tủ hồ sơ 2429-BYT." },
    ],
  },
  "/iso-2429": {
    admin: [
      { label: "Kiểm tra điểm & tiêu chí 1★", prompt: "Giải thích quy tắc tính mức chất lượng 1–5 và điều kiện tiên quyết tiêu chí 1★ theo 2429-BYT." },
      { label: "Tra cứu SOP liên kết 2429", prompt: "Tìm trong các SOP đang hiệu lực các quy trình hỗ trợ minh chứng tiêu chí 2429-BYT." },
      { label: "Kế thừa tủ hồ sơ sang năm mới", prompt: "Hướng dẫn kế thừa minh chứng đa năm và chốt khóa bất biến Tủ hồ sơ 2429-BYT." },
    ],
    staff: [
      { label: "Tra cứu SOP cho tiêu chí 2429", prompt: "Tìm trong các SOP đang hiệu lực quy trình chuẩn bị hồ sơ minh chứng 2429-BYT." },
      { label: "Phân biệt minh chứng đa năm & theo năm", prompt: "Giải thích sự khác nhau giữa minh chứng đa năm và minh chứng định kỳ hằng năm." },
      { label: "Cách chấm tiểu mục a, b, c", prompt: "Hướng dẫn cách đối chiếu tiểu mục a, b, c khi rà soát tiêu chí 2429-BYT." },
    ],
    viewer: [
      { label: "Giải thích 12 chương 2429-BYT", prompt: "Tóm tắt cấu trúc 12 chương, 169 tiêu chí và thang điểm 268 điểm của Quyết định 2429-BYT." },
      { label: "Tra cứu SOP đang hiệu lực", prompt: "Tìm trong các tài liệu SOP đang hiệu lực quy trình quản lý chất lượng phòng xét nghiệm." },
      { label: "Cách xem minh chứng 2429-BYT", prompt: "Hướng dẫn cách xem hồ sơ minh chứng và kết quả tự đánh giá 2429-BYT ở chế độ chỉ đọc." },
    ],
  },
  "/hiv-dossier": {
    admin: [
      { label: "Chiến lược III khẳng định HIV", prompt: "Tóm tắt yêu cầu bộ 3 sinh phẩm SP1–SP2–SP3 và lưu đồ phiên giải Dương tính / Âm tính / Không xác định theo QĐ 2674/QĐ-BYT." },
      { label: "Chuẩn bị 8 ngăn thẩm định HIV", prompt: "Liệt kê các hồ sơ cốt lõi trong 8 ngăn Tủ hồ sơ cơ sở xét nghiệm khẳng định HIV theo NĐ 75/2016 và TT 04/2023." },
      { label: "Nguyên tắc lưu mẫu -20°C & Biểu Mẫu", prompt: "Hướng dẫn quản lý sơ đồ hộp lưu mẫu HIVBM005 và in biểu mẫu sổ giấy đúng quy định bảo mật thông tin người bệnh." },
    ],
    staff: [
      { label: "Quy trình nội kiểm HIV (Vạch C/T)", prompt: "Hướng dẫn đọc và ghi nhận phiếu nội kiểm vạch C/T cho test nhanh xét nghiệm HIV." },
      { label: "Sơ đồ hộp lưu mẫu HIVBM005", prompt: "Hướng dẫn đánh mã mẫu PXN ẩn danh vào lưới 7×10 của hộp lưu mẫu -20°C." },
      { label: "Xử trí kết quả Không xác định", prompt: "Hướng dẫn quy trình xử lý và hẹn lấy mẫu lại sau 14 ngày khi gặp kết quả HIV không xác định." },
    ],
    viewer: [
      { label: "Kiểm tra 8 ngăn thẩm định HIV", prompt: "Tóm tắt cấu trúc 8 ngăn hồ sơ cơ sở khẳng định HIV và cách xác minh chữ ký SHA-256 ở chế độ chỉ xem." },
      { label: "Phác đồ Chiến lược III Bộ Y tế", prompt: "Giải thích ngắn gọn nguyên tắc 3 sinh phẩm khác nguyên lý/kháng nguyên trong Chiến lược III." },
      { label: "Chính sách ẩn danh cho sổ HIV", prompt: "Giải thích cách VIETQORA tách biểu mẫu sổ giấy cục bộ với dữ liệu mã mẫu ẩn danh trên máy chủ." },
    ],
  },
};

const DEFAULT_PROMPTS: RolePromptBuckets = {
  admin: [
    { label: "Tổng hợp ca trực hôm nay", prompt: "Tóm tắt nhanh tình trạng Hard-Lock, cảnh báo IQC, lô cận hạn, máy hỏng và CAPA hôm nay." },
    { label: "Kiểm tra lô cận hạn & tồn thấp", prompt: "Liệt kê các lô hóa chất sắp hết hạn sử dụng hoặc dưới mức tồn tối thiểu." },
    { label: "Giải thích quy tắc Westgard", prompt: "Tóm tắt nhanh các quy tắc Westgard cốt lõi và mức cảnh báo/từ chối." },
  ],
  staff: [
    { label: "Hôm nay cần chú ý gì?", prompt: "Tóm tắt các cảnh báo nội kiểm, hóa chất cận hạn và thiết bị cần lưu ý trong ca trực hôm nay." },
    { label: "Giải thích lỗi Westgard 1-3s", prompt: "Giải thích quy tắc Westgard 1-3s và bước xử lý khi gặp cảnh báo." },
    { label: "Hướng dẫn nhập nội kiểm", prompt: "Hướng dẫn nhanh quy trình nhập kết quả nội kiểm trên VIETQORA." },
  ],
  viewer: [
    { label: "Tóm tắt tình hình hôm nay", prompt: "Tóm tắt nhanh tình trạng nội kiểm, thiết bị, hóa chất và ngoại kiểm hôm nay." },
    { label: "Giải thích Westgard & Six Sigma", prompt: "Giải thích ngắn gọn quy tắc Westgard và ý nghĩa chỉ số Six Sigma." },
    { label: "Hướng dẫn tra cứu dữ liệu", prompt: "Hướng dẫn các mục tôi có thể tra cứu nhanh trên VIETQORA với quyền chỉ xem." },
  ],
};

function normalizeRouteKey(route: string): string {
  const clean = route.trim().replace(/\/+$/, "") || "/dashboard";
  for (const prefix of Object.keys(ROUTE_PROMPTS)) {
    if (clean === prefix || clean.startsWith(`${prefix}/`)) return prefix;
  }
  return "/dashboard";
}

export function getSuggestedPrompts(
  currentRoute: string,
  role?: RoleCode | null,
): PromptSuggestion[] {
  const bucket = ROUTE_PROMPTS[normalizeRouteKey(currentRoute)] ?? DEFAULT_PROMPTS;
  if (
    role === "SUPER_ADMIN" ||
    role === "LAB_ADMIN" ||
    role === "TRUONG_KHOA" ||
    role === "QA"
  ) {
    return bucket.admin;
  }
  if (role === "LAB_STAFF") return bucket.staff;
  return bucket.viewer;
}

export function sanitizeRouteForApi(pathname: string): string | null {
  const trimmed = pathname.trim();
  if (!trimmed.startsWith("/") || trimmed.length > 64) return null;
  if (trimmed.includes("..") || trimmed.includes("//")) return null;
  if (!/^[a-zA-Z0-9/_-]+$/.test(trimmed)) return null;
  return trimmed;
}
