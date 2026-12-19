use super::DaemonError;
use crate::parser::{Observation, ParsedFrame, parse_frame};
use serde_json::Value;
use uuid::Uuid;

pub(super) fn observation_to_point(
    observation: &Observation,
    chain_id: Uuid,
    equipment_id: Uuid,
    source: &str,
    source_message_id: Uuid,
    measured_at: chrono::DateTime<chrono::Utc>,
) -> Value {
    serde_json::json!({
        "chain_id": chain_id,
        "source": source,
        "source_message_id": source_message_id,
        "measured_at": measured_at,
        "value": observation.value,
        "qual_value": Value::Null,
        "equipment_id": equipment_id,
        "raw_test_code": observation.test_code,
        "qc_sample_pattern": Value::Null,
        "raw_level_code": observation.level,
    })
}

pub(super) fn parse_with_profile(profile: &Value, frame: &str) -> Result<ParsedFrame, DaemonError> {
    let dialect = profile
        .get("dialect")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_uppercase();
    if !matches!(dialect.as_str(), "CUSTOM" | "CUSTOM_REGEX") {
        if let Ok(parsed) = parse_frame(frame) {
            return Ok(parsed);
        }
    }
    let format = profile
        .get("message_format")
        .and_then(Value::as_str)
        .or_else(|| profile.get("dialect").and_then(Value::as_str))
        .unwrap_or("CUSTOM")
        .to_ascii_uppercase();
    let separator = profile
        .get("field_separator")
        .and_then(Value::as_str)
        .unwrap_or("|");
    let terminator = profile
        .get("segment_terminator")
        .and_then(Value::as_str)
        .unwrap_or("\r");
    let mut observations = Vec::new();
    for record in frame.split(terminator).filter(|record| !record.is_empty()) {
        let fields: Vec<&str> = record
            .trim_matches(['\u{0b}', '\u{1c}', '\r', '\n'])
            .split(separator)
            .collect();
        if format == "HL7" && fields.first() == Some(&"OBX") && fields.len() > 5 {
            observations.push(Observation {
                test_code: fields[3]
                    .split('^')
                    .next()
                    .unwrap_or(fields[3])
                    .trim()
                    .to_owned(),
                raw_value: fields[5].trim().to_owned(),
                value: fields[5].trim().parse().ok(),
                unit: fields.get(6).map(|value| (*value).to_owned()),
                level: None,
            });
        } else if format == "ASTM" && fields.first() == Some(&"R") && fields.len() > 3 {
            observations.push(Observation {
                test_code: fields[2]
                    .split('^')
                    .next()
                    .unwrap_or(fields[2])
                    .trim()
                    .to_owned(),
                raw_value: fields[3].trim().to_owned(),
                value: fields[3].trim().parse().ok(),
                unit: fields.get(4).map(|value| (*value).to_owned()),
                level: None,
            });
        }
    }
    if observations.is_empty() {
        return Err(DaemonError::Parse(format!(
            "dialect {format} không đọc được archive"
        )));
    }
    Ok(ParsedFrame {
        format: if format == "HL7" { "HL7" } else { "ASTM" },
        observations,
    })
}
