//! CSV serialization with spreadsheet formula-injection protection.
#![forbid(unsafe_code)]

use serde_json::Value;

pub(super) fn csv(value: &Value) -> Vec<u8> {
    let mut out = String::from("pillar,metric,value\n");
    if let Some(pillars) = value.as_object() {
        for (pillar, metrics) in pillars {
            if let Some(items) = metrics.as_object() {
                for (name, value) in items {
                    let cell = value
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| value.to_string());
                    out.push_str(&format!(
                        "{},{},{}\n",
                        safe_csv(pillar),
                        safe_csv(name),
                        safe_csv(&cell)
                    ));
                }
            }
        }
    }
    out.into_bytes()
}

fn safe_csv(value: &str) -> String {
    let cell = if value.starts_with(['=', '+', '-', '@']) {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    format!("\"{}\"", cell.replace('\"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::csv;
    use serde_json::json;

    #[test]
    fn prefixes_formula_cells_and_quotes_csv_fields() {
        let output = String::from_utf8(csv(&json!({"pillar":{"formula":"=1+1","plain":"ok"}})))
            .unwrap_or_default();
        assert!(output.contains("'=1+1"));
        assert!(output.contains("\"ok\""));
    }
}
