#![forbid(unsafe_code)]

//! Catalog & column specifications of 13 official MOH HIV Confirmation (Strategy III) `.docx` templates.

#[derive(Debug, Clone, Copy)]
pub struct HivTemplateMeta {
    pub code: &'static str,
    pub title: &'static str,
    pub drawer_no: u8,
    pub file_slug: &'static str,
}

const fn tpl(
    code: &'static str,
    title: &'static str,
    drawer_no: u8,
    file_slug: &'static str,
) -> HivTemplateMeta {
    HivTemplateMeta {
        code,
        title,
        drawer_no,
        file_slug,
    }
}

pub const HIV_TEMPLATES: [HivTemplateMeta; 13] = [
    tpl(
        "HIVBM003",
        "Sổ gửi mẫu và nhận kết quả xét nghiệm HIV",
        5,
        "HIVBM003_So_gui_mau_nhan_KQ",
    ),
    tpl(
        "HIVBM004",
        "Sổ lưu mẫu Dương tính và Không xác định",
        5,
        "HIVBM004_So_luu_mau_DT_KXD",
    ),
    tpl(
        "HIVBM005",
        "Sơ đồ lưu mẫu Dương tính và Không xác định (-20°C)",
        5,
        "HIVBM005_So_do_luu_mau_20C",
    ),
    tpl(
        "HIVBM006",
        "Phiếu gửi mẫu xét nghiệm khẳng định HIV Dương tính",
        5,
        "HIVBM006_Phieu_gui_mau_khang_dinh",
    ),
    tpl(
        "HIVBM007",
        "Sổ nhận mẫu và trả kết quả xét nghiệm HIV",
        5,
        "HIVBM007_So_nhan_mau_tra_KQ",
    ),
    tpl(
        "HIVBM008",
        "Phiếu gửi mẫu chẩn đoán sớm HIV cho trẻ dưới 18 tháng (EID)",
        5,
        "HIVBM008_Phieu_gui_mau_tre_duoi_18m",
    ),
    tpl(
        "HIVBM009",
        "Sổ từ chối nhận mẫu xét nghiệm HIV",
        5,
        "HIVBM009_So_tu_choi_nhan_mau",
    ),
    tpl(
        "HIVBM010",
        "Sơ đồ xét nghiệm cho kỹ thuật test nhanh HIV (Chiến lược III)",
        4,
        "HIVBM010_So_do_test_nhanh_CL3",
    ),
    tpl(
        "HIVBM011",
        "Sổ xét nghiệm sàng lọc HIV (SP1)",
        3,
        "HIVBM011_So_XN_sang_loc_HIV",
    ),
    tpl(
        "HIVBM013",
        "Sổ xét nghiệm khẳng định HIV (Chiến lược III: SP1/SP2/SP3)",
        4,
        "HIVBM013_So_XN_khang_dinh_CL3",
    ),
    tpl(
        "HIVBM014",
        "Biên bản / Phiếu hủy mẫu HIV Dương tính và Không xác định",
        5,
        "HIVBM014_Phieu_huy_mau_HIV",
    ),
    tpl(
        "HIV_IQC_SHEET",
        "Phiếu đánh giá kết quả nội kiểm HIV (Vạch C / Vạch T)",
        8,
        "HIV_Phieu_danh_gia_KQ_noi_kiem",
    ),
    tpl(
        "HIV_REAGENT_EVAL",
        "Biên bản đánh giá tương đồng sinh phẩm xét nghiệm HIV",
        3,
        "HIV_Bien_ban_danh_gia_sinh_pham",
    ),
];

pub fn find_hiv_template(code: &str) -> Option<&'static HivTemplateMeta> {
    let norm = code.trim().to_ascii_uppercase();
    HIV_TEMPLATES.iter().find(|t| t.code == norm)
}

