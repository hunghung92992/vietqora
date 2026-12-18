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
}
