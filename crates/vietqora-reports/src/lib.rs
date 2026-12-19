#![forbid(unsafe_code)]

mod error;
pub mod iso2429_excel;
pub mod iso2429_import;
mod iso2429_summary;
pub mod iso2429_zip;
pub mod mod002_report;
mod ooxml;
mod xlsx_reader;
pub mod zip_bundle;
mod zip_inflate;
mod zip_read;

pub use error::ReportError;
pub use iso2429_excel::{
    Iso2429CriterionInput, Iso2429ExcelInput, render_iso2429_16sheet_xlsx, render_iso2429_xlsx,
};
pub use iso2429_import::Iso2429ImportReport;
pub use iso2429_import::parse_and_validate_iso2429_xlsx;
pub use iso2429_zip::build_iso2429_12folder_zip;
pub use mod002_report::{
    Mod002DossierReportInput, Mod002StudySummary, build_mod002_zip_bundle, render_mod002_docx,
    render_mod002_xlsx,
};
pub use zip_bundle::{ZipEntry, build_zip, build_zip_with_manifest, xml_escape};
pub use zip_read::read_zip_map;
pub fn read_xlsx_entries(
    bytes: &[u8],
) -> Result<std::collections::BTreeMap<String, Vec<u8>>, ReportError> {
    read_zip_map(bytes)
}
