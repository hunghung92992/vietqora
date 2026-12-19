use sha2::{Digest, Sha256};
use vietqora_reports::{
    ExtractedPage, ReportError, SopChunkOptions, chunk_sop_pages, extract_docx_pages,
    extract_pdf_pages, redact_sop_pii, render_mod002_docx, rrf_fuse,
};

fn dossier() -> vietqora_reports::Mod002DossierReportInput {
    vietqora_reports::Mod002DossierReportInput {
        dossier_code: "XNGTSD-2026-001".to_owned(),
        title: "Xác nhận giá trị sử dụng".to_owned(),
        template_type: "METHOD".to_owned(),
        status: "DRAFT".to_owned(),
        overall_verdict: "PASS".to_owned(),
        organization_name: "Cơ sở y tế kiểm thử".to_owned(),
        department_name: "Khoa xét nghiệm".to_owned(),
        integrity_hash: None,
        locked_at: None,
        studies: vec![vietqora_reports::Mod002StudySummary {
            protocol_code: "EP15".to_owned(),
            protocol_version: "A3".to_owned(),
            verdict: "PASS".to_owned(),
            warning: Some("Số liệu bảng: 12,5 mmol/L".to_owned()),
        }],
    }
}

fn zip_single(path: &str, body: &[u8]) -> Vec<u8> {
    vietqora_reports::build_zip(&[vietqora_reports::ZipEntry::new(path, body.to_vec())])
        .expect("test ZIP")
}

fn zlib_stored(body: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01, 0x01];
    let len = u16::try_from(body.len()).expect("small test stream");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(body);
    let hasher = crc32fast_test(body);
    out.extend_from_slice(&hasher.to_be_bytes());
    out
}

fn crc32fast_test(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}

fn pdf_object(stream: &[u8], flate: bool, page: usize) -> Vec<u8> {
    let filter = if flate { " /Filter /FlateDecode" } else { "" };
    let mut output = format!(
        "{page} 0 obj << /Length {}{} >> stream\n",
        stream.len(),
        filter
    )
    .into_bytes();
    output.extend_from_slice(stream);
    output.extend_from_slice(b"\nendstream\nendobj\n");
    output
}

fn two_page_pdf() -> Vec<u8> {
    let page_one = b"BT /F1 12 Tf (Trang mot - noi dung) Tj ET BT ( block hai \\777 ) Tj [ ( va them ) 10 ( chu ) ] TJ ET";
    let page_two_text = b"BT <FEFF00560129006E00680020006800691EC70075> Tj ET";
    let page_two = zlib_stored(page_two_text);
    let mut pdf = b"%PDF-1.4\n".to_vec();
    pdf.extend_from_slice(&pdf_object(page_one, false, 1));
    pdf.extend_from_slice(&pdf_object(&page_two, true, 2));
    pdf
}

#[test]
fn test1_docx_round_trip_keeps_vietnamese_and_table() {
    let pages = extract_docx_pages(&render_mod002_docx(&dossier()).expect("DOCX")).expect("pages");
    let text = pages
        .iter()
        .flat_map(|p| p.blocks.iter())
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(pages.len(), 1);
    assert!(text.contains("Xác nhận giá trị sử dụng"));
    assert!(text.contains("Số liệu bảng: 12,5 mmol/L"));
    assert!(
        pages[0]
            .blocks
            .iter()
            .any(|b| b.is_heading && b.text.contains("Cơ sở y tế kiểm thử"))
    );
    let paged_docx = zip_single(
        "word/document.xml",
        b"<w:document><w:body><w:p><w:r><w:t>Trang 1</w:t><w:br w:type=\"page\"/><w:t>Trang 2</w:t></w:r></w:p></w:body></w:document>",
    );
    let split_pages = extract_docx_pages(&paged_docx).expect("page break");
    assert_eq!(split_pages.len(), 2);
    assert_eq!(split_pages[0].blocks[0].text, "Trang 1");
    assert_eq!(split_pages[1].blocks[0].text, "Trang 2");
}

#[test]
fn test2_pdf_extracts_plain_flate_and_utf16be_pages() {
    let pages = extract_pdf_pages(&two_page_pdf()).expect("PDF pages");
    assert_eq!(pages.len(), 2);
    assert!(pages[0].blocks[0].text.contains("Trang mot"));
    assert!(pages[0].blocks[0].text.contains("block hai"));
    assert!(pages[1].blocks[0].text.contains("Vĩnh hiệu"));
}

