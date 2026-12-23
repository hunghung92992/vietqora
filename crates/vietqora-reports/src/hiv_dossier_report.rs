#![forbid(unsafe_code)]

//! Pure-Rust Excel (5-sheet XLSX) & 8-folder ZIP bundle exporter for HIV Strategy III Dossier.

use crate::hiv_dossier_types::{
    DRAWER_FOLDERS, HivDossierExportInput, HivEvalExportRow, check_zero_pii,
};
use crate::ooxml::{number_cell, row, text_cell, worksheet, xlsx_package};
use crate::{ReportError, ZipEntry, build_zip_with_manifest};

fn sheet_header(cols: &[&str]) -> String {
    let cells = cols
        .iter()
        .enumerate()
        .map(|(i, h)| text_cell(i, 1, h))
        .collect::<String>();
    row(1, cells)
}

pub fn render_hiv_dossier_xlsx(input: &HivDossierExportInput) -> Result<Vec<u8>, ReportError> {
    check_zero_pii(input)?;

    let mut s1 = sheet_header(&[
        "Ngăn",
        "Tên ngăn hồ sơ HIV",
        "Tổng mục",
        "Đạt (Đ)",
        "Chưa đạt (K)",
        "KAD",
        "Minh chứng",
    ]);
    for (no, folder) in DRAWER_FOLDERS {
        let items: Vec<&HivEvalExportRow> = input
            .evaluations
            .iter()
            .filter(|e| e.drawer_no == no)
            .collect();
        let title = items
            .first()
            .map(|e| e.drawer_title.as_str())
            .unwrap_or(folder);
        let d_cnt = items.iter().filter(|e| e.status == "D").count();
        let k_cnt = items.iter().filter(|e| e.status == "K").count();
        let kad_cnt = items.iter().filter(|e| e.status == "KAD").count();
        let ev_cnt = input
            .evidences
            .iter()
            .filter(|e| e.drawer_no == no && e.status == "ACTIVE")
            .count();
        let r = (no as usize) + 1;
        s1.push_str(&row(
            r,
            format!(
                "{}{}{}{}{}{}{}",
                number_cell(0, r, no),
                text_cell(1, r, title),
                number_cell(2, r, items.len()),
                number_cell(3, r, d_cnt),
                number_cell(4, r, k_cnt),
                number_cell(5, r, kad_cnt),
                number_cell(6, r, ev_cnt),
            ),
        ));
    }

    let mut s2 = sheet_header(&[
        "Ngăn",
        "Mã mục",
        "Nội dung yêu cầu",
        "Trạng thái",
        "Số minh chứng",
        "Ghi chú",
    ]);
    for (idx, item) in input.evaluations.iter().enumerate() {
        let r = idx + 2;
        s2.push_str(&row(
            r,
            format!(
                "{}{}{}{}{}{}",
                number_cell(0, r, item.drawer_no),
                text_cell(1, r, &item.item_code),
                text_cell(2, r, &item.item_title),
                text_cell(3, r, &item.status),
                number_cell(4, r, item.evidence_count),
                text_cell(5, r, &item.comment),
            ),
        ));
    }

    let mut s3 = sheet_header(&[
        "Mã phác đồ",
        "Trạng thái",
        "Hiệu lực từ",
        "SP1 (Sàng lọc)",
        "SP2 (Khẳng định 1)",
        "SP3 (Khẳng định 2)",
        "Lưu đồ / Ghi chú",
    ]);
    for (idx, st) in input.strategies.iter().enumerate() {
        let r = idx + 2;
        s3.push_str(&row(
            r,
            format!(
                "{}{}{}{}{}{}{}",
                text_cell(0, r, &st.panel_code),
                text_cell(1, r, &st.status),
                text_cell(2, r, &st.effective_from),
                text_cell(3, r, &st.sp1),
                text_cell(4, r, &st.sp2),
                text_cell(5, r, &st.sp3),
                text_cell(6, r, &st.algorithm_note),
            ),
        ));
    }

    let mut s4 = sheet_header(&[
        "Ngăn",
        "Mã mục",
        "Tên minh chứng",
        "Phạm vi",
        "Hiệu lực",
        "Trạng thái",
        "Diễn giải",
        "SHA-256",
    ]);
    for (idx, ev) in input.evidences.iter().enumerate() {
        let r = idx + 2;
        s4.push_str(&row(
            r,
            format!(
                "{}{}{}{}{}{}{}{}",
                number_cell(0, r, ev.drawer_no),
                text_cell(1, r, &ev.item_code),
                text_cell(2, r, &ev.title),
                text_cell(3, r, &ev.scope),
                text_cell(4, r, &ev.valid_range),
                text_cell(5, r, &ev.status),
                text_cell(6, r, &ev.description),
                text_cell(7, r, &ev.sha256),
            ),
        ));
    }

    let mut s5 = sheet_header(&[
        "Tủ lạnh",
        "Giá/Ngăn",
        "Hộp số",
        "Nhiệt độ (°C)",
        "Số ô đã lưu",
        "Tổng ô",
        "Trạng thái",
    ]);
    for (idx, bx) in input.storage_boxes.iter().enumerate() {
        let r = idx + 2;
        s5.push_str(&row(
            r,
            format!(
                "{}{}{}{}{}{}{}",
                text_cell(0, r, &bx.freezer_code),
                text_cell(1, r, &bx.rack_code),
                text_cell(2, r, &bx.box_code),
                text_cell(3, r, &bx.temperature_c),
                number_cell(4, r, bx.occupied_slots),
                number_cell(5, r, bx.total_slots),
                text_cell(6, r, &bx.status),
            ),
        ));
    }

    xlsx_package(vec![
        ("Tong hop 8 Ngan".to_owned(), worksheet(s1, None)),
        ("Chi tiet Tieu chi".to_owned(), worksheet(s2, None)),
        ("Phac do CL3".to_owned(), worksheet(s3, None)),
        ("Minh chung".to_owned(), worksheet(s4, None)),
        ("Hop luu mau -20C".to_owned(), worksheet(s5, None)),
    ])
}

pub fn build_hiv_dossier_zip(input: &HivDossierExportInput) -> Result<Vec<u8>, ReportError> {
    check_zero_pii(input)?;
    let xlsx = render_hiv_dossier_xlsx(input)?;
    let snapshot = serde_json::to_vec_pretty(input).map_err(|_| {
        ReportError::InvalidInput("cannot serialize HIV cabinet snapshot".to_owned())
    })?;

    let mut entries = vec![
        ZipEntry::new(format!("hiv_dossier_{}.xlsx", input.fiscal_year), xlsx),
        ZipEntry::new("cabinet_snapshot.json", snapshot),
    ];

    for (no, folder) in DRAWER_FOLDERS {
        let lines: Vec<String> = input
            .evidences
            .iter()
            .filter(|ev| ev.drawer_no == no)
            .map(|ev| {
                format!(
                    "[{}] {} | {} | {} | sha256={}",
                    ev.status, ev.item_code, ev.title, ev.valid_range, ev.sha256
                )
            })
            .collect();
        let body = if lines.is_empty() {
            format!("Ngăn {no} ({folder}) — chưa có minh chứng đính kèm.\n")
        } else {
            format!("Ngăn {no} ({folder})\n{}\n", lines.join("\n"))
        };
        entries.push(ZipEntry::new(format!("{folder}/index.txt"), body));
    }

    build_zip_with_manifest(&entries).map(|(bytes, _)| bytes)
}
