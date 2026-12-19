use thiserror::Error;

const PATIENT_SEGMENTS: [&str; 9] = ["P", "PID", "PD1", "NK1", "GT1", "IN1", "PV1", "ORC", "OBR"];
const PII_MARKERS: [&str; 6] = [
    "patient_name",
    "ho_ten_benh_nhan",
    "so_cccd",
    "cccd:",
    "cmnd:",
    "patient_dob",
];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ScrubError {
    #[error("empty frame")]
    Empty,
    #[error("patient identifier segment detected")]
    PatientSegment,
    #[error("frame has no QC content")]
    NoQcContent,
    #[error("scrubbed output still contains patient PII")]
    ResidualPii,
}

fn trim_frame(value: &str) -> &str {
    value.trim_matches(|ch: char| {
        ch.is_whitespace() || matches!(ch, '\u{02}' | '\u{03}' | '\u{17}' | '\u{0b}' | '\u{1c}')
    })
}

fn normalized_kind(value: &str) -> &str {
    let value = trim_frame(value);
    let value = value
        .strip_prefix(|ch: char| ch.is_ascii_digit())
        .unwrap_or(value);
    value.split('|').next().unwrap_or_default()
}

fn is_patient_segment(value: &str) -> bool {
    let kind = normalized_kind(value);
    PATIENT_SEGMENTS
        .iter()
        .any(|blocked| kind.eq_ignore_ascii_case(blocked))
}

fn normalized_records(raw: &str) -> Vec<String> {
    raw.replace("\\r", "\r")
        .replace("\\n", "\n")
        .split(['\r', '\n'])
        .map(|record| clean_record(record).to_owned())
        .collect()
}

fn is_nonempty(value: &str) -> bool {
    !trim_frame(value).is_empty()
}

fn clean_record(value: &str) -> &str {
    trim_frame(value)
}

fn records(raw: &str) -> impl Iterator<Item = String> {
    normalized_records(raw).into_iter()
}

pub fn scrub_hl7(raw: &str) -> Result<String, ScrubError> {
    if raw.trim().is_empty() {
        return Err(ScrubError::Empty);
    }
    let mut kept = Vec::new();
    let mut has_qc = false;
    for segment in records(raw).filter(|segment| is_nonempty(segment)) {
        let clean = clean_record(&segment);
        if is_patient_segment(clean) {
            continue;
        }
        let kind = normalized_kind(clean);
        if kind.eq_ignore_ascii_case("OBX") {
            let fields: Vec<&str> = clean.split('|').collect();
            let sample = fields.get(3).copied().unwrap_or_default();
            if sample.to_ascii_uppercase().contains("QC") {
                has_qc = true;
                kept.push(clean.to_owned());
            }
        } else if !["PV1", "ORC", "OBR"]
            .iter()
            .any(|blocked| kind.eq_ignore_ascii_case(blocked))
        {
            kept.push(clean.to_owned());
        }
    }
    if !has_qc {
        return Err(ScrubError::NoQcContent);
    }
    let scrubbed = kept.join("\r");
    assert_scrubbed_zero_pii(&scrubbed)?;
    Ok(scrubbed)
}

pub fn scrub_astm(raw: &str) -> Result<String, ScrubError> {
    if raw.trim().is_empty() {
        return Err(ScrubError::Empty);
    }
    let mut kept = Vec::new();
    let mut has_qc = false;
    for record in records(raw).filter(|record| is_nonempty(record)) {
        let clean = trim_frame(&record);
        if is_patient_segment(clean) {
            continue;
        }
        let kind = normalized_kind(clean);
        if kind.eq_ignore_ascii_case("R") || kind.eq_ignore_ascii_case("O") {
            if clean.to_ascii_uppercase().contains("QC") {
                has_qc = true;
            }
            kept.push(clean.to_owned());
        } else if kind.eq_ignore_ascii_case("H") || kind.eq_ignore_ascii_case("L") {
            kept.push(clean.to_owned());
        }
    }
    if !has_qc {
        return Err(ScrubError::NoQcContent);
    }
    let scrubbed = kept.join("\r");
    assert_scrubbed_zero_pii(&scrubbed)?;
    Ok(scrubbed)
}

pub fn fallback_scrub_hl7(raw: &str) -> String {
    records(raw)
        .filter(|segment| {
            let clean = clean_record(segment);
            !clean.is_empty() && !is_patient_segment(clean)
        })
        .map(|record| clean_record(&record).to_owned())
        .collect::<Vec<_>>()
        .join("\r")
}

pub fn fallback_scrub_astm(raw: &str) -> String {
    records(raw)
        .filter(|record| {
            let clean = clean_record(record);
            !clean.is_empty() && !is_patient_segment(clean)
        })
        .map(|record| clean_record(&record).to_owned())
        .collect::<Vec<_>>()
        .join("\r")
}

pub fn assert_scrubbed_zero_pii(scrubbed: &str) -> Result<(), ScrubError> {
    if records(scrubbed).any(|record| is_patient_segment(&record)) {
        return Err(ScrubError::ResidualPii);
    }
    let lower = scrubbed.to_ascii_lowercase();
    if PII_MARKERS.iter().any(|marker| lower.contains(marker)) || has_twelve_digits(scrubbed) {
        return Err(ScrubError::ResidualPii);
    }
    Ok(())
}

fn has_twelve_digits(value: &str) -> bool {
    let mut run = 0usize;
    for ch in value.chars() {
        if ch.is_ascii_digit() {
            run += 1;
        } else {
            if run == 12 {
                return true;
            }
            run = 0;
        }
    }
    run == 12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hl7_removes_all_patient_segments_and_keeps_qc() {
        let raw = "MSH|^~\\&\rPID|1||PATIENT\rOBX|1|NM|QC-GLU^Glucose||5.2|mmol/L";
        let scrubbed = scrub_hl7(raw).unwrap();
        assert!(!scrubbed.contains("PATIENT"));
        assert!(scrubbed.contains("QC-GLU"));
    }

    #[test]
    fn astm_removes_framed_patient_record() {
        let raw = "H|\\^&\r\u{02}1p|1||PATIENT\rR|1|QC-GLU^Glucose|5.2|mmol/L\rL|1|N";
        let scrubbed = scrub_astm(raw).unwrap();
        assert!(!scrubbed.contains("PATIENT"));
        assert!(scrubbed.contains("QC-GLU"));
    }
}
