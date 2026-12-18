use serde::{Deserialize, Serialize};

use crate::ooxml::{row, text_cell, worksheet, xlsx_package};
use crate::zip_bundle::xml_escape;
use crate::{ReportError, ZipEntry, build_zip_with_manifest};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mod002DossierReportInput {
    pub dossier_code: String,
    pub title: String,
    pub template_type: String,
    pub status: String,
    pub overall_verdict: String,
    pub organization_name: String,
    pub department_name: String,
    pub integrity_hash: Option<String>,
    pub locked_at: Option<String>,
    pub studies: Vec<Mod002StudySummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mod002StudySummary {
    pub protocol_code: String,
    pub protocol_version: String,
    pub verdict: String,
    pub warning: Option<String>,
}

pub fn render_mod002_docx(input: &Mod002DossierReportInput) -> Result<Vec<u8>, ReportError> {
    validate_input(input)?;
    let banner = if input.status == "LOCKED" {
        format!(
            "ĐÃ CHỐT BẤT BIẾN · SHA-256: {}",
            input.integrity_hash.as_deref().unwrap_or("không có")
        )
    } else {
        "BẢN NHÁP — CHƯA CHỐT".to_owned()
    };
    let study_rows = input
        .studies
        .iter()
        .map(|study| {
            let warning = study.warning.as_deref().unwrap_or("");
            format!(
                "<w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr>",
                paragraph(&study.protocol_code, false),
                paragraph(&study.protocol_version, false),
                paragraph(&study.verdict, false),
                paragraph(warning, false)
            )
        })
        .collect::<String>();
    let table = format!(
        "<w:tbl><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr>{study_rows}</w:tbl>",
        paragraph("Chuẩn", true),
        paragraph("Phiên bản", true),
        paragraph("Kết luận", true),
        paragraph("Cảnh báo", true)
    );
    let body = format!(
        "{}{}{}{}{}{}",
        paragraph(&input.organization_name, true),
        paragraph(&input.department_name, false),
        paragraph(&input.dossier_code, true),
        paragraph(&input.title, true),
        paragraph(&banner, true),
        table,
    );
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>{body}<w:sectPr><w:footerReference w:type="default" r:id="rIdFooter"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="900" w:right="900" w:bottom="900" w:left="900" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let entries = vec![
        ZipEntry::new("[Content_Types].xml", content_types_docx()),
        ZipEntry::new("_rels/.rels", root_rels_docx()),
        ZipEntry::new("word/document.xml", document),
        ZipEntry::new("word/footer1.xml", footer_xml()),
        ZipEntry::new("word/_rels/document.xml.rels", document_rels_docx()),
        ZipEntry::new("word/styles.xml", styles_docx()),
    ];
    crate::build_zip(&entries)
}

pub fn render_mod002_xlsx(input: &Mod002DossierReportInput) -> Result<Vec<u8>, ReportError> {
    validate_input(input)?;
    let mut rows = row(1, text_cell(0, 1, "BÁO CÁO XÁC NHẬN GIÁ TRỊ SỬ DỤNG"))
        + &row(
            2,
            text_cell(0, 2, &input.dossier_code) + &text_cell(1, 2, &input.title),
        );
    rows.push_str(&row(
        4,
        text_cell(0, 4, "Chuẩn")
            + &text_cell(1, 4, "Phiên bản")
            + &text_cell(2, 4, "Kết luận")
            + &text_cell(3, 4, "Cảnh báo"),
    ));
    for (offset, study) in input.studies.iter().enumerate() {
        let row_no = offset + 5;
        rows.push_str(&row(
            row_no,
            text_cell(0, row_no, &study.protocol_code)
                + &text_cell(1, row_no, &study.protocol_version)
                + &text_cell(2, row_no, &study.verdict)
                + &text_cell(3, row_no, study.warning.as_deref().unwrap_or("")),
        ));
    }
    let sheet = worksheet(rows, Some("A1:D1"));
    xlsx_package(vec![("Tổng hợp XNGTSD".to_owned(), sheet)])
}

pub fn build_mod002_zip_bundle(
    input: &Mod002DossierReportInput,
    attachments: &[ZipEntry],
) -> Result<(Vec<u8>, String), ReportError> {
    validate_input(input)?;
    let mut entries = attachments.to_vec();
    entries.push(ZipEntry::new(
        "mod002_dossier.docx",
        render_mod002_docx(input)?,
    ));
    entries.push(ZipEntry::new(
        "mod002_dossier.xlsx",
        render_mod002_xlsx(input)?,
    ));
    build_zip_with_manifest(&entries)
}

fn validate_input(input: &Mod002DossierReportInput) -> Result<(), ReportError> {
    for value in [
        &input.dossier_code,
        &input.title,
        &input.template_type,
        &input.status,
        &input.overall_verdict,
        &input.organization_name,
        &input.department_name,
    ] {
        if contains_pii(value) {
            return Err(ReportError::ZeroPiiViolation(
                "organizational field contains PII".to_owned(),
            ));
        }
    }
    if input.status == "LOCKED" && input.integrity_hash.as_deref().is_none() {
        return Err(ReportError::InvalidInput(
            "LOCKED report requires integrity hash".to_owned(),
        ));
    }
    Ok(())
}

pub(crate) fn contains_pii(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if lower.contains('@')
        || lower.contains("p|")
        || lower.contains("pid|")
        || lower.contains("bệnh nhân:")
    {
        return true;
    }
    if value
        .split(|c: char| !c.is_ascii_digit())
        .any(|run| run.len() >= 10)
    {
        return true;
    }
    let bytes = value.as_bytes();
    for start in 0..bytes.len() {
        let is_vn = bytes[start] == b'0'
            || (bytes[start] == b'+' && bytes.get(start + 1..start + 3) == Some(b"84"));
        if !is_vn || (start > 0 && bytes[start - 1].is_ascii_alphanumeric()) {
            continue;
        }
        let mut digits = Vec::with_capacity(12);
        let mut idx = if bytes[start] == b'+' {
            start + 1
        } else {
            start
        };
        let mut sep = 0u8;
        while idx < bytes.len() && digits.len() < 12 {
            let b = bytes[idx];
            if b.is_ascii_digit() {
                digits.push(b);
                sep = 0;
            } else if matches!(b, b'-' | b'.' | b' ') && sep == 0 && !digits.is_empty() {
                sep = 1;
            } else {
                break;
            }
            idx += 1;
        }
        let local_vn = digits.len() == 10
            && digits[0] == b'0'
            && matches!(digits[1], b'3' | b'5' | b'7' | b'8' | b'9');
        let intl_vn = digits.len() == 11
            && digits[0] == b'8'
            && digits[1] == b'4'
            && matches!(digits[2], b'3' | b'5' | b'7' | b'8' | b'9');
        if local_vn || intl_vn {
            return true;
        }
    }
    false
}

fn paragraph(value: &str, bold: bool) -> String {
    let rpr = if bold { "<w:rPr><w:b/></w:rPr>" } else { "" };
    format!(
        "<w:p><w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
        xml_escape(value)
    )
}

fn content_types_docx() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/></Types>"#.to_owned()
}
fn root_rels_docx() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()
}
fn document_rels_docx() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdFooter" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/><Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#.to_owned()
}
fn styles_docx() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:cs="Times New Roman"/><w:lang w:val="vi-VN"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#.to_owned()
}
fn footer_xml() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:r><w:t>VIETQORA · Báo cáo kiểm soát</w:t></w:r></w:p></w:ftr>"#.to_owned()
}
