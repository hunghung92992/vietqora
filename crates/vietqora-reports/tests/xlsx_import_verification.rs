mod xlsx_import_helpers;

use vietqora_calc_engine::iso2429::{CriterionEvalInput, CriterionStatus, score_cabinet};
use vietqora_reports::{
    Iso2429ExcelInput, ReportError, ZipEntry, build_zip, parse_and_validate_iso2429_xlsx,
    read_xlsx_entries, render_iso2429_16sheet_xlsx,
};
use xlsx_import_helpers::{build_mixed_input, build_zip_custom};

#[test]
fn test1_store_roundtrip_all_statuses_stars_subitems_and_rejects_under_50_mp() {
    let input = build_mixed_input();
    let expected = score_cabinet(
        &input
            .criteria
            .iter()
            .map(|r| CriterionEvalInput {
                criterion_code: r.criterion_code.clone(),
                status: r.status,
                sub_items: r.sub_items.clone(),
                note: r.comment.clone().or_else(|| r.evidence_note.clone()),
            })
            .collect::<Vec<_>>(),
    )
    .expect("score");
    let bytes = render_iso2429_16sheet_xlsx(&input).expect("render");
    let report = parse_and_validate_iso2429_xlsx(&bytes).expect("import");
    assert_eq!(report.total_points, expected.earned);
    assert_eq!(report.max_points, expected.applied_max);
    assert_eq!(report.percentage, expected.percentage);
    assert_eq!(report.quality_level, expected.final_level);
    assert_eq!(report.missing_star1_codes.len(), 1);
    assert_eq!(report.missing_star3_codes.len(), 1);
    assert_eq!(
        report.missing_star1_codes,
        expected.star_gate_trace.missing_star1_codes
    );
    assert_eq!(
        report.missing_star3_codes,
        expected.star_gate_trace.missing_star3_codes
    );
    let mp_item = report
        .criteria
        .iter()
        .find(|c| c.status == CriterionStatus::MotPhan)
        .expect("has MP");
    assert!(mp_item.sub_items.iter().any(|s| s.passed));
    assert!(mp_item.sub_items.iter().any(|s| !s.passed));

    let mut invalid_mp = input;
    let target = invalid_mp
        .criteria
        .iter_mut()
        .find(|c| c.status == CriterionStatus::MotPhan && c.sub_items.len() >= 3)
        .expect("has >=3 sub_items MP");
    for (i, sub) in target.sub_items.iter_mut().enumerate() {
        sub.passed = i == 0;
    }
    let bad_bytes = render_iso2429_16sheet_xlsx(&invalid_mp).expect("render bad mp");
    assert!(parse_and_validate_iso2429_xlsx(&bad_bytes).is_err());
}

#[test]
fn test2_deflate_method8_fixed_and_dynamic_huffman_roundtrip() {
    let input = build_mixed_input();
    let store_bytes = render_iso2429_16sheet_xlsx(&input).expect("render");
    let expected = parse_and_validate_iso2429_xlsx(&store_bytes).expect("store");
    let entries = read_xlsx_entries(&store_bytes).expect("entries");
    let deflated = build_zip_custom(
        entries
            .into_iter()
            .enumerate()
            .map(|(idx, (k, v))| (k, v, if idx % 2 == 0 { 8 } else { 9 }, None))
            .collect(),
    );
    let report = parse_and_validate_iso2429_xlsx(&deflated).expect("deflate import");
    assert_eq!(report.total_points, expected.total_points);
    assert_eq!(report.max_points, expected.max_points);
    assert_eq!(report.quality_level, expected.quality_level);
    assert_eq!(report.missing_star1_codes, expected.missing_star1_codes);
    assert_eq!(report.missing_star3_codes, expected.missing_star3_codes);
}

#[test]
fn test3_rejects_xxe_doctype_and_entity() {
    let bytes = render_iso2429_16sheet_xlsx(&Iso2429ExcelInput::default()).expect("render");
    let mut entries = read_xlsx_entries(&bytes).expect("read");
    entries.insert(
        "xl/worksheets/sheet5.xml".to_owned(),
        b"<!DOCTYPE foo [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]>".to_vec(),
    );
    let altered = build_zip(
        &entries
            .into_iter()
            .map(|(p, d)| ZipEntry::new(p, d))
            .collect::<Vec<_>>(),
    )
    .expect("zip");
    assert!(matches!(
        parse_and_validate_iso2429_xlsx(&altered),
        Err(ReportError::UnsafeXml)
    ));
}

