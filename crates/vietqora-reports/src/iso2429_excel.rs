use vietqora_calc_engine::iso2429::{CriterionStatus, StarLevel, SubItemEvalInput, load_manifest};

use crate::{
    ReportError, iso2429_summary,
    mod002_report::contains_pii,
    ooxml::{formula_cell, number_cell, row, text_cell, worksheet, xlsx_package},
};

pub const ISO2429_SHEET_NAMES: [&str; 16] = [
    "HOME",
    "Hướng dẫn",
    "Thông tin PXN",
    "Tổng kết",
    "Chương 1",
    "Chương 2",
    "Chương 3",
    "Chương 4",
    "Chương 5",
    "Chương 6",
    "Chương 7",
    "Chương 8",
    "Chương 9",
    "Chương 10",
    "Chương 11",
    "Chương 12",
];

#[derive(Debug, Clone, Default)]
pub struct Iso2429ExcelInput {
    pub organization_name: String,
    pub lab_name: String,
    pub fiscal_year: i32,
    pub exported_at: String,
    pub inspector_name: String,
    pub hide_financial_inspector_view: bool,
    pub criteria: Vec<Iso2429CriterionInput>,
}

#[derive(Debug, Clone)]
pub struct Iso2429CriterionInput {
    pub criterion_code: String,
    pub status: CriterionStatus,
    pub sub_items: Vec<SubItemEvalInput>,
    pub comment: Option<String>,
    pub evidence_note: Option<String>,
}

pub fn render_iso2429_16sheet_xlsx(input: &Iso2429ExcelInput) -> Result<Vec<u8>, ReportError> {
    render_iso2429_xlsx(input)
}

pub fn render_iso2429_xlsx(input: &Iso2429ExcelInput) -> Result<Vec<u8>, ReportError> {
    for value in [
        &input.organization_name,
        &input.lab_name,
        &input.inspector_name,
        &input.exported_at,
    ] {
        if contains_pii(value) {
            return Err(ReportError::ZeroPiiViolation(
                "ISO 2429 metadata contains PII".into(),
            ));
        }
    }
    for criterion in &input.criteria {
        for value in [&criterion.comment, &criterion.evidence_note]
            .into_iter()
            .flatten()
        {
            if contains_pii(value) {
                return Err(ReportError::ZeroPiiViolation(
                    "ISO 2429 criterion text contains PII".into(),
                ));
            }
        }
    }
    let manifest = load_manifest().map_err(|e| ReportError::CalcEngine(e.to_string()))?;
    let mut sheets = vec![
        ("HOME".into(), home_sheet(input)),
        ("Hướng dẫn".into(), guide_sheet()),
        ("Thông tin PXN".into(), lab_info_sheet(input)),
        ("Tổng kết".into(), iso2429_summary::summary_sheet(manifest)),
    ];
    sheets.extend(
        manifest
            .chapters
            .iter()
            .map(|chapter| (chapter.sheet_name.clone(), chapter_sheet(chapter, input))),
    );
    xlsx_package(sheets)
}

fn home_sheet(input: &Iso2429ExcelInput) -> String {
    worksheet(
        row(
            1,
            text_cell(0, 1, &input.lab_name)
                + &number_cell(1, 1, input.fiscal_year)
                + &text_cell(2, 1, &input.exported_at),
        ),
        None,
    )
}
fn guide_sheet() -> String {
    let mut rows = row(
        1,
        text_cell(0, 1, "HƯỚNG DẪN SỬ DỤNG CÔNG CỤ CHẤM ĐIỂM 2429-BYT"),
    );
    for (index, text) in [
        "Đ — Đạt 100%",
        "MP — Đạt một phần 50%",
        "K — Không đạt 0%",
        "KAD — Không áp dụng",
        "MP chỉ hợp lệ khi có tiểu mục đạt tối thiểu 50%.",
        "KAD giảm điểm áp dụng và số sao bắt buộc.",
    ]
    .iter()
    .enumerate()
    {
        rows.push_str(&row(index + 3, text_cell(0, index + 3, text)));
    }
    worksheet(rows, None)
}
fn lab_info_sheet(input: &Iso2429ExcelInput) -> String {
    let year = input.fiscal_year.to_string();
    let fields = [
        ("Tên cơ sở y tế", input.organization_name.as_str()),
        ("Tên phòng XN", input.lab_name.as_str()),
        ("Năm tài chính", year.as_str()),
        ("Người lập báo cáo", input.inspector_name.as_str()),
    ];
    let rows = fields
        .iter()
        .enumerate()
        .map(|(index, (label, value))| {
            row(
                index + 3,
                text_cell(0, index + 3, label) + &text_cell(1, index + 3, value),
            )
        })
        .collect::<String>();
    worksheet(rows, None)
}
fn chapter_sheet(
    chapter: &vietqora_calc_engine::iso2429::ChapterManifest,
    input: &Iso2429ExcelInput,
) -> String {
    let mut rows = row(1, text_cell(0, 1, "KẾT QUẢ ĐÁNH GIÁ 2429"));
    rows.push_str(&row(3, text_cell(0, 3, &chapter.title)));
    let headers = [
        "NỘI DUNG",
        "Điểm tối đa",
        "Đánh giá (Đ/MP/K/KAD)",
        "Điểm áp dụng",
        "Điểm đạt",
        "Nhận xét",
        "Nội dung minh chứng (tham khảo)",
        "Mức sao",
        "Tiểu mục (mã:Đ/K)",
    ];
    rows.push_str(&row(
        7,
        headers
            .iter()
            .enumerate()
            .map(|(col, value)| text_cell(col, 7, value))
            .collect(),
    ));
    for (index, criterion) in chapter.criteria.iter().enumerate() {
        let row_no = index + 8;
        let selected = input
            .criteria
            .iter()
            .find(|item| item.criterion_code == criterion.code);
        let status = selected.map_or(CriterionStatus::KhongDat, |x| x.status);
        let status_text = match status {
            CriterionStatus::Dat => "Đ",
            CriterionStatus::MotPhan => "MP",
            CriterionStatus::KhongDat => "K",
            CriterionStatus::KhongApDung => "KAD",
        };
        let stars = match criterion.star_level {
            StarLevel::Star1 => number_cell(7, row_no, 1),
            StarLevel::Star3 => number_cell(7, row_no, 3),
            StarLevel::None => text_cell(7, row_no, ""),
        };
        let comment = selected.and_then(|x| x.comment.as_deref()).unwrap_or("");
        let evidence = selected
            .and_then(|x| x.evidence_note.as_deref())
            .unwrap_or("");
        let sub_items = selected
            .map(|x| {
                x.sub_items
                    .iter()
                    .map(|item| format!("{}:{}", item.code, if item.passed { "Đ" } else { "K" }))
                    .collect::<Vec<_>>()
                    .join(";")
            })
            .unwrap_or_default();
        let cells = text_cell(
            0,
            row_no,
            &format!("{} — {}", criterion.code, criterion.title),
        ) + &number_cell(1, row_no, criterion.max_score)
            + &text_cell(2, row_no, status_text)
            + &formula_cell(3, row_no, &format!("IF(C{row_no}=\"KAD\",0,B{row_no})"))
            + &formula_cell(
                4,
                row_no,
                &format!("IF(C{row_no}=\"Đ\",D{row_no},IF(C{row_no}=\"MP\",D{row_no}/2,0))"),
            )
            + &text_cell(5, row_no, comment)
            + &text_cell(6, row_no, evidence)
            + &stars
            + &text_cell(8, row_no, &sub_items);
        rows.push_str(&row(row_no, cells));
    }
    worksheet(rows, None)
}
