use vietqora_calc_engine::iso2429::{
    CriterionEvalInput, ExcelImportRow, LabMetadataImport, SubItemEvalInput, load_manifest,
    score_cabinet, validate_excel_import,
};

use crate::{
    ReportError,
    xlsx_reader::{CellData, WorksheetData, read_workbook},
};

#[derive(Debug, Clone)]
pub struct Iso2429ImportReport {
    pub total_points: f64,
    pub max_points: f64,
    pub percentage: f64,
    pub quality_level: vietqora_calc_engine::iso2429::QualityLevel,
    pub missing_star1_codes: Vec<String>,
    pub missing_star3_codes: Vec<String>,
    pub criteria: Vec<CriterionEvalInput>,
}

pub fn parse_and_validate_iso2429_xlsx(bytes: &[u8]) -> Result<Iso2429ImportReport, ReportError> {
    let sheets = read_workbook(bytes)?;
    let manifest = load_manifest().map_err(|e| ReportError::CalcEngine(e.to_string()))?;
    if sheets.len() != 16 {
        return Err(ReportError::InvalidInput(
            "ISO 2429 workbook must have 16 sheets".into(),
        ));
    }
    let metadata_sheet = sheets
        .iter()
        .find(|sheet| sheet.name == "Thông tin PXN")
        .ok_or_else(|| ReportError::InvalidInput("missing sheet Thông tin PXN".into()))?;
    let metadata = metadata_import(metadata_sheet)?;
    let mut rows = Vec::new();
    for chapter in &manifest.chapters {
        let sheet = sheets
            .iter()
            .find(|sheet| sheet.name == chapter.sheet_name)
            .ok_or_else(|| {
                ReportError::InvalidInput(format!("missing sheet {}", chapter.sheet_name))
            })?;
        rows.extend(chapter_rows(sheet, chapter.chapter_no, manifest)?);
    }
    let inputs = validate_excel_import(&metadata, &rows)
        .map_err(|e| ReportError::CalcEngine(e.to_string()))?;
    let score = score_cabinet(&inputs).map_err(|e| ReportError::CalcEngine(e.to_string()))?;
    Ok(Iso2429ImportReport {
        total_points: score.earned,
        max_points: score.applied_max,
        percentage: score.percentage,
        quality_level: score.final_level,
        missing_star1_codes: score.star_gate_trace.missing_star1_codes,
        missing_star3_codes: score.star_gate_trace.missing_star3_codes,
        criteria: inputs,
    })
}

fn metadata_import(sheet: &WorksheetData) -> Result<LabMetadataImport, ReportError> {
    let mut fields = Vec::new();
    for cells in sheet.rows.values() {
        let Some(label) = cells.get(&1) else { continue };
        let Some(value) = cells.get(&2) else { continue };
        reject_formula(label, "metadata")?;
        reject_formula(value, "metadata")?;
        if !label.value.is_empty() {
            fields.push((label.value.clone(), value.value.clone()));
        }
    }
    Ok(LabMetadataImport { fields })
}

fn chapter_rows(
    sheet: &WorksheetData,
    chapter_no: u8,
    manifest: &vietqora_calc_engine::iso2429::Iso2429Manifest,
) -> Result<Vec<ExcelImportRow>, ReportError> {
    let mut result = Vec::new();
    for (row_number, cells) in &sheet.rows {
        if *row_number < 8 {
            continue;
        }
        let Some(label) = cells.get(&1) else { continue };
        let Some(code) = label.value.split(" — ").next() else {
            continue;
        };
        if code.parse::<f64>().is_err() {
            continue;
        }
        for column in [3usize, 6, 7, 9] {
            if let Some(cell) = cells.get(&column) {
                reject_formula(cell, "user input")?;
            }
        }
        let status = cells
            .get(&3)
            .map(|x| x.value.clone())
            .unwrap_or_else(|| "K".into());
        let sub_items = parse_sub_items(
            cells.get(&9).map(|x| x.value.as_str()).unwrap_or(""),
            code,
            &status,
            manifest,
        )?;
        result.push(ExcelImportRow {
            chapter_no,
            criterion_code: code.to_owned(),
            status_label: status,
            sub_items,
            comment: optional_value(cells.get(&6)),
            evidence_note: optional_value(cells.get(&7)),
        });
    }
    Ok(result)
}

fn parse_sub_items(
    raw: &str,
    code: &str,
    status: &str,
    manifest: &vietqora_calc_engine::iso2429::Iso2429Manifest,
) -> Result<Vec<SubItemEvalInput>, ReportError> {
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let definition = manifest
        .criterion_by_code(code)
        .ok_or_else(|| ReportError::InvalidInput("criterion missing from manifest".into()))?;
    let mut result = Vec::new();
    for item in raw.split(';').filter(|x| !x.trim().is_empty()) {
        let (raw_code, state) = item
            .split_once(':')
            .ok_or_else(|| ReportError::InvalidInput("invalid sub-item cell".into()))?;
        let item_code = raw_code.trim();
        if !definition.sub_items.iter().any(|x| x.code == item_code) {
            return Err(ReportError::InvalidInput("unknown sub-item code".into()));
        }
        let passed = match state.trim() {
            "Đ" => true,
            "K" => false,
            _ => return Err(ReportError::InvalidInput("invalid sub-item status".into())),
        };
        result.push(SubItemEvalInput {
            code: item_code.to_owned(),
            passed,
        });
    }
    if status == "MP" && result.is_empty() {
        return Ok(Vec::new());
    }
    Ok(result)
}

fn reject_formula(cell: &CellData, context: &str) -> Result<(), ReportError> {
    if cell.formula.is_some() {
        return Err(ReportError::FormulaInjection);
    }
    if context == "metadata" && cell.value.is_empty() {
        return Ok(());
    }
    Ok(())
}
fn optional_value(cell: Option<&CellData>) -> Option<String> {
    cell.map(|x| x.value.clone()).filter(|x| !x.is_empty())
}
