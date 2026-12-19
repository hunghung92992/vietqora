use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReportError {
    #[error("invalid report input: {0}")]
    InvalidInput(String),
    #[error("formula injection detected in report text")]
    FormulaInjection,
    #[error("zero-PII policy violation: {0}")]
    ZeroPiiViolation(String),
    #[error("ZIP build failed: {0}")]
    ZipBuildError(String),
    #[error("calculation engine error: {0}")]
    CalcEngine(String),
    #[error("unsafe XML content")]
    UnsafeXml,
    #[error("ZIP bomb or output limit exceeded")]
    ZipBombLimitExceeded,
    #[error("ZIP limit exceeded: {0}")]
    ZipLimitExceeded(String),
    #[error("duplicate ZIP entry: {0}")]
    DuplicateZipEntry(String),
    #[error("unsafe ZIP path: {0}")]
    UnsafeZipPath(String),
    #[error("unsupported ZIP compression method: {0}")]
    UnsupportedZipCompression(u16),
    #[error("ZIP CRC mismatch: {0}")]
    ZipCrcMismatch(String),
}
