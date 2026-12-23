#![forbid(unsafe_code)]

//! Export DTOs and Zero-PII guard for HIV Strategy III Dossier XLSX/ZIP bundles.

use crate::ReportError;

#[derive(Debug, Clone, serde::Serialize)]
pub struct HivEvalExportRow {
    pub drawer_no: u8,
    pub drawer_title: String,
    pub item_code: String,
    pub item_title: String,
    pub status: String,
    pub comment: String,
    pub evidence_count: usize,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct HivStrategyExportRow {
    pub panel_code: String,
    pub status: String,
    pub effective_from: String,
    pub sp1: String,
    pub sp2: String,
    pub sp3: String,
    pub algorithm_note: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct HivEvidenceExportRow {
    pub drawer_no: u8,
    pub item_code: String,
    pub title: String,
    pub scope: String,
    pub valid_range: String,
    pub status: String,
    pub description: String,
    pub sha256: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct HivBoxExportRow {
    pub freezer_code: String,
    pub rack_code: String,
    pub box_code: String,
    pub temperature_c: String,
    pub occupied_slots: usize,
    pub total_slots: usize,
    pub status: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct HivDossierExportInput {
    pub organization_name: String,
    pub fiscal_year: i32,
    pub cabinet_status: String,
    pub integrity_hash: Option<String>,
    pub evaluations: Vec<HivEvalExportRow>,
    pub strategies: Vec<HivStrategyExportRow>,
    pub evidences: Vec<HivEvidenceExportRow>,
    pub storage_boxes: Vec<HivBoxExportRow>,
}

pub(crate) const DRAWER_FOLDERS: [(u8, &str); 8] = [
    (1, "01_Phap_ly_Tham_dinh"),
    (2, "02_Tu_van_XN_HIV"),
    (3, "03_Sang_loc_SP1"),
    (4, "04_Khang_dinh_Chien_luoc_3"),
    (5, "05_Quan_ly_Luu_mau_20C"),
    (6, "06_Nhan_su_Dao_tao"),
    (7, "07_CSVC_ATSH_Thiet_bi"),
    (8, "08_IQC_EQA_Bao_cao"),
];

fn contains_pii(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    if upper.contains("PID|") || upper.starts_with("P|") || upper.contains("\nP|") {
        return true;
    }
    let mut digits = 0usize;
    for b in text.bytes() {
        if b.is_ascii_digit() {
            digits += 1;
            if digits >= 10 {
                return true;
            }
        } else {
            digits = 0;
        }
    }
    false
}

pub(crate) fn check_zero_pii(input: &HivDossierExportInput) -> Result<(), ReportError> {
    if contains_pii(&input.organization_name) {
        return Err(ReportError::ZeroPiiViolation(
            "organization_name".to_owned(),
        ));
    }
    for e in &input.evaluations {
        if contains_pii(&e.comment) {
            return Err(ReportError::ZeroPiiViolation(e.item_code.clone()));
        }
    }
    for ev in &input.evidences {
        if contains_pii(&ev.title) || contains_pii(&ev.description) {
            return Err(ReportError::ZeroPiiViolation(ev.item_code.clone()));
        }
    }
    for st in &input.strategies {
        if contains_pii(&st.algorithm_note) {
            return Err(ReportError::ZeroPiiViolation(st.panel_code.clone()));
        }
    }
    Ok(())
}
