use super::types::CabinetScoreResult;
use crate::CalcError;

pub fn validate_excel_text_cell(raw: &str) -> Result<(), CalcError> {
    let trimmed = raw.trim_start_matches(|c: char| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}')
    });
    if trimmed
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@'))
    {
        Err(CalcError::ExcelFormulaInjection)
    } else {
        Ok(())
    }
}

pub fn escape_excel_text_cell(raw: &str) -> String {
    if validate_excel_text_cell(raw).is_ok() {
        raw.to_owned()
    } else {
        format!("'{}", raw)
    }
}

pub fn canonical_evaluation_json(result: &CabinetScoreResult) -> Result<String, CalcError> {
    serde_json::to_string(result).map_err(|_| CalcError::CanonicalJsonFailed)
}
