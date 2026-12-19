use crate::ReportError;
use crate::docx_ooxml::{document_shell, docx_package, footer_xml, paragraph, table};
use crate::mod002_report::contains_pii;
use crate::ooxml::{number_cell, row, text_cell, worksheet, xlsx_package};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QualityAnnualPlanInput {
    pub organization_name: String,
    pub department_name: String,
    pub plan_year: i32,
    pub title: String,
    pub sop_footer_code: String,
    pub status_label: String,
    pub locked_sha256: Option<String>,
    pub items: Vec<AnnualPlanItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnnualPlanItem {
    pub item_label: String,
    pub module_label: String,
    pub owner: String,
    pub months: Vec<u8>,
    pub progress_pct: u8,
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MonthlyCalendarInput {
    pub organization_name: String,
    pub department_name: String,
    pub year: i32,
    pub month: u8,
    pub sop_footer_code: String,
    pub events: Vec<MonthlyCalendarEvent>,
    pub open_handover_notes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MonthlyCalendarEvent {
    pub event_label: String,
    pub event_date: String,
    pub owner: String,
    pub status: String,
}

pub fn render_annual_plan_docx(input: &QualityAnnualPlanInput) -> Result<Vec<u8>, ReportError> {
    validate_annual_plan(input)?;
    let banner = input.locked_sha256.as_deref().map_or_else(
        || "BẢN NHÁP — CHƯA CHỐT KẾ HOẠCH".to_owned(),
        |hash| format!("ĐÃ CHỐT BẤT BIẾN · SHA-256: {hash}"),
    );
    let mut body = paragraph(&input.organization_name, true);
    body.push_str(&paragraph(&input.department_name, false));
    body.push_str(&paragraph(&input.title, true));
    body.push_str(&paragraph(
        &format!("Năm kế hoạch: {} · {}", input.plan_year, input.status_label),
        true,
    ));
    body.push_str(&paragraph(&banner, true));
    let rows = input
        .items
        .iter()
        .map(|item| {
            vec![
                item.item_label.clone(),
                item.module_label.clone(),
                item.owner.clone(),
                months_text(&item.months),
                format!("{}% · {}", item.progress_pct, item.status),
            ]
        })
        .collect::<Vec<_>>();
    body.push_str(&table(
        &["Hạng mục", "Phân hệ", "Chủ trì", "Tháng", "Tiến độ"],
        &rows,
    ));
    docx_package(document_shell(&body), footer_xml(&input.sop_footer_code))
}

pub fn render_annual_plan_xlsx(input: &QualityAnnualPlanInput) -> Result<Vec<u8>, ReportError> {
    validate_annual_plan(input)?;
    let mut rows = row(1, text_cell(0, 1, &input.title));
    let headers = [
        "Hạng mục",
        "Phân hệ",
        "Chủ trì",
        "T1",
        "T2",
        "T3",
        "T4",
        "T5",
        "T6",
        "T7",
        "T8",
        "T9",
        "T10",
        "T11",
        "T12",
        "Tiến độ (%)",
        "Trạng thái",
    ];
    rows.push_str(&row(
        3,
        headers
            .iter()
            .enumerate()
            .map(|(col, value)| text_cell(col, 3, value))
            .collect(),
    ));
    for (offset, item) in input.items.iter().enumerate() {
        let row_no = offset + 4;
        let mut cells = text_cell(0, row_no, &item.item_label)
            + &text_cell(1, row_no, &item.module_label)
            + &text_cell(2, row_no, &item.owner);
        for month in 1..=12u8 {
            cells.push_str(&text_cell(
                usize::from(month) + 2,
                row_no,
                if item.months.contains(&month) {
                    "X"
                } else {
                    ""
                },
            ));
        }
        cells.push_str(&number_cell(15, row_no, item.progress_pct));
        cells.push_str(&text_cell(16, row_no, &item.status));
        rows.push_str(&row(row_no, cells));
    }
    xlsx_package(vec![(
        "Kế hoạch 12 tháng".to_owned(),
        worksheet(rows, None),
    )])
}

pub fn render_monthly_calendar_docx(input: &MonthlyCalendarInput) -> Result<Vec<u8>, ReportError> {
    validate_calendar(input)?;
    let mut body = paragraph(&input.organization_name, true);
    body.push_str(&paragraph(&input.department_name, false));
    body.push_str(&paragraph(
        &format!("LỊCH THÁNG {}/{}", input.month, input.year),
        true,
    ));
    let rows = input
        .events
        .iter()
        .map(|event| {
            vec![
                event.event_date.clone(),
                event.event_label.clone(),
                event.owner.clone(),
                event.status.clone(),
            ]
        })
        .collect::<Vec<_>>();
    body.push_str(&table(&["Ngày", "Sự kiện", "Chủ trì", "Trạng thái"], &rows));
    if !input.open_handover_notes.is_empty() {
        body.push_str(&paragraph("GHI CHÚ BÀN GIAO CA", true));
        for note in &input.open_handover_notes {
            body.push_str(&paragraph(note, false));
        }
    }
    docx_package(document_shell(&body), footer_xml(&input.sop_footer_code))
}

fn validate_annual_plan(input: &QualityAnnualPlanInput) -> Result<(), ReportError> {
    for text in [
        &input.organization_name,
        &input.department_name,
        &input.title,
        &input.sop_footer_code,
        &input.status_label,
    ] {
        validate_text(text)?;
    }
    if let Some(hash) = input.locked_sha256.as_deref() {
        if hash.len() != 64
            || !hash
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(ReportError::InvalidInput(
                "locked_sha256 must be 64 lowercase hexadecimal characters".to_owned(),
            ));
        }
    }
    if !(2000..=2100).contains(&input.plan_year) {
        return Err(ReportError::InvalidInput(
            "plan_year must be in 2000..=2100".to_owned(),
        ));
    }
    for item in &input.items {
        for text in [
            &item.item_label,
            &item.module_label,
            &item.owner,
            &item.status,
        ] {
            validate_text(text)?;
        }
        if item.progress_pct > 100 {
            return Err(ReportError::InvalidInput(
                "progress_pct must be 0..=100".to_owned(),
            ));
        }
        if item.months.iter().any(|month| !(1..=12).contains(month)) {
            return Err(ReportError::InvalidInput(
                "months must contain only 1..=12".to_owned(),
            ));
        }
    }
    Ok(())
}

fn validate_calendar(input: &MonthlyCalendarInput) -> Result<(), ReportError> {
    for text in [
        &input.organization_name,
        &input.department_name,
        &input.sop_footer_code,
    ] {
        validate_text(text)?;
    }
    if !(1..=12).contains(&input.month) || !(2000..=2100).contains(&input.year) {
        return Err(ReportError::InvalidInput(
            "calendar year/month is out of range".to_owned(),
        ));
    }
    for event in &input.events {
        for text in [
            &event.event_label,
            &event.event_date,
            &event.owner,
            &event.status,
        ] {
            validate_text(text)?;
        }
    }
    for note in &input.open_handover_notes {
        validate_text(note)?;
    }
    Ok(())
}

fn validate_text(value: &str) -> Result<(), ReportError> {
    if contains_pii(value) {
        return Err(ReportError::ZeroPiiViolation(
            "calendar report text contains PII".to_owned(),
        ));
    }
    Ok(())
}

fn months_text(months: &[u8]) -> String {
    months
        .iter()
        .map(|month| format!("T{month}"))
        .collect::<Vec<_>>()
        .join(", ")
}
