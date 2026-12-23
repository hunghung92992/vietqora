#![forbid(unsafe_code)]

//! Danh mục 32 mục hồ sơ chuẩn theo 8 ngăn của Cơ sở Xét nghiệm Khẳng định HIV.

use super::catalog::HivChecklistItemDef;

const fn item(
    drawer_no: i16,
    item_code: &'static str,
    title: &'static str,
    default_scope: &'static str,
    template_hint: Option<&'static str>,
) -> HivChecklistItemDef {
    HivChecklistItemDef {
        drawer_no,
        item_code,
        title,
        default_scope,
        template_hint,
    }
}

pub const HIV_CHECKLIST_ITEMS: [HivChecklistItemDef; 32] = [
    // Ngăn 1: Pháp lý
    item(
        1,
        "1.1",
        "Giấy phép hoạt động KCB & Quyết định thành lập Khoa/Phòng XN",
        "MULTI_YEAR",
        None,
    ),
    item(
        1,
        "1.2",
        "Giấy chứng nhận đủ điều kiện xét nghiệm khẳng định HIV dương tính",
        "MULTI_YEAR",
        None,
    ),
    item(
        1,
        "1.3",
        "Quyết định phân công phụ trách chuyên môn & người ký duyệt KQ khẳng định HIV",
        "MULTI_YEAR",
        None,
    ),
    item(
        1,
        "1.4",
        "Biên bản thẩm định / tái thẩm định & hồ sơ khắc phục kiến nghị đoàn",
        "ANNUAL",
        None,
    ),
    // Ngăn 2: Tư vấn
    item(
        2,
        "2.1",
        "Phòng/góc tư vấn riêng tư đảm bảo bí mật người được xét nghiệm HIV",
        "MULTI_YEAR",
        None,
    ),
    item(
        2,
        "2.2",
        "Chứng nhận đào tạo tư vấn viên xét nghiệm HIV theo TT 04/2023/TT-BYT",
        "MULTI_YEAR",
        None,
    ),
    item(
        2,
        "2.3",
        "SOP quy trình tư vấn trước & sau XN (Âm tính / Dương tính / Không xác định)",
        "MULTI_YEAR",
        None,
    ),
    item(
        2,
        "2.4",
        "Quy trình & biểu mẫu chuyển gửi điều trị ARV / PrEP & báo cáo tổng hợp tư vấn",
        "ANNUAL",
        None,
    ),
    // Ngăn 3: Sàng lọc SP1
    item(
        3,
        "3.1",
        "SOP xét nghiệm sàng lọc HIV (SP1 độ nhạy cao) & hướng dẫn đọc kết quả",
        "MULTI_YEAR",
        Some("HIVBM011"),
    ),
    item(
        3,
        "3.2",
        "Danh mục sinh phẩm sàng lọc SP1 kèm số đăng ký lưu hành BYT / CO-CQ",
        "ANNUAL",
        None,
    ),
    item(
        3,
        "3.3",
        "Biên bản đánh giá tương đồng / nghiệm thu lô sinh phẩm HIV mới",
        "ANNUAL",
        Some("HIV_REAGENT_EVAL"),
    ),
    item(
        3,
        "3.4",
        "Sổ xét nghiệm sàng lọc HIV (HIVBM011 — lưu sổ giấy cục bộ bảo mật)",
        "ANNUAL",
        Some("HIVBM011"),
    ),
    // Ngăn 4: Khẳng định Chiến lược III
    item(
        4,
        "4.1",
        "Phác đồ Chiến lược III (SP1 + SP2 + SP3 khác nguyên lý/kháng nguyên)",
        "ANNUAL",
        Some("HIVBM013"),
    ),
    item(
        4,
        "4.2",
        "Sơ đồ thuật toán phiên giải kết quả (DT / ÂT / KXĐ hẹn lấy mẫu lại sau 14 ngày)",
        "MULTI_YEAR",
        Some("HIVBM010"),
    ),
    item(
        4,
        "4.3",
        "SOP xét nghiệm khẳng định HIV & Xác nhận giá trị sử dụng 3 sinh phẩm",
        "MULTI_YEAR",
        Some("HIVBM013"),
    ),
    item(
        4,
        "4.4",
        "SOP trả kết quả khẳng định HIV, niêm phong bảo mật & lưu hồ sơ tối thiểu 5 năm",
        "MULTI_YEAR",
        Some("HIVBM007"),
    ),
    // Ngăn 5: Quản lý Mẫu & Lưu -20°C
    item(
        5,
        "5.1",
        "SOP lấy mẫu, tiếp nhận, từ chối, bảo quản, lưu trữ và hủy mẫu HIV",
        "MULTI_YEAR",
        Some("HIVBM009"),
    ),
    item(
        5,
        "5.2",
        "Sổ gửi/nhận mẫu khẳng định & chuyển mẫu PCR trẻ <18 tháng (HIVBM003/006/007/008)",
        "ANNUAL",
        Some("HIVBM006"),
    ),
    item(
        5,
        "5.3",
        "Sổ lưu mẫu & Sơ đồ hộp lưu mẫu DT/KXĐ tại -20°C tối thiểu 2 năm (HIVBM004/005)",
        "ANNUAL",
        Some("HIVBM005"),
    ),
    item(
        5,
        "5.4",
        "Biên bản hủy mẫu HIV Dương tính & Không xác định hết hạn lưu (HIVBM014)",
        "ANNUAL",
        Some("HIVBM014"),
    ),
    // Ngăn 6: Nhân sự HIV
    item(
        6,
        "6.1",
        "Danh sách nhân sự thực hiện XN khẳng định HIV kèm bằng cấp & CCHN",
        "MULTI_YEAR",
        None,
    ),
    item(
        6,
        "6.2",
        "Chứng chỉ đào tạo kỹ thuật XN khẳng định HIV (Viện VSDTTW / Pasteur)",
        "MULTI_YEAR",
        None,
    ),
    item(
        6,
        "6.3",
        "Chứng nhận đào tạo An toàn sinh học & giám sát phơi nhiễm nghề nghiệp (PEP)",
        "ANNUAL",
        None,
    ),
    item(
        6,
        "6.4",
        "Đánh giá năng lực thực hành kỹ thuật XN HIV hằng năm",
        "ANNUAL",
        None,
    ),
    // Ngăn 7: CSVC, ATSH II & Thiết bị
    item(
        7,
        "7.1",
        "Giấy tự công bố đạt tiêu chuẩn ATSH cấp II & Sơ đồ mặt bằng 1 chiều",
        "MULTI_YEAR",
        None,
    ),
    item(
        7,
        "7.2",
        "Báo cáo đánh giá nguy cơ sinh học & Nội quy thực hành an toàn sinh học",
        "ANNUAL",
        None,
    ),
    item(
        7,
        "7.3",
        "SOP khử nhiễm, xử lý tràn đổ, phân loại rác thải y tế lây nhiễm & PCCC",
        "MULTI_YEAR",
        None,
    ),
    item(
        7,
        "7.4",
        "Hồ sơ thiết bị chuyên dụng (Tủ âm -20°C, Tủ ATSH, Pipette, Nồi hấp) & Sổ nhiệt độ",
        "ANNUAL",
        None,
    ),
    // Ngăn 8: Nội kiểm, Ngoại kiểm & Báo cáo
    item(
        8,
        "8.1",
        "Hồ sơ mẫu chứng nội kiểm HIV & Phiếu đánh giá KQ nội kiểm vạch C/T",
        "ANNUAL",
        Some("HIV_IQC_SHEET"),
    ),
    item(
        8,
        "8.2",
        "Kết quả Ngoại kiểm HIV (EQA) định kỳ từ Viện VSDTTW / Pasteur & xử lý sai lệch",
        "ANNUAL",
        None,
    ),
    item(
        8,
        "8.3",
        "Phiếu khảo sát hài lòng PXN HIV & giám sát hỗ trợ kỹ thuật tuyến trên",
        "ANNUAL",
        None,
    ),
    item(
        8,
        "8.4",
        "Báo cáo tổng hợp số liệu sàng lọc/khẳng định HIV định kỳ (chỉ tổng hợp số lượng)",
        "ANNUAL",
        None,
    ),
];
