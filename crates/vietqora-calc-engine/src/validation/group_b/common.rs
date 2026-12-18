use crate::validation::registry::{ProtocolMetadata, ProtocolVerdict, wrap_protocol_output};
use crate::validation::stats::mean_and_sample_sd;
use crate::{CalcError, ensure_finite};
use serde_json::Value;

pub const MAX_SERIES_LEN: usize = 5_000;

pub fn check_series_len(len: usize) -> Result<(), CalcError> {
    if len > MAX_SERIES_LEN {
        Err(CalcError::InvalidParameter("series_length"))
    } else {
        Ok(())
    }
}

pub fn stats_at_least_two(values: &[f64]) -> Result<(f64, f64), CalcError> {
    if values.len() < 2 {
        return Err(CalcError::InsufficientPairs);
    }
    ensure_finite(values)?;
    mean_and_sample_sd(values)
}

pub fn safe_cv_pct(sd: f64, mean: f64) -> Result<Option<f64>, CalcError> {
    ensure_finite(&[sd, mean])?;
    if mean.abs() <= f64::EPSILON {
        return Ok(None);
    }
    let cv = sd / mean.abs() * 100.0;
    ensure_finite(&[cv])?;
    Ok(Some(cv))
}

pub fn finish_with_warnings(
    meta: &ProtocolMetadata,
    verdict: ProtocolVerdict,
    warnings: Vec<String>,
    metrics: Value,
) -> Value {
    wrap_protocol_output(meta, verdict, warnings, metrics)
}
