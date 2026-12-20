//! Add the immutable lock banner to management-review XLSX packages.
#![forbid(unsafe_code)]

use vietqora_reports::ReportError;

pub(super) fn patch_xlsx_lock_banner(bytes: &[u8], sha: &str) -> Result<Vec<u8>, ReportError> {
    let mut files = vietqora_reports::read_zip_map(bytes)?;
    let sheet = files
        .get_mut("xl/worksheets/sheet1.xml")
        .ok_or_else(|| ReportError::InvalidInput("missing management review worksheet".into()))?;
    let mut xml = String::from_utf8(sheet.clone())
        .map_err(|_| ReportError::InvalidInput("invalid worksheet XML".into()))?;
    let row = format!(
        "<row r=\"4\"><c r=\"A4\" t=\"inlineStr\"><is><t>{}</t></is></c></row>",
        vietqora_reports::xml_escape(&format!("ĐÃ CHỐT BẤT BIẾN · SHA-256: {sha}"))
    );
    let position = xml
        .find("<row r=\"5\"")
        .or_else(|| xml.find("</sheetData>"))
        .ok_or_else(|| ReportError::InvalidInput("missing worksheet data".into()))?;
    xml.insert_str(position, &row);
    *sheet = xml.into_bytes();
    let entries = files
        .into_iter()
        .map(|(path, data)| vietqora_reports::ZipEntry::new(path, data))
        .collect::<Vec<_>>();
    vietqora_reports::build_zip(&entries)
}

pub(super) fn patch_review_zip(bytes: &[u8], sha: &str) -> Result<Vec<u8>, ReportError> {
    let mut files = vietqora_reports::read_zip_map(bytes)?;
    let workbook = files
        .get("management_review.xlsx")
        .ok_or_else(|| ReportError::InvalidInput("missing review workbook".into()))?;
    let patched = patch_xlsx_lock_banner(workbook, sha)?;
    files.insert("management_review.xlsx".into(), patched);
    files.remove("manifest_sha256.txt");
    let entries = files
        .into_iter()
        .map(|(path, data)| vietqora_reports::ZipEntry::new(path, data))
        .collect::<Vec<_>>();
    vietqora_reports::build_zip_with_manifest(&entries).map(|bundle| bundle.0)
}
