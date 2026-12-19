use super::excel_guard::{canonical_evaluation_json, validate_excel_text_cell};
use super::manifest::load_manifest;
use super::scorer::score_cabinet;
use super::types::{CabinetScoreResult, CriterionEvalInput, CriterionStatus, SubItemEvalInput};
use crate::CalcError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcelImportRow {
    pub chapter_no: u8,
    pub criterion_code: String,
    pub status_label: String,
    pub sub_items: Vec<SubItemEvalInput>,
    pub comment: Option<String>,
    pub evidence_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabMetadataImport {
    pub fields: Vec<(String, String)>,
}

pub fn validate_excel_import(
    metadata: &LabMetadataImport,
    rows: &[ExcelImportRow],
) -> Result<Vec<CriterionEvalInput>, CalcError> {
    for (key, value) in &metadata.fields {
        validate_excel_text_cell(key)?;
        validate_excel_text_cell(value)?;
        reject_pii(value)?;
    }
    let manifest = load_manifest()?;
    let mut seen = std::collections::HashSet::new();
    let mut inputs = Vec::with_capacity(rows.len());
    for row in rows {
        let definition = manifest
            .chapters
            .iter()
            .find(|chapter| chapter.chapter_no == row.chapter_no)
            .and_then(|chapter| {
                chapter
                    .criteria
                    .iter()
                    .find(|item| item.code == row.criterion_code)
            })
            .ok_or(CalcError::UnknownCriterion)?;
        if !seen.insert(row.criterion_code.as_str()) {
            return Err(CalcError::DuplicateCriterion);
        }
        for value in [&row.comment, &row.evidence_note].into_iter().flatten() {
            validate_excel_text_cell(value)?;
            reject_pii(value)?;
        }
        let status = match row.status_label.as_str() {
            "Đ" => CriterionStatus::Dat,
            "MP" => CriterionStatus::MotPhan,
            "K" => CriterionStatus::KhongDat,
            "KAD" => CriterionStatus::KhongApDung,
            _ => return Err(CalcError::InvalidExcelImport),
        };
        let input = CriterionEvalInput {
            criterion_code: definition.code.clone(),
            status,
            sub_items: row.sub_items.clone(),
            note: row.comment.clone().or_else(|| row.evidence_note.clone()),
        };
        inputs.push(input);
    }
    score_cabinet(&inputs)?;
    Ok(inputs)
}

pub fn verify_roundtrip_canonical(
    before: &CabinetScoreResult,
    after: &CabinetScoreResult,
) -> Result<bool, CalcError> {
    Ok(canonical_evaluation_json(before)? == canonical_evaluation_json(after)?)
}

fn reject_pii(value: &str) -> Result<(), CalcError> {
    let lower = value.to_ascii_lowercase();
    if lower.contains('@')
        || lower.contains("p|")
        || lower.contains("pid|")
        || lower.contains("bệnh nhân:")
        || has_digit_run(value, 10)
        || has_separated_phone(value)
    {
        return Err(CalcError::InvalidExcelImport);
    }
    Ok(())
}

fn has_digit_run(value: &str, minimum: usize) -> bool {
    value
        .split(|character: char| !character.is_ascii_digit())
        .any(|run| run.len() >= minimum)
}

fn has_separated_phone(value: &str) -> bool {
    let bytes = value.as_bytes();
    for start in 0..bytes.len() {
        let is_vn_start = bytes[start] == b'0'
            || (bytes[start] == b'+' && bytes.get(start + 1..start + 3) == Some(b"84"));
        if !is_vn_start {
            continue;
        }
        if start > 0 && bytes[start - 1].is_ascii_alphanumeric() {
            continue;
        }
        let mut digits = Vec::with_capacity(12);
        let mut idx = if bytes[start] == b'+' {
            start + 1
        } else {
            start
        };
        let mut sep_run = 0u8;
        while idx < bytes.len() && digits.len() < 12 {
            let b = bytes[idx];
            if b.is_ascii_digit() {
                digits.push(b);
                sep_run = 0;
            } else if matches!(b, b'-' | b'.' | b' ') && sep_run == 0 && !digits.is_empty() {
                sep_run = 1;
            } else {
                break;
            }
            idx += 1;
        }
        let is_local_vn = digits.len() == 10
            && digits[0] == b'0'
            && matches!(digits[1], b'3' | b'5' | b'7' | b'8' | b'9');
        let is_intl_vn = digits.len() == 11
            && digits[0] == b'8'
            && digits[1] == b'4'
            && matches!(digits[2], b'3' | b'5' | b'7' | b'8' | b'9');
        if is_local_vn || is_intl_vn {
            return true;
        }
    }
    false
}
