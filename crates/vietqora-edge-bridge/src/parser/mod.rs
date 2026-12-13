pub mod astm;
pub mod hl7;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    pub test_code: String,
    pub raw_value: String,
    pub value: Option<f64>,
    pub unit: Option<String>,
    pub level: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedFrame {
    pub format: &'static str,
    pub observations: Vec<Observation>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("invalid MLLP frame")]
    InvalidMllp,
    #[error("invalid ASTM frame")]
    InvalidAstm,
    #[error("no result observations")]
    NoObservations,
}

pub fn parse_frame(raw: &str) -> Result<ParsedFrame, ParseError> {
    if raw.contains("MSH|") || raw.starts_with('\u{0b}') {
        hl7::parse(raw)
    } else {
        astm::parse(raw)
    }
}
