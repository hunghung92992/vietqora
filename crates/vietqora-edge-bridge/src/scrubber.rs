use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ScrubError {
    #[error("empty frame")]
    Empty,
    #[error("patient identifier segment detected")]
    PatientSegment,
    #[error("frame has no QC content")]
    NoQcContent,
}

pub fn scrub_hl7(raw: &str) -> Result<String, ScrubError> {
    if raw.trim().is_empty() {
        return Err(ScrubError::Empty);
    }
    let mut kept = Vec::new();
    let mut has_qc = false;
    for segment in raw.split(['\r', '\n']).filter(|s| !s.is_empty()) {
        let kind = segment.split('|').next().unwrap_or_default();
        if kind == "PID" || kind == "P" {
            continue;
        }
        if kind == "OBX" {
            let fields: Vec<&str> = segment.split('|').collect();
            let sample = fields.get(3).copied().unwrap_or_default();
            if sample.to_ascii_uppercase().contains("QC") {
                has_qc = true;
                kept.push(segment);
            }
        } else if kind != "PV1" && kind != "ORC" && kind != "OBR" {
            kept.push(segment);
        }
    }
    if !has_qc {
        return Err(ScrubError::NoQcContent);
    }
    Ok(kept.join("\r"))
}

pub fn scrub_astm(raw: &str) -> Result<String, ScrubError> {
    if raw.trim().is_empty() {
        return Err(ScrubError::Empty);
    }
    let mut kept = Vec::new();
    let mut has_qc = false;
    for record in raw.split(['\r', '\n']).filter(|s| !s.is_empty()) {
        let clean = record.trim_matches(['\u{02}', '\u{03}', '\u{17}']);
        if clean.starts_with('P') {
            continue;
        }
        if clean.starts_with('R') || clean.starts_with('O') {
            if clean.to_ascii_uppercase().contains("QC") {
                has_qc = true;
            }
            kept.push(clean);
        } else if clean.starts_with('H') || clean.starts_with('L') {
            kept.push(clean);
        }
    }
    if !has_qc {
        return Err(ScrubError::NoQcContent);
    }
    Ok(kept.join("\r"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hl7_removes_pid_and_keeps_qc() {
        let raw = "MSH|^~\\&\rPID|1||PATIENT\rOBX|1|NM|QC-GLU^Glucose||5.2|mmol/L";
        let scrubbed = scrub_hl7(raw).unwrap();
        assert!(!scrubbed.contains("PATIENT"));
        assert!(scrubbed.contains("QC-GLU"));
    }

    #[test]
    fn astm_removes_patient_record() {
        let raw = "H|\\^&\rP|1||PATIENT\rR|1|QC-GLU^Glucose|5.2|mmol/L\rL|1|N";
        let scrubbed = scrub_astm(raw).unwrap();
        assert!(!scrubbed.contains("PATIENT"));
        assert!(scrubbed.contains("QC-GLU"));
    }
}
