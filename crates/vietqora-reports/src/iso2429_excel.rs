use vietqora_calc_engine::iso2429::{StarLevel, load_manifest};

use crate::ReportError;
use crate::mod002_report::contains_pii;
use crate::ooxml::{formula_cell, number_cell, row, text_cell, worksheet, xlsx_package};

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
                "ISO 2429 workbook metadata contains PII".to_owned(),
            ));
        }
    }
    let manifest = load_manifest().map_err(|error| ReportError::CalcEngine(error.to_string()))?;
    let mut sheets = Vec::with_capacity(16);
    sheets.push(("HOME".to_owned(), home_sheet(input)));
    sheets.push(("Hướng dẫn".to_owned(), guide_sheet()));
    sheets.push(("Thông tin PXN".to_owned(), lab_info_sheet(input)));
    sheets.push(("Tổng kết".to_owned(), summary_sheet(manifest)));
    for chapter in &manifest.chapters {
        sheets.push((chapter.sheet_name.clone(), chapter_sheet(chapter)));
    }
    xlsx_package(sheets)
}

fn home_sheet(input: &Iso2429ExcelInput) -> String {
    let rows = row(
        1,
        text_cell(0, 1, &input.lab_name)
            + &number_cell(1, 1, input.fiscal_year)
            + &text_cell(2, 1, &input.exported_at),
    );
    worksheet(rows, None)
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
    let fields = [
        ("Tên cơ sở y tế", input.organization_name.as_str()),
        ("Tên phòng XN", input.lab_name.as_str()),
        ("Năm tài chính", &input.fiscal_year.to_string()),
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

fn summary_sheet(manifest: &vietqora_calc_engine::iso2429::Iso2429Manifest) -> String {
    let max_scores = [23, 10, 21, 13, 30, 13, 23, 57, 11, 14, 21, 32];
    let mut rows = row(1, text_cell(0, 1, "TỔNG KẾT 2429-BYT"));
    rows.push_str(&row(
        3,
        [
            "Chương",
            "Nội dung",
            "Điểm tối đa",
            "Điểm áp dụng",
            "Điểm đạt",
            "Tỷ lệ (%)",
            "SL 1* áp dụng",
            "SL 3* áp dụng",
            "Đạt 1*",
            "Đạt 3*",
        ]
        .iter()
        .enumerate()
        .map(|(col, value)| text_cell(col, 3, value))
        .collect::<String>(),
    ));
    for (index, chapter) in manifest.chapters.iter().enumerate() {
        let row_no = index + 4;
        let chapter_ref = format!("'{}'!", chapter.sheet_name.replace('"', ""));
        let cells = text_cell(0, row_no, &format!("CH{:02}", index + 1))
            + &text_cell(1, row_no, &chapter.title)
            + &number_cell(2, row_no, max_scores[index])
            + &formula_cell(
                3,
                row_no,
                &format!(
                    "IF(COUNTIF({chapter_ref}C8:C200,\"KAD\")>0,C{}-SUMIF({chapter_ref}C8:C200,\"KAD\",{chapter_ref}B8:B200),C{})",
                    row_no, row_no
                ),
            )
            + &formula_cell(
                4,
                row_no,
                &format!(
                    "SUMPRODUCT(({chapter_ref}C8:C200=\"Đ\")*{chapter_ref}D8:D200)+SUMPRODUCT(({chapter_ref}C8:C200=\"MP\")*{chapter_ref}D8:D200/2)"
                ),
            )
            + &formula_cell(
                5,
                row_no,
                &format!("IF(D{}=0,0,E{}/D{}*100)", row_no, row_no, row_no),
            )
            + &number_cell(
                6,
                row_no,
                chapter
                    .criteria
                    .iter()
                    .filter(|item| {
                        matches!(
                            item.star_level,
                            vietqora_calc_engine::iso2429::StarLevel::Star1
                        )
                    })
                    .count(),
            )
            + &number_cell(
                7,
                row_no,
                chapter
                    .criteria
                    .iter()
                    .filter(|item| {
                        matches!(
                            item.star_level,
                            vietqora_calc_engine::iso2429::StarLevel::Star3
                        )
                    })
                    .count(),
            )
            + &formula_cell(
                8,
                row_no,
                &format!("COUNTIFS({chapter_ref}C8:C200,\"Đ\",{chapter_ref}H8:H200,1)"),
            )
            + &formula_cell(
                9,
                row_no,
                &format!("COUNTIFS({chapter_ref}C8:C200,\"Đ\",{chapter_ref}H8:H200,3)"),
            );
        rows.push_str(&row(row_no, cells));
    }
    rows.push_str(&row(
        16,
        text_cell(0, 16, "Tổng số")
            + &formula_cell(2, 16, "SUM(C4:C15)")
            + &formula_cell(3, 16, "SUM(D4:D15)")
            + &formula_cell(4, 16, "SUM(E4:E15)")
            + &formula_cell(5, 16, "IF(D16=0,0,E16/D16*100)"),
    ));
    rows.push_str(&row(
        17,
        text_cell(0, 17, "Tổng điểm tối đa") + &number_cell(1, 17, 268),
    ));
    rows.push_str(&row(
        18,
        text_cell(0, 18, "Mức chất lượng theo %")
            + &formula_cell(
                4,
                18,
                "IF(F16<20,\"Chưa xếp mức\",IF(F16<35,\"Mức 1\",IF(F16<65,\"Mức 2\",IF(F16<85,\"Mức 3\",IF(F16<95,\"Mức 4\",\"Mức 5\")))))",
            ),
    ));
    rows.push_str(&row(
        19,
        text_cell(
            0,
            19,
            "Mức tổng hợp — Inspector View không hiển thị thông tin tài chính",
        ) + &text_cell(4, 19, "Theo cổng sao 1*/3* và tỷ lệ điểm"),
    ));
    worksheet(rows, None)
}

fn chapter_sheet(chapter: &vietqora_calc_engine::iso2429::ChapterManifest) -> String {
    let mut rows = row(1, text_cell(0, 1, "KẾT QUẢ ĐÁNH GIÁ 2429"));
    rows.push_str(&row(3, text_cell(0, 3, &chapter.title)));
    rows.push_str(&row(
        5,
        text_cell(0, 5, "Người đánh giá") + &text_cell(3, 5, "Ngày đánh giá"),
    ));
    rows.push_str(&row(
        7,
        [
            "NỘI DUNG",
            "Điểm tối đa",
            "Đánh giá (Đ/MP/K/KAD)",
            "Điểm áp dụng",
            "Điểm đạt",
            "Nhận xét",
            "Nội dung minh chứng (tham khảo)",
            "Mức sao",
        ]
        .iter()
        .enumerate()
        .map(|(col, value)| text_cell(col, 7, value))
        .collect::<String>(),
    ));
    for (index, criterion) in chapter.criteria.iter().enumerate() {
        let row_no = index + 8;
        let label = format!("{} — {}", criterion.code, criterion.title);
        let star_cell = match criterion.star_level {
            StarLevel::Star1 => number_cell(7, row_no, 1),
            StarLevel::Star3 => number_cell(7, row_no, 3),
            StarLevel::None => text_cell(7, row_no, ""),
        };
        let cells = text_cell(0, row_no, &label)
            + &number_cell(1, row_no, criterion.max_score)
            + &text_cell(2, row_no, "K")
            + &formula_cell(3, row_no, &format!("IF(C{}=\"KAD\",0,B{})", row_no, row_no))
            + &formula_cell(
                4,
                row_no,
                &format!(
                    "IF(C{}=\"Đ\",D{},IF(C{}=\"MP\",D{}/2,0))",
                    row_no, row_no, row_no, row_no
                ),
            )
            + &text_cell(5, row_no, "")
            + &text_cell(6, row_no, "")
            + &star_cell;
        rows.push_str(&row(row_no, cells));
    }
    worksheet(rows, None)
}
