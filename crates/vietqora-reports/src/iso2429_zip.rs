use serde::Serialize;
use vietqora_calc_engine::iso2429::{CabinetScoreResult, canonical_evaluation_json};

use crate::iso2429_excel::{Iso2429ExcelInput, render_iso2429_xlsx};
use crate::{ReportError, ZipEntry, build_zip_with_manifest};

#[derive(Debug, Clone, Serialize)]
pub struct CabinetSnapshot<'a> {
    pub fiscal_year: i32,
    pub score: &'a CabinetScoreResult,
}

pub fn build_iso2429_12folder_zip(
    input: &Iso2429ExcelInput,
    score: &CabinetScoreResult,
    evidence: &[ZipEntry],
) -> Result<(Vec<u8>, String), ReportError> {
    let workbook = render_iso2429_xlsx(input)?;
    let snapshot = CabinetSnapshot {
        fiscal_year: input.fiscal_year,
        score,
    };
    let snapshot_json = serde_json::to_string(&snapshot)
        .map_err(|error| ReportError::CalcEngine(error.to_string()))?;
    let _canonical = canonical_evaluation_json(score)
        .map_err(|error| ReportError::CalcEngine(error.to_string()))?;
    let mut entries = vec![ZipEntry::new("tong_ket_2429.xlsx", workbook)];
    entries.push(ZipEntry::new("cabinet_snapshot.json", snapshot_json));
    for chapter in 1..=12 {
        entries.push(ZipEntry::new(
            format!("Chuong_{chapter:02}/README.txt"),
            format!("Hồ sơ Chương {chapter} — bằng chứng snapshot bất biến."),
        ));
    }
    entries.extend_from_slice(evidence);
    build_zip_with_manifest(&entries)
}