#[test]
fn test3_rejects_xxe_zip_path_corrupt_and_bombs() {
    let xxe = zip_single(
        "word/document.xml",
        b"<!DOCTYPE x [<!ENTITY x 'x'>]><w:document/>",
    );
    assert!(matches!(
        extract_docx_pages(&xxe),
        Err(ReportError::UnsafeXml)
    ));
    let mut traversal = zip_single("word/document.xml", b"x");
    let needle = b"word/document.xml";
    let _at = traversal
        .windows(needle.len())
        .position(|w| w == needle)
        .expect("path");
    let replacement = b"../evil.xml______";
    let positions = traversal
        .windows(needle.len())
        .enumerate()
        .filter_map(|(index, window)| (window == needle).then_some(index))
        .collect::<Vec<_>>();
    for position in positions {
        traversal[position..position + replacement.len()].copy_from_slice(replacement);
    }
    assert!(matches!(
        extract_docx_pages(&traversal),
        Err(ReportError::UnsafeZipPath(_))
    ));
    assert!(extract_pdf_pages(b"not a PDF").is_err());
    assert!(matches!(
        extract_pdf_pages(&vec![b'%'; 10 * 1024 * 1024 + 1]),
        Err(ReportError::ZipBombLimitExceeded)
    ));
    let mut direct = b"%PDF-1.4\n".to_vec();
    direct.extend_from_slice(&pdf_object(&vec![b'x'; 4 * 1024 * 1024 + 1], false, 1));
    assert!(matches!(
        extract_pdf_pages(&direct),
        Err(ReportError::ZipBombLimitExceeded)
    ));
}

#[test]
fn test4_chunking_is_deterministic_utf8_safe_and_overlaps() {
    let pages = vec![ExtractedPage {
        page_no: 2,
        blocks: vec![
            vietqora_reports::ExtractedBlock {
                is_heading: true,
                text: "1. Phạm vi".into(),
            },
            vietqora_reports::ExtractedBlock {
                is_heading: false,
                text: "Quy trình xét nghiệm tiếng Việt có dấu. ".repeat(80),
            },
        ],
    }];
    let source = "nguồn SOP tiếng Việt".as_bytes();
    let opts = SopChunkOptions {
        max_chars: 160,
        overlap_chars: 30,
    };
    let first = chunk_sop_pages(&pages, source, opts).expect("chunks");
    let second = chunk_sop_pages(&pages, source, opts).expect("chunks");
    assert_eq!(first, second);
    assert!(first.len() > 1);
    assert_eq!(first[0].page_no, 2);
    assert_eq!(first[0].section_label.as_deref(), Some("1. Phạm vi"));
    assert_eq!(first[0].source_sha256, hex::encode(Sha256::digest(source)));
    assert!(first.windows(2).any(|pair| {
        let left = pair[0].content.chars().rev().take(20).collect::<String>();
        let right = pair[1].content.chars().take(20).collect::<String>();
        left.chars().rev().any(|c| right.contains(c))
    }));
    assert!(
        first
            .iter()
            .all(|chunk| chunk.content.is_char_boundary(chunk.content.len()))
    );
}

#[test]
fn test5_redacts_pii_and_fuses_rrf_deterministically() {
    let input = "SĐT +84912345678, CCCD 079095001234, mail a@b.vn và c@d.vn, PID|1||\nISO 15189:2022 XN.QTQL.016-BM.01 QĐ 2429/QĐ-BYT";
    let (redacted, count) = redact_sop_pii(input);
    assert_eq!(count, 5);
    assert_eq!(redacted.matches("[REDACTED]").count(), 5);
    assert!(!redacted.contains("+[REDACTED]"));
    let unbroken = vec![ExtractedPage {
        page_no: 1,
        blocks: vec![vietqora_reports::ExtractedBlock {
            is_heading: false,
            text: format!(" {}", "Đ".repeat(400)),
        }],
    }];
    let chunks = chunk_sop_pages(
        &unbroken,
        b"u",
        SopChunkOptions {
            max_chars: 100,
            overlap_chars: 20,
        },
    )
    .expect("utf8 no-space chunk");
    assert!(chunks.len() >= 4);
    for preserved in ["ISO 15189:2022", "XN.QTQL.016-BM.01", "QĐ 2429/QĐ-BYT"] {
        assert!(redacted.contains(preserved));
    }
    let scores = rrf_fuse(&["b".into(), "a".into()], &["a".into(), "b".into()], 2);
    assert_eq!(scores[0].id, "a");
    assert!((scores[0].score - (0.30 / 62.0 + 0.70 / 61.0)).abs() < 1e-12);
    assert_eq!(rrf_fuse(&[], &["x".into()], 0), Vec::new());
}
