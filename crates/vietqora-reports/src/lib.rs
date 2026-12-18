#![forbid(unsafe_code)]

mod error;
pub mod iso2429_excel;
pub mod iso2429_zip;
pub mod mod002_report;
mod ooxml;
pub mod zip_bundle;

pub use error::ReportError;
pub use iso2429_excel::{Iso2429ExcelInput, render_iso2429_xlsx};
pub use iso2429_zip::build_iso2429_12folder_zip;
pub use mod002_report::{
    Mod002DossierReportInput, Mod002StudySummary, build_mod002_zip_bundle, render_mod002_docx,
    render_mod002_xlsx,
};
pub use zip_bundle::{ZipEntry, build_zip, build_zip_with_manifest, xml_escape};
