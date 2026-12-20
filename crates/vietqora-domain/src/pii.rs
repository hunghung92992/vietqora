//! Kiểu **Zero-PII** tuyệt đối (`WEB_SPEC.md §1.1`, `BR-002`, `NFR-015`).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::error::ApiError;

const PATIENT_SEGMENTS: [&str; 6] = ["P", "PID", "PD1", "NK1", "GT1", "IN1"];
const EMBEDDED_HL7_SEGMENTS: [&str; 5] = ["PID|", "PD1|", "NK1|", "GT1|", "IN1|"];

fn trim_frame_markers(value: &str) -> &str {
    value.trim_matches(|ch: char| {
        ch.is_whitespace() || matches!(ch, '\u{02}' | '\u{03}' | '\u{17}' | '\u{0b}' | '\u{1c}')
    })
}

fn segment_kind(segment: &str) -> Option<&str> {
    let clean = trim_frame_markers(segment);
    let clean = clean
        .strip_prefix(|ch: char| ch.is_ascii_digit())
        .unwrap_or(clean);
    clean
        .split_once('|')
        .map(|(kind, _)| kind)
        .filter(|kind| !kind.is_empty())
}

fn normalized_input(raw: &str) -> String {
    raw.replace("\\r", "\r").replace("\\n", "\n")
}

/// Reject all patient identity records, including case, framing, embedded HL7 segments, and escaped separators.
pub fn assert_no_patient_segments(raw: &str) -> Result<(), ApiError> {
    let normalized = normalized_input(raw);
    let upper = normalized.to_ascii_uppercase();
    let has_embedded_hl7 = EMBEDDED_HL7_SEGMENTS.iter().any(|seg| upper.contains(seg));
    let has_line_segment = normalized
        .split(['\r', '\n'])
        .filter_map(segment_kind)
        .any(|kind| {
            PATIENT_SEGMENTS
                .iter()
                .any(|blocked| kind.eq_ignore_ascii_case(blocked))
        });
    if has_embedded_hl7 || has_line_segment {
        return Err(ApiError::pii_rejected(
            "Từ chối dữ liệu chứa phân đoạn định danh bệnh nhân (Zero-PII).",
        ));
    }
    Ok(())
}

fn contains_suspected_patient_pii(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    const FORBIDDEN_MARKERS: [&str; 6] = [
        "patient_name",
        "patient_dob",
        "ho_ten_benh_nhan",
        "so_cccd",
        "cccd:",
        "cmnd:",
    ];
    if FORBIDDEN_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
    {
        return true;
    }
    let mut consecutive_digits = 0usize;
    for ch in value.chars() {
        if ch.is_ascii_digit() {
            consecutive_digits += 1;
        } else {
            if consecutive_digits == 12 {
                return true;
            }
            consecutive_digits = 0;
        }
    }
    consecutive_digits == 12
}

/// Chuỗi đã được kiểm định **Zero-PII** ngay tại tầng miền (Newtype).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, sqlx::Type)]
#[sqlx(transparent)]
#[serde(transparent)]
pub struct ZeroPiiString(String);

impl From<String> for ZeroPiiString {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<ZeroPiiString> for String {
    fn from(value: ZeroPiiString) -> Self {
        value.0
    }
}

impl ZeroPiiString {
    pub fn try_new(value: impl Into<String>) -> Result<Self, ApiError> {
        let value = value.into();
        assert_no_patient_segments(&value)?;
        if contains_suspected_patient_pii(&value) {
            return Err(ApiError::pii_rejected(
                "Từ chối dữ liệu nghi ngờ chứa thông tin định danh bệnh nhân (Zero-PII).",
            ));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl fmt::Display for ZeroPiiString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ZeroPiiString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::try_new(raw).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn accepts_anonymous_qc_identifier() {
        let ok = ZeroPiiString::try_new("QC-L1-BIO-2026-001").unwrap();
        assert_eq!(ok.as_str(), "QC-L1-BIO-2026-001");
        assert!(ZeroPiiString::try_new("P").is_ok());
    }

    #[test]
    fn rejects_patient_segment_variants() {
        for raw in [
            "P|1||BN001||NGUYEN^VAN^A",
            "  p|1||BN001",
            "\u{02}1p|1||BN001",
            "H|\\^&|\rPD1|1||BN001\rO|1|QC1",
            "MSH|^~\\&|AU480\\rpid|1||001234567890||NGUYEN^A",
            "MSH|^~\\&|AU480\nNK1|1||BN001",
            "GT1|1||BN001",
            "IN1|1||BN001",
            "Khung tin lỗi PID|1||BN001^NGUYEN^VAN^A",
            "Khung tin lỗi pid|1||BN001",
        ] {
            let err = ZeroPiiString::try_new(raw).unwrap_err();
            assert_eq!(err.code, ErrorCode::PiiRejected);
            assert_eq!(err.status, 422);
        }
    }

    #[test]
    fn rejects_cccd_and_explicit_pii_markers() {
        assert_eq!(
            ZeroPiiString::try_new("Mau BN 079095012345")
                .unwrap_err()
                .code,
            ErrorCode::PiiRejected
        );
        assert_eq!(
            ZeroPiiString::try_new("patient_name=Nguyen Van A")
                .unwrap_err()
                .code,
            ErrorCode::PiiRejected
        );
    }

    #[test]
    fn deserialize_enforces_zero_pii() {
        let err = serde_json::from_str::<ZeroPiiString>("\"PID|1||BN\"").unwrap_err();
        assert!(err.to_string().contains("PiiRejected"));
    }
}
