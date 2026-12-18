use std::collections::BTreeMap;

use vietqora_calc_engine::iso2429::score_cabinet;
use vietqora_reports::{
    Iso2429ExcelInput, Mod002DossierReportInput, Mod002StudySummary, ReportError, ZipEntry,
    build_iso2429_12folder_zip, build_mod002_zip_bundle, build_zip, render_iso2429_xlsx,
    render_mod002_docx, render_mod002_xlsx,
};

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn parse_zip(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    assert!(bytes.len() >= 22);
    let eocd = bytes.len() - 22;
    assert_eq!(&bytes[eocd..eocd + 4], b"PK\x05\x06");
    let count = usize::from(u16_at(bytes, eocd + 10));
    let central_size = u32_at(bytes, eocd + 12) as usize;
    let central_offset = u32_at(bytes, eocd + 16) as usize;
    assert_eq!(central_offset + central_size, eocd);
    let mut position = central_offset;
    let mut result = BTreeMap::new();
    for _ in 0..count {
        assert_eq!(&bytes[position..position + 4], b"PK\x01\x02");
        assert_eq!(u16_at(bytes, position + 10), 0);
        assert_eq!(u16_at(bytes, position + 14), 0x5C21);
        let expected_crc = u32_at(bytes, position + 16);
        let size = u32_at(bytes, position + 24) as usize;
        let name_len = u16_at(bytes, position + 28) as usize;
        let extra_len = u16_at(bytes, position + 30) as usize;
        let comment_len = u16_at(bytes, position + 32) as usize;
        let local_offset = u32_at(bytes, position + 42) as usize;
        let name = String::from_utf8(bytes[position + 46..position + 46 + name_len].to_vec())
            .expect("test ZIP names are UTF-8");
        assert_eq!(&bytes[local_offset..local_offset + 4], b"PK\x03\x04");
        assert_eq!(u16_at(bytes, local_offset + 8), 0);
        assert_eq!(u16_at(bytes, local_offset + 12), 0x5C21);
        let local_name_len = u16_at(bytes, local_offset + 26) as usize;
        let local_extra_len = u16_at(bytes, local_offset + 28) as usize;
        assert_eq!(local_name_len, name_len);
        let data_start = local_offset + 30 + local_name_len + local_extra_len;
        let data = bytes[data_start..data_start + size].to_vec();
        assert_eq!(crc32(&data), expected_crc);
        result.insert(name, data);
        position += 46 + name_len + extra_len + comment_len;
    }
    assert_eq!(position, eocd);
    result
}

fn mod002(status: &str, hash: Option<&str>) -> Mod002DossierReportInput {
    Mod002DossierReportInput {
        dossier_code: "XNGTSD-2026-001".to_owned(),
        title: "Xác nhận giá trị sử dụng".to_owned(),
        template_type: "METHOD".to_owned(),
        status: status.to_owned(),
        overall_verdict: "PASS".to_owned(),
        organization_name: "Cơ sở y tế kiểm thử".to_owned(),
        department_name: "Khoa xét nghiệm".to_owned(),
        integrity_hash: hash.map(str::to_owned),
        locked_at: hash.map(|_| "2026-01-01".to_owned()),
        studies: vec![Mod002StudySummary {
            protocol_code: "EP15".to_owned(),
            protocol_version: "A3".to_owned(),
            verdict: "PASS".to_owned(),
            warning: None,
        }],
    }
}

