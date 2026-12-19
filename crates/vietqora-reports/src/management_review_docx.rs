use crate::ReportError;
use crate::docx_ooxml::{document_shell, docx_package, footer_xml, paragraph, table};
use crate::management_review_types::{
    ManagementReviewInput, canonical_summary, validate_management_review,
};

pub fn render_management_review_docx(
    input: &ManagementReviewInput,
) -> Result<Vec<u8>, ReportError> {
    validate_management_review(input)?;
    let banner = input.locked_sha256.as_deref().map_or_else(
        || "BẢN NHÁP — CHƯA CHỐT KỲ".to_owned(),
        |hash| format!("ĐÃ CHỐT BẤT BIẾN · SHA-256: {hash}"),
    );
    let mut body = String::new();
    for (index, value) in [
        input.organization_name.as_str(),
        input.department_name.as_str(),
        input.period_label.as_str(),
        &format!("Người lập báo cáo: {}", input.prepared_by),
        &banner,
    ]
    .into_iter()
    .enumerate()
    {
        body.push_str(&paragraph(value, index == 0 || index == 4));
    }
    let rows = vec![
        vec![
            "IQC & Six Sigma".to_owned(),
            format!("Đạt {:.2}%", input.iqc_sigma.pass_rate_pct),
            format!(
                "≥6σ: {}; 3–6σ: {}; <3σ: {}",
                input.iqc_sigma.processes_ge_6_sigma,
                input.iqc_sigma.processes_3_to_6_sigma,
                input.iqc_sigma.processes_lt_3_sigma
            ),
            format!(
                "Hard-Lock: {}; loại trừ: {}",
                input.iqc_sigma.hard_lock_count, input.iqc_sigma.excluded_points
            ),
        ],
        vec![
            "EQA".to_owned(),
            format!("Đạt {:.2}%", input.eqa.pass_rate_pct),
            format!("Đợt hợp lệ: {}", input.eqa.valid_rounds),
            format!("SKPH: {}", input.eqa.deviations_requiring_capa),
        ],
        vec![
            "SKPH / CAPA".to_owned(),
            format!("Đóng đúng hạn {:.2}%", input.capa.closed_on_time_pct),
            format!("Mở: {}", input.capa.open_count),
            format!("Quá hạn: {}", input.capa.overdue_count),
        ],
        vec![
            "Thiết bị".to_owned(),
            format!("Uptime {:.2}%", input.equipment.uptime_pct),
            format!("Hoạt động: {}", input.equipment.active_count),
            format!(
                "Quá hạn chuẩn: {}",
                input.equipment.overdue_calibration_count
            ),
        ],
        vec![
            "Kho FEFO".to_owned(),
            format!("Hao hụt {:.2}%", input.inventory_fefo.waste_rate_pct),
            format!("Sắp hết hạn: {}", input.inventory_fefo.expiring_lots),
            financial_text(input),
        ],
        vec![
            "XNGTSD / LIS / Cảnh báo".to_owned(),
            format!(
                "XNGTSD {:.2}%",
                input.validation_lis_alerts.xngtsd_coverage_pct
            ),
            format!(
                "Mất LIS >5p: {}",
                input.validation_lis_alerts.lis_disconnect_over_5m
            ),
            format!(
                "SLA: {:.2}%",
                input.validation_lis_alerts.alert_sla_on_time_pct
            ),
        ],
    ];
    body.push_str(&table(
        &["Trụ cột", "Chỉ số chính", "Phạm vi", "Ghi nhận"],
        &rows,
    ));
    if !input.bi_clusters.is_empty() {
        let cluster_rows = input
            .bi_clusters
            .iter()
            .map(|cluster| vec![cluster.cluster_label.clone(), cluster.items.join(" · ")])
            .collect::<Vec<_>>();
        body.push_str(&table(&["Cụm phủ 18 MOD", "Nội dung"], &cluster_rows));
    }
    if input.is_super_admin {
        if let Some(multi_lab_rows) = input.multi_lab_rows.as_deref() {
            let rows = multi_lab_rows
                .iter()
                .map(|row| {
                    vec![
                        row.lab_label.clone(),
                        format!("{:.2}%", row.pass_rate_pct),
                        row.alert_count.to_string(),
                    ]
                })
                .collect::<Vec<_>>();
            body.push_str(&table(&["Đối sánh đa Lab", "Tỷ lệ đạt", "Cảnh báo"], &rows));
        }
    }
    let _ = canonical_summary(input)?;
    docx_package(document_shell(&body), footer_xml(&input.sop_footer_code))
}

fn financial_text(input: &ManagementReviewInput) -> String {
    if !input.include_financial {
        return String::new();
    }
    format!(
        "Giá trị tồn: {}; hao hụt: {}; mua sắm: {}",
        money(input.inventory_fefo.inventory_value_vnd),
        money(input.inventory_fefo.waste_cost_vnd),
        money(input.inventory_fefo.procurement_spend_vnd)
    )
}

fn money(value: Option<i64>) -> String {
    value.map_or_else(|| "—".to_owned(), |amount| format!("{amount} VND"))
}
