use crate::zip_bundle::xml_escape;
use vietqora_calc_engine::iso2429::escape_excel_text_cell;

pub fn cell_ref(col: usize, row: usize) -> String {
    let mut n = col + 1;
    let mut letters = String::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        letters.push((b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    letters.chars().rev().collect::<String>() + &row.to_string()
}

pub fn text_cell(col: usize, row: usize, value: &str) -> String {
    format!(
        r#"<c r="{}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
        cell_ref(col, row),
        xml_escape(&escape_excel_text_cell(value))
    )
}

pub fn number_cell(col: usize, row: usize, value: impl std::fmt::Display) -> String {
    format!(r#"<c r="{}"><v>{value}</v></c>"#, cell_ref(col, row))
}

pub fn formula_cell(col: usize, row: usize, formula: &str) -> String {
    format!(
        r#"<c r="{}"><f>{}</f></c>"#,
        cell_ref(col, row),
        xml_escape(formula)
    )
}

pub fn row(row: usize, cells: String) -> String {
    format!(r#"<row r="{row}">{cells}</row>"#)
}

pub fn worksheet(rows: String, merge: Option<&str>) -> String {
    let merge_xml = merge.map_or(String::new(), |range| {
        format!(r#"<mergeCells count="1"><mergeCell ref="{range}"/></mergeCells>"#)
    });
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData>{rows}</sheetData>{merge_xml}</worksheet>"#
    )
}

pub fn workbook(sheet_names: &[String]) -> String {
    let sheets = sheet_names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            format!(
                r#"<sheet name="{}" sheetId="{}" r:id="rId{}"/>"#,
                xml_escape(name),
                index + 1,
                index + 1
            )
        })
        .collect::<String>();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>{sheets}</sheets></workbook>"#
    )
}

pub fn workbook_rels(count: usize) -> String {
    let mut relationships = String::new();
    for index in 1..=count {
        relationships.push_str(&format!(
            r#"<Relationship Id="rId{index}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{index}.xml"/>"#
        ));
    }
    relationships.push_str(r#"<Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#
    )
}

pub fn content_types(count: usize) -> String {
    let overrides = (1..=count)
        .map(|index| {
            format!(
                r#"<Override PartName="/xl/worksheets/sheet{index}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
            )
        })
        .collect::<String>();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>{overrides}</Types>"#
    )
}

pub fn styles() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font><sz val="11"/><name val="Arial"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellXfs></styleSheet>"#.to_owned()
}

pub fn xlsx_package(sheets: Vec<(String, String)>) -> Result<Vec<u8>, crate::ReportError> {
    let names = sheets
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<Vec<_>>();
    let mut entries = vec![
        crate::ZipEntry::new(
            "[Content_Types].xml",
            content_types(sheets.len()).into_bytes(),
        ),
        crate::ZipEntry::new("_rels/.rels", root_rels().into_bytes()),
        crate::ZipEntry::new("xl/workbook.xml", workbook(&names).into_bytes()),
        crate::ZipEntry::new(
            "xl/_rels/workbook.xml.rels",
            workbook_rels(sheets.len()).into_bytes(),
        ),
        crate::ZipEntry::new("xl/styles.xml", styles().into_bytes()),
    ];
    for (index, (_, sheet)) in sheets.into_iter().enumerate() {
        entries.push(crate::ZipEntry::new(
            format!("xl/worksheets/sheet{}.xml", index + 1),
            sheet.into_bytes(),
        ));
    }
    crate::build_zip(&entries)
}

fn root_rels() -> String {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_owned()
}
