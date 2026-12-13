use super::{Observation, ParseError, ParsedFrame};

pub fn parse(raw: &str) -> Result<ParsedFrame, ParseError> {
    let body = raw
        .strip_prefix('\u{0b}')
        .unwrap_or(raw)
        .strip_suffix("\u{1c}\r")
        .or_else(|| raw.strip_suffix('\u{1c}'))
        .unwrap_or(raw);
    let mut observations = Vec::new();
    for segment in body.split(['\r', '\n']).filter(|s| s.starts_with("OBX|")) {
        let fields: Vec<&str> = segment.split('|').collect();
        if fields.len() <= 5 {
            continue;
        }
        let code = fields[3].split('^').next().unwrap_or(fields[3]).trim();
        let raw_value = fields[5].trim().to_owned();
        observations.push(Observation {
            test_code: code.to_owned(),
            value: raw_value.parse().ok(),
            raw_value,
            unit: fields.get(6).map(|s| (*s).to_owned()),
            level: None,
        });
    }
    if observations.is_empty() {
        return Err(ParseError::NoObservations);
    }
    Ok(ParsedFrame {
        format: "HL7",
        observations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mllp_obx() {
        let frame = "\u{0b}MSH|^~\\&\rOBX|1|NM|QC-GLU^Glucose||5.2|mmol/L\r\u{1c}\r";
        let parsed = parse(frame).unwrap();
        assert_eq!(parsed.observations[0].test_code, "QC-GLU");
        assert_eq!(parsed.observations[0].value, Some(5.2));
    }
}
