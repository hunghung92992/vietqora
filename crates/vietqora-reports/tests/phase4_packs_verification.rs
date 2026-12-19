use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

use vietqora_reports::{
    AnnualPlanItem, BiClusterSummary, CapaSummary, EqaSummary, EquipmentSummary,
    InventoryFefoSummary, IqcSigmaSummary, ManagementReviewInput, MonthlyCalendarEvent,
    MonthlyCalendarInput, MultiLabRow, QualityAnnualPlanInput, ReportError,
    ValidationLisAlertsSummary, build_management_review_zip, read_zip_map, render_annual_plan_docx,
    render_annual_plan_xlsx, render_management_review_docx, render_management_review_xlsx,
    render_monthly_calendar_docx,
};

fn review(financial: bool) -> ManagementReviewInput {
    ManagementReviewInput {
        organization_name: "Cơ sở y tế kiểm thử".to_owned(),
        department_name: "Khoa xét nghiệm".to_owned(),
        period_label: "Quý I/2026".to_owned(),
        sop_footer_code: "XN.QTQL.016-BM.01".to_owned(),
        prepared_by: "QA nội bộ".to_owned(),
        locked_sha256: None,
        include_financial: financial,
        iqc_sigma: IqcSigmaSummary {
            pass_rate_pct: 97.5,
            processes_ge_6_sigma: 2,
            processes_3_to_6_sigma: 3,
            processes_lt_3_sigma: 1,
            hard_lock_count: 2,
            excluded_points: 4,
        },
        eqa: EqaSummary {
            valid_rounds: 4,
            pass_rate_pct: 95.0,
            deviations_requiring_capa: 1,
        },
        capa: CapaSummary {
            open_count: 3,
            overdue_count: 1,
            closed_on_time_pct: 90.0,
        },
        equipment: EquipmentSummary {
            active_count: 5,
            uptime_pct: 99.0,
            overdue_calibration_count: 0,
        },
        inventory_fefo: InventoryFefoSummary {
            expiring_lots: 2,
            waste_rate_pct: 1.5,
            inventory_value_vnd: Some(1_000_000),
            waste_cost_vnd: Some(20_000),
            procurement_spend_vnd: Some(500_000),
        },
        validation_lis_alerts: ValidationLisAlertsSummary {
            xngtsd_coverage_pct: 88.0,
            lis_disconnect_over_5m: 1,
            alert_sla_on_time_pct: 93.0,
        },
        bi_clusters: vec![BiClusterSummary {
            cluster_label: "Cụm 5 Đào tạo Liên tục CME".to_owned(),
            items: vec!["Đào tạo và xác nhận đọc".to_owned()],
        }],
        multi_lab_rows: Some(vec![MultiLabRow {
            lab_label: "Lab A".to_owned(),
            pass_rate_pct: 98.0,
            alert_count: 1,
        }]),
        is_super_admin: true,
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_owned()).unwrap_or_default()
}

fn entries(bytes: Vec<u8>) -> BTreeMap<String, Vec<u8>> {
    read_zip_map(&bytes).unwrap_or_default()
}

#[test]
fn management_review_outputs_are_valid_and_manifested() {
    let input = review(false);
    let docx = entries(render_management_review_docx(&input).expect("DOCX"));
    let document = text(&docx["word/document.xml"]);
    assert!(document.contains("BẢN NHÁP — CHƯA CHỐT KỲ"));
    assert!(document.contains("Người lập báo cáo: QA nội bộ"));
    assert!(document.contains("<w:tblBorders>"));
    assert!(document.find("footerReference").unwrap() < document.find("pgSz").unwrap());
    assert!(document.find("pgSz").unwrap() < document.find("pgMar").unwrap());
    let xlsx = entries(render_management_review_xlsx(&input).expect("XLSX"));
    for idx in 1..=5 {
        let sheet = text(&xlsx[&format!("xl/worksheets/sheet{idx}.xml")]);
        assert!(
            sheet.starts_with("<?xml")
                && sheet.contains("<worksheet")
                && sheet.ends_with("</worksheet>"),
            "sheet{idx} invalid"
        );
    }
    assert!(text(&xlsx["xl/worksheets/sheet5.xml"]).contains("Lab A"));
    let mut locked = input.clone();
    locked.locked_sha256 = Some("a".repeat(64));
    let locked_doc = text(
        &entries(render_management_review_docx(&locked).expect("locked"))["word/document.xml"],
    );
    assert!(locked_doc.contains(&format!("ĐÃ CHỐT BẤT BIẾN · SHA-256: {}", "a".repeat(64))));
    let (zip, pack_sha) = build_management_review_zip(&input).expect("pack");
    assert_eq!(pack_sha.len(), 64);
    let packed = entries(zip);
    for path in [
        "management_review.docx",
        "management_review.xlsx",
        "summary_canonical.json",
        "manifest_sha256.txt",
    ] {
        assert!(packed.contains_key(path));
    }
    let manifest = text(&packed["manifest_sha256.txt"]);
    for path in [
        "management_review.docx",
        "management_review.xlsx",
        "summary_canonical.json",
    ] {
        let expected = hex::encode(Sha256::digest(&packed[path]));
        assert!(manifest.contains(&format!("{expected}  {path}\n")));
    }
}

