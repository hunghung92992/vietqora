#![forbid(unsafe_code)]

//! Danh mục 8 Ngăn Hồ sơ Cơ sở Xét nghiệm Khẳng định HIV — Chiến lược III.

use serde::Serialize;

pub use super::catalog_items::HIV_CHECKLIST_ITEMS;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct HivDrawerDef {
    pub drawer_no: i16,
    pub code: &'static str,
    pub short_title: &'static str,
    pub title: &'static str,
    pub legal_ref: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct HivChecklistItemDef {
    pub drawer_no: i16,
    pub item_code: &'static str,
    pub title: &'static str,
    pub default_scope: &'static str,
    pub template_hint: Option<&'static str>,
}

const fn drawer(
    drawer_no: i16,
    code: &'static str,
    short_title: &'static str,
    title: &'static str,
    legal_ref: &'static str,
) -> HivDrawerDef {
    HivDrawerDef {
        drawer_no,
        code,
        short_title,
        title,
        legal_ref,
    }
}

pub const HIV_DRAWERS: [HivDrawerDef; 8] = [
    drawer(
        1,
        "NGAN-01",
        "Pháp lý & Thẩm định",
        "Ngăn 1: Pháp lý & Thẩm định cơ sở khẳng định HIV",
        "NĐ 75/2016/NĐ-CP · NĐ 155/2018/NĐ-CP",
    ),
    drawer(
        2,
        "NGAN-02",
        "Tư vấn XN HIV",
        "Ngăn 2: Tư vấn xét nghiệm HIV (Trước & Sau XN)",
        "TT 04/2023/TT-BYT · QĐ 2673/QĐ-BYT",
    ),
    drawer(
        3,
        "NGAN-03",
        "Sàng lọc HIV (SP1)",
        "Ngăn 3: Xét nghiệm Sàng lọc HIV (SP1) & Đánh giá sinh phẩm",
        "QĐ 2674/QĐ-BYT · MOD-002",
    ),
    drawer(
        4,
        "NGAN-04",
        "Khẳng định Chiến lược III",
        "Ngăn 4: Xét nghiệm Khẳng định HIV — Chiến lược III (SP1 + SP2 + SP3)",
        "QĐ 2674/QĐ-BYT · Lưu hồ sơ 5 năm",
    ),
    drawer(
        5,
        "NGAN-05",
        "Quản lý Mẫu & Lưu -20°C",
        "Ngăn 5: Quản lý Mẫu, Sơ đồ hộp lưu -20°C (HIVBM005) & Hủy mẫu",
        "HIVBM003–HIVBM014 · Zero-PII",
    ),
    drawer(
        6,
        "NGAN-06",
        "Nhân sự & Đào tạo HIV",
        "Ngăn 6: Nhân sự & Đào tạo chuyên sâu XN khẳng định HIV",
        "NĐ 75/2016 · VSDTTW / Viện Pasteur",
    ),
    drawer(
        7,
        "NGAN-07",
        "CSVC, ATSH Cấp II & Thiết bị",
        "Ngăn 7: CSVC, ATSH Cấp II, Khử nhiễm, Rác thải, PCCC & Thiết bị",
        "NĐ 103/2016 · MOD-014",
    ),
    drawer(
        8,
        "NGAN-08",
        "Nội kiểm, Ngoại kiểm & BC",
        "Ngăn 8: Nội kiểm HIV (Vạch C/T), Ngoại kiểm & Báo cáo Tổng hợp",
        "VSDTTW / Pasteur · MOD-011 · Zero-PII",
    ),
];

pub fn find_item(item_code: &str) -> Option<&'static HivChecklistItemDef> {
    let trimmed = item_code.trim();
    HIV_CHECKLIST_ITEMS
        .iter()
        .find(|it| it.item_code == trimmed)
}

pub fn find_drawer(drawer_no: i16) -> Option<&'static HivDrawerDef> {
    HIV_DRAWERS.iter().find(|d| d.drawer_no == drawer_no)
}
