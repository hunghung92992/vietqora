use crate::ooxml::{formula_cell, number_cell, row, text_cell, worksheet};
use vietqora_calc_engine::iso2429::{Iso2429Manifest, StarLevel};

pub(super) fn summary_sheet(manifest: &Iso2429Manifest) -> String {
    let max_scores = [23, 10, 21, 13, 30, 13, 23, 57, 11, 14, 21, 32];
    let headers = [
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
    ];
    let mut rows = row(1, text_cell(0, 1, "TỔNG KẾT 2429-BYT"));
    rows.push_str(&row(
        3,
        headers
            .iter()
            .enumerate()
            .map(|(col, value)| text_cell(col, 3, value))
            .collect(),
    ));
    for (index, chapter) in manifest.chapters.iter().enumerate() {
        let row_no = index + 4;
        let reference = format!("'{}'!", chapter.sheet_name.replace('"', ""));
        let cells = text_cell(0, row_no, &format!("CH{:02}", index + 1))
            + &text_cell(1, row_no, &chapter.title)
            + &number_cell(2, row_no, max_scores[index])
            + &formula_cell(
                3,
                row_no,
                &format!(
                    "IF(COUNTIF({reference}C8:C200,\"KAD\")>0,C{row_no}-SUMIF({reference}C8:C200,\"KAD\",{reference}B8:B200),C{row_no})"
                ),
            )
            + &formula_cell(
                4,
                row_no,
                &format!(
                    "SUMPRODUCT(({reference}C8:C200=\"Đ\")*{reference}D8:D200)+SUMPRODUCT(({reference}C8:C200=\"MP\")*{reference}D8:D200/2)"
                ),
            )
            + &formula_cell(
                5,
                row_no,
                &format!("IF(D{row_no}=0,0,E{row_no}/D{row_no}*100)"),
            )
            + &number_cell(
                6,
                row_no,
                chapter
                    .criteria
                    .iter()
                    .filter(|x| x.star_level == StarLevel::Star1)
                    .count(),
            )
            + &number_cell(
                7,
                row_no,
                chapter
                    .criteria
                    .iter()
                    .filter(|x| x.star_level == StarLevel::Star3)
                    .count(),
            )
            + &formula_cell(
                8,
                row_no,
                &format!("COUNTIFS({reference}C8:C200,\"Đ\",{reference}H8:H200,1)"),
            )
            + &formula_cell(
                9,
                row_no,
                &format!("COUNTIFS({reference}C8:C200,\"Đ\",{reference}H8:H200,3)"),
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
    rows.push_str(&row(18, text_cell(0, 18, "Mức chất lượng theo %") + &formula_cell(4, 18, "IF(F16<20,\"Chưa xếp mức\",IF(F16<35,\"Mức 1\",IF(F16<65,\"Mức 2\",IF(F16<85,\"Mức 3\",IF(F16<95,\"Mức 4\",\"Mức 5\")))))")));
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