#[test]
fn financial_flag_removes_all_financial_fields() {
    let mut hidden = review(false);
    hidden.is_super_admin = false;
    let docx = entries(render_management_review_docx(&hidden).expect("DOCX"));
    let xlsx = entries(render_management_review_xlsx(&hidden).expect("XLSX"));
    let (zip, _) = build_management_review_zip(&hidden).expect("pack");
    let packed = entries(zip);
    for bytes in [
        docx["word/document.xml"].as_slice(),
        xlsx["xl/worksheets/sheet3.xml"].as_slice(),
        xlsx["xl/worksheets/sheet5.xml"].as_slice(),
        packed["summary_canonical.json"].as_slice(),
    ] {
        let value = text(bytes);
        for forbidden in [
            "1000000",
            "500000",
            "20000",
            "inventory_value_vnd",
            "Chi phí mua sắm",
            "Lab A",
            "multi_lab_rows",
        ] {
            assert!(!value.contains(forbidden), "leaked {forbidden}");
        }
    }
    let visible = review(true);
    let docx = entries(render_management_review_docx(&visible).expect("DOCX"));
    assert!(text(&docx["word/document.xml"]).contains("1000000 VND"));
}

#[test]
fn pii_nonfinite_and_formula_text_are_rejected_or_escaped() {
    let mut pii = review(false);
    pii.department_name = "PID|patient".to_owned();
    assert!(matches!(
        render_management_review_docx(&pii),
        Err(ReportError::ZeroPiiViolation(_))
    ));
    let mut nonfinite = review(false);
    nonfinite.iqc_sigma.pass_rate_pct = f64::NAN;
    assert!(matches!(
        render_management_review_xlsx(&nonfinite),
        Err(ReportError::InvalidInput(_))
    ));
    let mut formula = review(false);
    formula.organization_name = "=SUM(A1)".to_owned();
    formula.department_name = "+CMD".to_owned();
    let xml = text(
        &entries(render_management_review_xlsx(&formula).expect("escaped XLSX"))["xl/worksheets/sheet1.xml"],
    );
    assert!(xml.contains("&apos;=SUM(A1)"));
    assert!(xml.contains("&apos;+CMD"));
}

fn annual() -> QualityAnnualPlanInput {
    QualityAnnualPlanInput {
        organization_name: "Cơ sở y tế kiểm thử".to_owned(),
        department_name: "Khoa xét nghiệm".to_owned(),
        plan_year: 2026,
        title: "Kế hoạch chất lượng 12 tháng".to_owned(),
        sop_footer_code: "SOP-015".to_owned(),
        status_label: "DỰ THẢO".to_owned(),
        locked_sha256: None,
        items: vec![AnnualPlanItem {
            item_label: "Đánh giá nội kiểm".to_owned(),
            module_label: "MOD-003".to_owned(),
            owner: "QA".to_owned(),
            months: vec![1, 4, 7, 10],
            progress_pct: 25,
            status: "Đang thực hiện".to_owned(),
        }],
    }
}

#[test]
fn annual_plan_has_twelve_month_matrix_and_validates_ranges() {
    let mut input = annual();
    let docx = entries(render_annual_plan_docx(&input).expect("annual DOCX"));
    let draft_doc = text(&docx["word/document.xml"]);
    assert!(draft_doc.contains("Năm kế hoạch: 2026"));
    assert!(draft_doc.contains("BẢN NHÁP — CHƯA CHỐT KẾ HOẠCH"));
    input.locked_sha256 = Some("b".repeat(64));
    let locked_doc = text(
        &entries(render_annual_plan_docx(&input).expect("locked annual"))["word/document.xml"],
    );
    assert!(locked_doc.contains(&format!("ĐÃ CHỐT BẤT BIẾN · SHA-256: {}", "b".repeat(64))));
    let mut bad_hash = input.clone();
    bad_hash.locked_sha256 = Some("B".repeat(64));
    assert!(matches!(
        render_annual_plan_docx(&bad_hash),
        Err(ReportError::InvalidInput(_))
    ));
    let xlsx = entries(render_annual_plan_xlsx(&input).expect("annual XLSX"));
    let sheet = text(&xlsx["xl/worksheets/sheet1.xml"]);
    for month in 1..=12 {
        assert!(sheet.contains(&format!("T{month}")));
    }
    let mut invalid = input.clone();
    invalid.items[0].months = vec![13];
    assert!(matches!(
        render_annual_plan_xlsx(&invalid),
        Err(ReportError::InvalidInput(_))
    ));
    invalid.items[0].months = vec![1];
    invalid.items[0].progress_pct = 101;
    assert!(matches!(
        render_annual_plan_docx(&invalid),
        Err(ReportError::InvalidInput(_))
    ));
}

#[test]
fn monthly_calendar_validates_month_and_handover_pii() {
    let input = MonthlyCalendarInput {
        organization_name: "Cơ sở y tế kiểm thử".to_owned(),
        department_name: "Khoa xét nghiệm".to_owned(),
        year: 2026,
        month: 3,
        sop_footer_code: "SOP-015".to_owned(),
        events: vec![MonthlyCalendarEvent {
            event_label: "Kiểm chuẩn thiết bị".to_owned(),
            event_date: "2026-03-04".to_owned(),
            owner: "KTV".to_owned(),
            status: "Đã lập lịch".to_owned(),
        }],
        open_handover_notes: vec!["Theo dõi máy số 2".to_owned()],
    };
    let docx = entries(render_monthly_calendar_docx(&input).expect("calendar DOCX"));
    assert!(text(&docx["word/document.xml"]).contains("LỊCH THÁNG 3/2026"));
    let mut invalid = input.clone();
    invalid.month = 13;
    assert!(matches!(
        render_monthly_calendar_docx(&invalid),
        Err(ReportError::InvalidInput(_))
    ));
    invalid.month = 3;
    invalid.open_handover_notes = vec!["PID|patient".to_owned()];
    assert!(matches!(
        render_monthly_calendar_docx(&invalid),
        Err(ReportError::ZeroPiiViolation(_))
    ));
}