pub(crate) fn template_spec(
    code: &str,
) -> (
    Option<&'static str>,
    Option<&'static str>,
    &'static [&'static str],
    usize,
) {
    match code {
        "HIVBM003" => (
            None,
            None,
            &[
                "STT",
                "Người gửi mẫu",
                "Đơn vị nhận mẫu",
                "Ngày gửi",
                "Số lượng",
                "Người nhận mẫu",
                "Ngày nhận KQ",
                "Người nhận KQ",
                "Ghi chú",
            ],
            10,
        ),
        "HIVBM004" => (
            None,
            None,
            &[
                "STT",
                "Họ và tên (điền giấy)",
                "Mã số PXN",
                "Ngày XN",
                "Kết luận (DT/KXĐ)",
                "Mã số lưu",
                "Vị trí lưu / Sơ đồ",
                "Ghi chú",
            ],
            10,
        ),
        "HIVBM006" => (
            Some("Kính gửi: Đơn vị tiếp nhận mẫu xét nghiệm khẳng định HIV ……………………………………"),
            None,
            &[
                "STT",
                "Họ tên (giấy)",
                "Năm sinh",
                "Địa chỉ",
                "Đối tượng",
                "Ngày lấy mẫu",
                "SP1",
                "SP2",
                "SP3",
                "Chất lượng mẫu",
                "Mã số PXN",
                "Ghi chú",
            ],
            8,
        ),
        "HIVBM007" => (
            None,
            None,
            &[
                "STT",
                "Đơn vị gửi mẫu",
                "Ngày nhận mẫu",
                "Số lượng",
                "Người nhận mẫu",
                "Ngày XN",
                "Ngày trả KQ",
                "Xác nhận nhận KQ",
                "Ghi chú",
            ],
            12,
        ),
        "HIVBM008" => (
            Some("PHIẾU GỬI MẪU CHẨN ĐOÁN SỚM NHIỄM HIV (PCR/DBS) CHO TRẺ DƯỚI 18 THÁNG TUỔI"),
            None,
            &[
                "TT",
                "Họ tên / Mã số (giấy)",
                "Ngày sinh",
                "Địa chỉ",
                "KQ sàng lọc kháng thể",
                "Chỉ định PCR (Lần 1/2)",
                "Giờ, ngày lấy mẫu DBS",
                "Ghi chú",
            ],
            8,
        ),
        "HIVBM009" => (
            None,
            None,
            &[
                "STT",
                "Ngày nhận",
                "Đơn vị gửi mẫu",
                "Mã số mẫu",
                "Lý do từ chối (tán huyết/thiếu thể tích/sai nhãn…)",
                "Người từ chối",
                "Xác nhận xử lý",
                "Ghi chú",
            ],
            10,
        ),
        "HIVBM010" => (
            Some("Tên sinh phẩm: ……………………………   Số lô: ………………………   HSD: …/…/20…"),
            None,
            &[
                "STT",
                "Ngày XN",
                "Mã số PXN / Họ tên (giấy)",
                "Vùng kiểm chứng (C)",
                "Vùng kết quả (T)",
                "Kết quả",
                "Người XN",
                "Ghi chú",
            ],
            12,
        ),
        "HIVBM011" => (
            None,
            None,
            &[
                "STT",
                "Họ tên / Mã số (giấy)",
                "Năm sinh",
                "Đối tượng",
                "Ngày lấy mẫu",
                "Ngày XN",
                "Sinh phẩm SP1",
                "Kết quả SL",
                "Kết luận",
                "KQ Khẳng định",
                "Ghi chú",
            ],
            10,
        ),
        "HIVBM013" => (
            Some(
                "CHIẾN LƯỢC III (BỘ Y TẾ): SP1 (Sàng lọc độ nhạy cao) + SP2 & SP3 (Khẳng định độ đặc hiệu cao, khác nguyên lý/kháng nguyên)",
            ),
            None,
            &[
                "STT",
                "Họ tên / Mã số (giấy)",
                "Đơn vị gửi",
                "SP1",
                "SP2",
                "SP3",
                "Kết luận (DT/ÂT/KXĐ)",
                "Mã số PXN",
                "Ghi chú",
            ],
            10,
        ),
        "HIVBM014" => (
            Some("BIÊN BẢN HỦY MẪU HIV DƯƠNG TÍNH VÀ KHÔNG XÁC ĐỊNH"),
            Some(
                "Căn cứ quy trình quản lý lưu trữ và hủy mẫu HIV; Hội đồng hủy mẫu lập biên bản các mẫu quá hạn lưu:",
            ),
            &[
                "STT",
                "Mã số mẫu lưu (ẩn danh / sổ gốc)",
                "Ngày XN sàng lọc",
                "Kết quả khẳng định (DT/KXĐ)",
                "Vị trí hộp lưu",
                "Phương pháp hủy (Hấp 121°C/30p)",
            ],
            10,
        ),
        _ => (None, None, &[], 0),
    }
}