#[test]
fn mod002_outputs_are_valid_and_show_lifecycle_banner() {
    let draft = parse_zip(&render_mod002_docx(&mod002("DRAFT", None)).expect("draft DOCX"));
    let draft_xml = String::from_utf8(draft["word/document.xml"].clone()).expect("document XML");
    assert!(draft_xml.contains("BẢN NHÁP — CHƯA CHỐT"));
    assert!(
        draft_xml.find("footerReference").expect("footer") < draft_xml.find("pgSz").expect("size")
    );
    assert!(draft_xml.find("pgSz").expect("size") < draft_xml.find("pgMar").expect("margin"));
    assert!(
        String::from_utf8(draft["word/styles.xml"].clone())
            .expect("styles")
            .contains("Times New Roman")
    );

    let locked = parse_zip(
        &render_mod002_docx(&mod002("LOCKED", Some(&"a".repeat(64)))).expect("locked DOCX"),
    );
    let locked_xml = String::from_utf8(locked["word/document.xml"].clone()).expect("document XML");
    assert!(locked_xml.contains("ĐÃ CHỐT BẤT BIẾN"));
    let xlsx = parse_zip(&render_mod002_xlsx(&mod002("DRAFT", None)).expect("XLSX"));
    assert!(xlsx.contains_key("xl/workbook.xml"));
    let sheet1 = String::from_utf8(xlsx["xl/worksheets/sheet1.xml"].clone()).expect("sheet1 XML");
    assert!(sheet1.contains(r#"<sheetData><row r="1"><c r="A1""#));
    assert!(sheet1.contains(r#"<row r="4"><c r="A4""#));

    let mut standard_title = mod002("DRAFT", None);
    standard_title.title = "XNGTSD-2026-001 ISO 15189:2022 & QĐ 2429/QĐ-BYT".to_owned();
    assert!(render_mod002_docx(&standard_title).is_ok());

    let mut formula_warning = mod002("DRAFT", None);
    formula_warning.studies[0].warning = Some("=CMD()".to_owned());
    let escaped_xlsx = parse_zip(&render_mod002_xlsx(&formula_warning).expect("escaped XLSX"));
    let escaped_xml =
        String::from_utf8(escaped_xlsx["xl/worksheets/sheet1.xml"].clone()).expect("sheet1");
    assert!(escaped_xml.contains("&apos;=CMD()"));
}

#[test]
fn mod002_bundle_manifest_matches_entries() {
    let (zip, manifest) = build_mod002_zip_bundle(
        &mod002("DRAFT", None),
        &[ZipEntry::new("attachments/note.txt", b"evidence".to_vec())],
    )
    .expect("bundle");
    let entries = parse_zip(&zip);
    let manifest_bytes = entries.get("manifest_sha256.txt").expect("manifest");
    assert_eq!(
        String::from_utf8(manifest_bytes.clone()).expect("manifest UTF-8"),
        manifest
    );
    assert!(entries.contains_key("mod002_dossier.docx"));
    assert!(entries.contains_key("mod002_dossier.xlsx"));
}

#[test]
fn iso2429_has_sixteen_sheets_and_expected_formulas() {
    let input = Iso2429ExcelInput {
        lab_name: "Khoa xét nghiệm".to_owned(),
        fiscal_year: 2026,
        exported_at: "2026-01-01".to_owned(),
        ..Iso2429ExcelInput::default()
    };
    let entries = parse_zip(&render_iso2429_xlsx(&input).expect("2429 XLSX"));
    let workbook = String::from_utf8(entries["xl/workbook.xml"].clone()).expect("workbook XML");
    assert_eq!(workbook.matches("<sheet ").count(), 16);
    for name in [
        "HOME",
        "Hướng dẫn",
        "Thông tin PXN",
        "Tổng kết",
        "Chương 1",
        "Chương 12",
    ] {
        assert!(workbook.contains(&format!("name=\"{name}\"")));
    }
    let summary =
        String::from_utf8(entries["xl/worksheets/sheet4.xml"].clone()).expect("summary XML");
    assert!(summary.contains("SUM(C4:C15)"));
    assert!(summary.contains("SUMPRODUCT"));
    assert!(summary.contains("H8:H200,1"));
    assert!(summary.contains("IF(F16&lt;20"));
    assert!(summary.contains("268"));

    let mut pii_input = input.clone();
    pii_input.inspector_name = "Liên hệ 090-123-4567".to_owned();
    assert!(matches!(
        render_iso2429_xlsx(&pii_input),
        Err(ReportError::ZeroPiiViolation(_))
    ));
}

#[test]
fn iso2429_folder_bundle_and_traversal_guard() {
    let input = Iso2429ExcelInput::default();
    let score = score_cabinet(&[]).expect("empty evaluation is valid baseline");
    let (zip, manifest) = build_iso2429_12folder_zip(&input, &score, &[]).expect("folder bundle");
    let entries = parse_zip(&zip);
    assert_eq!(
        manifest,
        String::from_utf8(entries["manifest_sha256.txt"].clone()).expect("manifest")
    );
    for chapter in 1..=12 {
        assert!(entries.contains_key(&format!("Chuong_{chapter:02}/README.txt")));
    }
    assert!(matches!(
        build_zip(&[ZipEntry::new("../etc/passwd", b"x".to_vec())]),
        Err(ReportError::ZipBuildError(_))
    ));
}
