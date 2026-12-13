//! Kiểu **Zero-PII** tuyệt đối (`WEB_SPEC.md §1.1`, `BR-002`, `NFR-015`).
//!
//! Cấm tuyệt đối lưu định danh bệnh nhân: phân đoạn `P|` (ASTM), `PID|` (HL7),
//! số CCCD 12 chữ số hoặc chuỗi gắn nhãn thông tin bệnh nhân.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::error::ApiError;

/// Kiểm tra chuỗi thô (ví dụ khung tin LIS hoặc ghi chú kỹ thuật) không chứa
/// phân đoạn định danh bệnh nhân ASTM (`P|`) hay HL7 (`PID|`).
///
/// Khớp với `CHECK` constraint DB: `raw_payload !~ '(\rP\||^P\||PID\|)'`
/// và chặn bổ sung dòng bắt đầu bằng `\nP|`.
pub fn assert_no_patient_segments(raw: &str) -> Result<(), ApiError> {
    if raw.starts_with("P|") || raw.contains("\rP|") || raw.contains("\nP|") || raw.contains("PID|")
    {
        return Err(ApiError::pii_rejected(
            "Từ chối dữ liệu chứa phân đoạn định danh bệnh nhân (ASTM P| hoặc HL7 PID|).",
        ));
    }
    Ok(())
}

/// Kiểm tra chuỗi có chứa dãy 12 chữ số liên tiếp (dạng số CCCD Việt Nam)
/// hoặc từ khóa định danh bệnh nhân rõ ràng.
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
    if FORBIDDEN_MARKERS.iter().any(|m| lower.contains(m)) {
        return true;
    }

    // Dãy đúng 12 chữ số liên tiếp (không kẹp bởi chữ số khác) — mẫu CCCD VN.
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
        let s = value.into();
        assert_no_patient_segments(&s)?;
        if contains_suspected_patient_pii(&s) {
            return Err(ApiError::pii_rejected(
                "Từ chối dữ liệu nghi ngờ chứa thông tin định danh bệnh nhân (Zero-PII).",
            ));
        }
        Ok(Self(s))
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
    }

    #[test]
    fn rejects_astm_and_hl7_patient_segments() {
        for raw in [
            "P|1||BN001||NGUYEN^VAN^A",
            "H|\\^&|\rP|1||BN001\rO|1|QC1",
            "H|\\^&|\nP|1||BN001",
            "MSH|^~\\&|AU480\rPID|1||001234567890||NGUYEN^A",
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
