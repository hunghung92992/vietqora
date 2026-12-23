#![forbid(unsafe_code)]

//! Pure-Rust `.docx` generator for 13 official MOH HIV Confirmation (Strategy III) forms.

use crate::ReportError;
use crate::docx_ooxml::{document_shell, docx_package, footer_xml, paragraph, table};
use crate::hiv_templates_catalog::{find_hiv_template, template_spec};

fn blank_rows(count: usize, cols: usize) -> Vec<Vec<String>> {
    (1..=count)
        .map(|i| {
            let mut r = vec![String::new(); cols];
            if cols > 0 {
                r[0] = i.to_string();
            }
            r
        })
        .collect()
}

pub fn render_hiv_template_docx(
    code: &str,
    organization_name: &str,
    department_name: &str,
) -> Result<Vec<u8>, ReportError> {
    let meta = find_hiv_template(code).ok_or_else(|| {
        ReportError::InvalidInput(format!("Mã biểu mẫu HIV không hợp lệ: {code}"))
    })?;
    let org = if organization_name.trim().is_empty() {
        "CƠ SỞ XÉT NGHIỆM KHẲNG ĐỊNH HIV"
    } else {
        organization_name.trim()
    };
    let dept = if department_name.trim().is_empty() {
        "KHOA XÉT NGHIỆM"
    } else {
        department_name.trim()
    };

    let mut body = String::new();
    body.push_str(&paragraph(&org.to_uppercase(), true));
    body.push_str(&paragraph(&dept.to_uppercase(), true));
    body.push_str(&paragraph(
        "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM — Độc lập - Tự do - Hạnh phúc",
        false,
    ));
    body.push_str(&paragraph(
        &format!("{} ({})", meta.title.to_uppercase(), meta.code),
        true,
    ));
    body.push_str(&paragraph(
        "Lưu ý Zero-PII: Phôi in sổ giấy dùng cục bộ tại cơ sở; KHÔNG nhập thông tin định danh người bệnh lên máy chủ VIETQORA.",
        false,
    ));

    if meta.code == "HIVBM005" {
        body.push_str(&paragraph(
            "Tủ lạnh: …………………   Nhiệt độ: -20°C   Ngăn/Giá: …………………   Hộp số: …………………",
            false,
        ));
        body.push_str(&paragraph(
            "Từ ngày: …/…/20… đến ngày: …/…/20… (Mỗi ô ghi Mã số PXN ẩn danh & ký hiệu DT/KXĐ)",
            false,
        ));
        let rows: Vec<Vec<String>> = (0..7)
            .map(|r| (1..=10).map(|c| format!("{}.", r * 10 + c)).collect())
            .collect();
        body.push_str(&table(
            &["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10"],
            &rows,
        ));
    } else if meta.code == "HIV_IQC_SHEET" {
        body.push_str(&paragraph("Ngày thực hiện: …/…/20…   Tên sinh phẩm: ………………………   Số lô (Lot): ………………   HSD: …/…/20…", false));
        let rows = vec![
            vec![
                "Chứng Âm (Negative Control)".to_owned(),
                "Có (+)".to_owned(),
                "Không (-)".to_owned(),
                "Đạt / Không đạt".to_owned(),
            ],
            vec![
                "Chứng Dương yếu (Weak Positive)".to_owned(),
                "Có (+)".to_owned(),
                "Có (+)".to_owned(),
                "Đạt / Không đạt".to_owned(),
            ],
        ];
        body.push_str(&table(
            &["Mẫu chứng", "Vạch C", "Vạch T", "Kết quả đánh giá"],
            &rows,
        ));
    } else if meta.code == "HIV_REAGENT_EVAL" {
        body.push_str(&paragraph(
            "Ngày đánh giá: …/…/20…   Bộ mẫu chuẩn / Nguồn mẫu đối chứng: ……………………………………",
            false,
        ));
        body.push_str(&paragraph(
            "Sinh phẩm đang dùng (Lô cũ): …………………………   Sinh phẩm / Lô mới cần đánh giá: …………………………",
            false,
        ));
        let cols = &[
            "STT",
            "Mã mẫu chuẩn (ẩn danh)",
            "Kết quả tham chiếu",
            "KQ Lô cũ",
            "KQ Lô mới",
            "Đánh giá tương đồng",
            "Ghi chú",
        ];
        body.push_str(&table(cols, &blank_rows(10, cols.len())));
    } else {
        let (intro1, intro2, cols, count) = template_spec(meta.code);
        if let Some(p) = intro1 {
            body.push_str(&paragraph(p, false));
        }
        if let Some(p) = intro2 {
            body.push_str(&paragraph(p, false));
        }
        body.push_str(&table(cols, &blank_rows(count, cols.len())));
    }

    body.push_str(&paragraph(
        "Người lập biểu (Ký, ghi rõ họ tên)                    Phụ trách Khoa XN / Lãnh đạo duyệt (Ký, đóng dấu)",
        true,
    ));

    let footer = format!(
        "VIETQORA · {} · {} · Biểu mẫu chuẩn Zero-PII",
        org, meta.code
    );
    docx_package(document_shell(&body), footer_xml(&footer))
}
