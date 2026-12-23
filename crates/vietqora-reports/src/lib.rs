#![forbid(unsafe_code)]

mod calendar_plan_report;
mod docx_ooxml;
mod error;
pub mod hiv_dossier_report;
pub mod hiv_dossier_types;
pub mod hiv_templates_catalog;
pub mod hiv_templates_docx;
pub mod iso2429_excel;
pub mod iso2429_import;
mod iso2429_summary;
pub mod iso2429_zip;
mod management_review_docx;
mod management_review_pack;
mod management_review_types;
mod management_review_xlsx;
pub mod mod002_report;
mod ooxml;
pub mod sop_docx_extract;
pub mod sop_pdf_extract;
pub mod sop_rag;
mod xlsx_reader;
pub mod zip_bundle;
mod zip_inflate;
mod zip_read;

pub use calendar_plan_report::{
    AnnualPlanItem, MonthlyCalendarEvent, MonthlyCalendarInput, QualityAnnualPlanInput,
    render_annual_plan_docx, render_annual_plan_xlsx, render_monthly_calendar_docx,
};
pub use error::ReportError;
pub use hiv_dossier_report::{build_hiv_dossier_zip, render_hiv_dossier_xlsx};
pub use hiv_dossier_types::{
    HivBoxExportRow, HivDossierExportInput, HivEvalExportRow, HivEvidenceExportRow,
    HivStrategyExportRow,
};
pub use hiv_templates_catalog::{HIV_TEMPLATES, HivTemplateMeta, find_hiv_template};
pub use hiv_templates_docx::render_hiv_template_docx;
pub use iso2429_excel::{
    Iso2429CriterionInput, Iso2429ExcelInput, render_iso2429_16sheet_xlsx, render_iso2429_xlsx,
};
pub use iso2429_import::Iso2429ImportReport;
pub use iso2429_import::parse_and_validate_iso2429_xlsx;
pub use iso2429_zip::build_iso2429_12folder_zip;
pub use management_review_docx::render_management_review_docx;
pub use management_review_pack::build_management_review_zip;
pub use management_review_types::{
    BiClusterSummary, CapaSummary, EqaSummary, EquipmentSummary, InventoryFefoSummary,
    IqcSigmaSummary, ManagementReviewInput, MultiLabRow, ValidationLisAlertsSummary,
};
pub use management_review_xlsx::render_management_review_xlsx;
pub use mod002_report::{
    Mod002DossierReportInput, Mod002StudySummary, build_mod002_zip_bundle, render_mod002_docx,
    render_mod002_xlsx,
};
pub use sop_docx_extract::{ExtractedBlock, ExtractedPage, extract_docx_pages};
pub use sop_pdf_extract::extract_pdf_pages;
pub use sop_rag::{RrfScore, SopChunk, SopChunkOptions, chunk_sop_pages, redact_sop_pii, rrf_fuse};
pub use zip_bundle::{ZipEntry, build_zip, build_zip_with_manifest, xml_escape};
pub use zip_read::read_zip_map;
pub fn read_xlsx_entries(
    bytes: &[u8],
) -> Result<std::collections::BTreeMap<String, Vec<u8>>, ReportError> {
    read_zip_map(bytes)
}
