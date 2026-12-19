use crate::ReportError;
use crate::management_review_types::{
    ManagementReviewInput, canonical_summary, validate_management_review,
};
use crate::ooxml::{number_cell, row, text_cell, worksheet, xlsx_package};

pub fn render_management_review_xlsx(
    input: &ManagementReviewInput,
) -> Result<Vec<u8>, ReportError> {
    validate_management_review(input)?;
    let overview = overview_sheet(input);
    let second = simple_sheet(
        "Nội – Ngoại kiểm",
        &[
            ("EQA đợt hợp lệ", input.eqa.valid_rounds.to_string()),
            ("EQA đạt (%)", input.eqa.pass_rate_pct.to_string()),
            (
                "SKPH cần xử lý",
                input.eqa.deviations_requiring_capa.to_string(),
            ),
            ("IQC đạt (%)", input.iqc_sigma.pass_rate_pct.to_string()),
        ],
    );
    let third = equipment_inventory_sheet(input);
    let fourth = simple_sheet(
        "QLCL XNGTSD 2429",
        &[
            (
                "Độ phủ XNGTSD (%)",
                input.validation_lis_alerts.xngtsd_coverage_pct.to_string(),
            ),
            (
                "Mất LIS > 5 phút",
                input
                    .validation_lis_alerts
                    .lis_disconnect_over_5m
                    .to_string(),
            ),
            (
                "Alert SLA đúng hạn (%)",
                input
                    .validation_lis_alerts
                    .alert_sla_on_time_pct
                    .to_string(),
            ),
        ],
    );
    let fifth = cme_sheet(input);
    let sheets = vec![
        ("1_Tong_Quan_QIs".to_owned(), overview),
        ("2_Noi_Ngoai_Kiem".to_owned(), second),
        ("3_Thiet_Bi_Kho_LIS".to_owned(), third),
        ("4_QLCL_XNGTSD_2429".to_owned(), fourth),
        ("5_Van_Hanh_CME".to_owned(), fifth),
    ];
    let _summary = canonical_summary(input)?;
    xlsx_package(sheets)
}

fn overview_sheet(input: &ManagementReviewInput) -> String {
    let mut rows = row(1, text_cell(0, 1, "GÓI XEM XÉT LÃNH ĐẠO — EXECUTIVE QIs"));
    rows.push_str(&row(
        2,
        text_cell(0, 2, &input.organization_name) + &text_cell(1, 2, &input.department_name),
    ));
    rows.push_str(&row(
        3,
        text_cell(0, 3, "Kỳ báo cáo") + &text_cell(1, 3, &input.period_label),
    ));
    let metrics = [
        ("IQC đạt (%)", input.iqc_sigma.pass_rate_pct),
        ("EQA đạt (%)", input.eqa.pass_rate_pct),
        ("CAPA đóng đúng hạn (%)", input.capa.closed_on_time_pct),
        ("Thiết bị uptime (%)", input.equipment.uptime_pct),
        ("Kho hao hụt FEFO (%)", input.inventory_fefo.waste_rate_pct),
        (
            "Độ phủ XNGTSD (%)",
            input.validation_lis_alerts.xngtsd_coverage_pct,
        ),
        (
            "Alert SLA (%)",
            input.validation_lis_alerts.alert_sla_on_time_pct,
        ),
    ];
    rows.push_str(&row(
        5,
        text_cell(0, 5, "Trụ cột") + &text_cell(1, 5, "Giá trị"),
    ));
    for (offset, (label, value)) in metrics.into_iter().enumerate() {
        let row_no = offset + 6;
        rows.push_str(&row(
            row_no,
            text_cell(0, row_no, label) + &number_cell(1, row_no, value),
        ));
    }
    worksheet(rows, None)
}

fn equipment_inventory_sheet(input: &ManagementReviewInput) -> String {
    let mut rows = row(1, text_cell(0, 1, "THIẾT BỊ · KHO FEFO · LIS"));
    let values = [
        (
            "Thiết bị hoạt động",
            input.equipment.active_count.to_string(),
        ),
        (
            "Thiết bị quá hạn hiệu chuẩn",
            input.equipment.overdue_calibration_count.to_string(),
        ),
        (
            "Lô sắp hết hạn",
            input.inventory_fefo.expiring_lots.to_string(),
        ),
        (
            "Mất kết nối LIS > 5 phút",
            input
                .validation_lis_alerts
                .lis_disconnect_over_5m
                .to_string(),
        ),
    ];
    for (offset, (label, value)) in values.into_iter().enumerate() {
        let row_no = offset + 3;
        rows.push_str(&row(
            row_no,
            text_cell(0, row_no, label) + &text_cell(1, row_no, &value),
        ));
    }
    if input.include_financial {
        let financial = [
            (
                "Giá trị tồn kho (VND)",
                input.inventory_fefo.inventory_value_vnd,
            ),
            ("Chi phí hao hụt (VND)", input.inventory_fefo.waste_cost_vnd),
            (
                "Chi phí mua sắm (VND)",
                input.inventory_fefo.procurement_spend_vnd,
            ),
        ];
        for (offset, (label, value)) in financial.into_iter().enumerate() {
            let row_no = offset + 8;
            let val_cell = value.map_or_else(
                || text_cell(1, row_no, "—"),
                |amount| number_cell(1, row_no, amount),
            );
            rows.push_str(&row(row_no, text_cell(0, row_no, label) + &val_cell));
        }
    }
    worksheet(rows, None)
}

fn simple_sheet(_title: &str, values: &[(&str, String)]) -> String {
    let mut rows = row(1, text_cell(0, 1, _title));
    for (offset, (label, value)) in values.iter().enumerate() {
        let row_no = offset + 3;
        rows.push_str(&row(
            row_no,
            text_cell(0, row_no, label) + &text_cell(1, row_no, value),
        ));
    }
    worksheet(rows, None)
}

fn cme_sheet(input: &ManagementReviewInput) -> String {
    let mut rows = row(1, text_cell(0, 1, "VẬN HÀNH · CME"));
    let mut next_row = 3usize;
    for cluster in &input.bi_clusters {
        rows.push_str(&row(
            next_row,
            text_cell(0, next_row, &cluster.cluster_label)
                + &text_cell(1, next_row, &cluster.items.join(" · ")),
        ));
        next_row += 1;
    }
    if input.is_super_admin {
        if let Some(labs) = input.multi_lab_rows.as_deref() {
            if !labs.is_empty() {
                next_row += 1;
                rows.push_str(&row(
                    next_row,
                    text_cell(0, next_row, "Đối sánh đa Lab")
                        + &text_cell(1, next_row, "Tỷ lệ đạt (%)")
                        + &text_cell(2, next_row, "Cảnh báo"),
                ));
                for lab in labs {
                    next_row += 1;
                    rows.push_str(&row(
                        next_row,
                        text_cell(0, next_row, &lab.lab_label)
                            + &number_cell(1, next_row, lab.pass_rate_pct)
                            + &number_cell(2, next_row, lab.alert_count),
                    ));
                }
            }
        }
    }
    worksheet(rows, None)
}
