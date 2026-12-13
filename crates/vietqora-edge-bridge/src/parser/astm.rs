use super::{Observation, ParseError, ParsedFrame};

pub fn parse(raw: &str) -> Result<ParsedFrame, ParseError> {
    let mut observations = Vec::new();
    for record in raw.split(['\r', '\n']).filter(|s| s.starts_with('R')) {
        let fields: Vec<&str> = record
            .trim_matches(['\u{02}', '\u{03}', '\u{17}'])
            .split('|')
            .collect();
        if fields.len() <= 3 {
            continue;
        }
        let test_code = fields
            .get(2)
            .copied()
            .unwrap_or_default()
            .split('^')
            .next()
            .unwrap_or_default()
            .trim();
        let raw_value = fields.get(3).copied().unwrap_or_default().trim().to_owned();
        observations.push(Observation {
            test_code: test_code.to_owned(),
            value: raw_value.parse().ok(),
            raw_value,
            unit: fields.get(4).map(|s| (*s).to_owned()),
            level: None,
        });
    }
    if observations.is_empty() {
        return Err(ParseError::NoObservations);
    }
    Ok(ParsedFrame {
        format: "ASTM",
        observations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_astm_result() {
        let parsed = parse("H|\\^&\rR|1|QC-GLU^Glucose|5.2|mmol/L\rL|1|N").unwrap();
        assert_eq!(parsed.observations[0].test_code, "QC-GLU");
    }
}
