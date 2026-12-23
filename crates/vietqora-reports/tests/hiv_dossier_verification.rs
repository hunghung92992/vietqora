#![forbid(unsafe_code)]

use vietqora_reports::{
    HIV_TEMPLATES, HivBoxExportRow, HivDossierExportInput, HivEvalExportRow, HivEvidenceExportRow,
    HivStrategyExportRow, ReportError, build_hiv_dossier_zip, render_hiv_dossier_xlsx,
    render_hiv_template_docx,
};

fn sample_input() -> HivDossierExportInput {
    HivDossierExportInput {
        organization_name: "Bệnh viện Đa khoa Minh Họa".to_owned(),
        fiscal_year: 2026,
        cabinet_status: "LOCKED".to_owned(),
        integrity_hash: Some("a".repeat(64)),
        evaluations: vec![HivEvalExportRow {
            drawer_no: 4,
            drawer_title: "Xét nghiệm Khẳng định HIV — Chiến lược III".to_owned(),
            item_code: "4.1".to_owned(),
            item_title: "Cấu hình bộ 3 sinh phẩm Chiến lược III".to_owned(),
            status: "D".to_owned(),
            comment: "=CMD|calc Đạt chuẩn QĐ 2674".to_owned(),
            evidence_count: 2,
        }],
        strategies: vec![HivStrategyExportRow {
            panel_code: "CL3-2026-A".to_owned(),
            status: "ACTIVE".to_owned(),
            effective_from: "2026-01-01".to_owned(),
            sp1: "Determine HIV-1/2 (Sắc ký miễn dịch)".to_owned(),
            sp2: "SD Bioline HIV-1/2 3.0 (Miễn dịch gắn men)".to_owned(),
            sp3: "Vikía HIV 1/2 (Miễn dịch nhanh)".to_owned(),
            algorithm_note: "SP1+ SP2+ SP3+ => Dương tính".to_owned(),
        }],
        evidences: vec![HivEvidenceExportRow {
            drawer_no: 4,
            item_code: "4.1".to_owned(),
            title: "QD_Bo3_SinhPham_2026.pdf".to_owned(),
            scope: "MULTI_YEAR".to_owned(),
            valid_range: "2026+".to_owned(),
            status: "ACTIVE".to_owned(),
            description: "Quyết định ban hành phác đồ CL III".to_owned(),
            sha256: "b".repeat(64),
        }],
        storage_boxes: vec![HivBoxExportRow {
            freezer_code: "TU-AM20-01".to_owned(),
            rack_code: "NGAN-A".to_owned(),
            box_code: "HOP-2026-01".to_owned(),
            temperature_c: "-20.0".to_owned(),
            occupied_slots: 12,
            total_slots: 70,
            status: "ACTIVE".to_owned(),
        }],
    }
}

#[test]
fn all_13_hiv_docx_templates_generate_valid_ooxml_with_org_name() {
    assert_eq!(HIV_TEMPLATES.len(), 13);
    for meta in HIV_TEMPLATES {
        let bytes = render_hiv_template_docx(meta.code, "Bệnh viện Tỉnh X", "KHOA XÉT NGHIỆM")
            .expect("valid docx bytes");
        assert!(
            bytes.starts_with(b"PK\x03\x04"),
            "template {} must be ZIP",
            meta.code
        );
        assert!(
            bytes.len() > 1_000,
            "template {} unexpectedly small",
            meta.code
        );
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("word/document.xml"));
        assert!(text.contains("BỆNH VIỆN TỈNH X") || text.contains("Bệnh viện Tỉnh X"));
    }
    let unknown = render_hiv_template_docx("UNKNOWN", "Lab A", "Khoa XN");
    assert!(matches!(unknown, Err(ReportError::InvalidInput(_))));
}

#[test]
fn hiv_dossier_xlsx_escapes_formula_and_rejects_pii() {
    let input = sample_input();
    let xlsx = render_hiv_dossier_xlsx(&input).expect("xlsx bytes");
    assert!(xlsx.starts_with(b"PK\x03\x04"));
    let raw = String::from_utf8_lossy(&xlsx);
    assert!(raw.contains("xl/workbook.xml"));
    assert!(
        raw.contains("&apos;=CMD|calc") || raw.contains("'=CMD|calc"),
        "formula injection must be apostrophe-escaped"
    );

    let mut pii = sample_input();
    pii.evaluations[0].comment = "Bệnh nhân 0912345678 dương tính".to_owned();
    let rejected = render_hiv_dossier_xlsx(&pii);
    assert!(matches!(rejected, Err(ReportError::ZeroPiiViolation(_))));
}

#[test]
fn hiv_dossier_zip_contains_8_drawers_xlsx_snapshot_and_manifest() {
    let input = sample_input();
    let zip = build_hiv_dossier_zip(&input).expect("zip bytes");
    assert!(zip.starts_with(b"PK\x03\x04"));
    let raw = String::from_utf8_lossy(&zip);
    assert!(raw.contains("hiv_dossier_2026.xlsx"));
    assert!(raw.contains("cabinet_snapshot.json"));
    assert!(raw.contains("manifest_sha256.txt"));
    for prefix in [
        "01_Phap_ly_Tham_dinh/index.txt",
        "02_Tu_van_XN_HIV/index.txt",
        "03_Sang_loc_SP1/index.txt",
        "04_Khang_dinh_Chien_luoc_3/index.txt",
        "05_Quan_ly_Luu_mau_20C/index.txt",
        "06_Nhan_su_Dao_tao/index.txt",
        "07_CSVC_ATSH_Thiet_bi/index.txt",
        "08_IQC_EQA_Bao_cao/index.txt",
    ] {
        assert!(raw.contains(prefix), "missing drawer folder {prefix}");
    }
}