#[test]
fn test4_rejects_zip_bomb_path_traversal_bad_crc_and_duplicate_entries() {
    let bad_path = build_zip_custom(vec![("../evil.xml".into(), b"x".to_vec(), 0, None)]);
    assert!(matches!(
        read_xlsx_entries(&bad_path),
        Err(ReportError::UnsafeZipPath(_))
    ));
    let dup = build_zip_custom(vec![
        ("a.xml".into(), b"x".to_vec(), 0, None),
        ("a.xml".into(), b"y".to_vec(), 0, None),
    ]);
    assert!(matches!(
        read_xlsx_entries(&dup),
        Err(ReportError::DuplicateZipEntry(_))
    ));
    let bad_crc = build_zip_custom(vec![(
        "a.xml".into(),
        b"hello".to_vec(),
        0,
        Some(0xDEAD_BEEF),
    )]);
    assert!(matches!(
        read_xlsx_entries(&bad_crc),
        Err(ReportError::ZipCrcMismatch(_))
    ));
    let bomb = build_zip_custom(vec![(
        "bomb.xml".into(),
        vec![b'A'; 4 * 1024 * 1024 + 16],
        8,
        None,
    )]);
    assert!(matches!(
        read_xlsx_entries(&bomb),
        Err(ReportError::ZipBombLimitExceeded)
    ));
}

#[test]
fn test5_rejects_formula_injection_and_zero_pii_in_cells_and_metadata() {
    let base = render_iso2429_16sheet_xlsx(&build_mixed_input()).expect("render");
    let mut entries = read_xlsx_entries(&base).expect("entries");
    let s5 = String::from_utf8(entries["xl/worksheets/sheet5.xml"].clone()).expect("utf8");
    let target =
        "<c r=\"F8\" t=\"inlineStr\"><is><t xml:space=\"preserve\">Đánh giá chuẩn 1.1</t></is></c>";
    assert!(s5.contains(target), "expected F8 cell in sheet5.xml");
    entries.insert(
        "xl/worksheets/sheet5.xml".to_owned(),
        s5.replacen(
            target,
            "<c r=\"F8\"><f>HYPERLINK(\"http://evil\")</f><v>OK</v></c>",
            1,
        )
        .into_bytes(),
    );
    let with_f = build_zip(
        &entries
            .into_iter()
            .map(|(p, d)| ZipEntry::new(p, d))
            .collect::<Vec<_>>(),
    )
    .expect("zip");
    assert!(matches!(
        parse_and_validate_iso2429_xlsx(&with_f),
        Err(ReportError::FormulaInjection)
    ));

    let mut text_inj = read_xlsx_entries(&base).expect("entries");
    let s5_b = String::from_utf8(text_inj["xl/worksheets/sheet5.xml"].clone()).expect("utf8");
    text_inj.insert(
        "xl/worksheets/sheet5.xml".to_owned(),
        s5_b.replacen("Đánh giá chuẩn 1.1", "=CMD|' /C calc'!A0", 1)
            .into_bytes(),
    );
    let with_eq = build_zip(
        &text_inj
            .into_iter()
            .map(|(p, d)| ZipEntry::new(p, d))
            .collect::<Vec<_>>(),
    )
    .expect("zip");
    assert!(parse_and_validate_iso2429_xlsx(&with_eq).is_err());

    let mut pii_note = build_mixed_input();
    pii_note.criteria[0].comment = Some("Liên hệ 0912345678".to_owned());
    assert!(matches!(
        render_iso2429_16sheet_xlsx(&pii_note),
        Err(ReportError::ZeroPiiViolation(_))
    ));

    let mut pii_entries = read_xlsx_entries(&base).expect("entries");
    let s3 = String::from_utf8(pii_entries["xl/worksheets/sheet3.xml"].clone()).expect("utf8");
    pii_entries.insert(
        "xl/worksheets/sheet3.xml".to_owned(),
        s3.replacen("Trưởng nhóm Đánh giá", "SĐT 0912345678", 1)
            .into_bytes(),
    );
    let with_pii = build_zip(
        &pii_entries
            .into_iter()
            .map(|(p, d)| ZipEntry::new(p, d))
            .collect::<Vec<_>>(),
    )
    .expect("zip");
    assert!(parse_and_validate_iso2429_xlsx(&with_pii).is_err());
}
