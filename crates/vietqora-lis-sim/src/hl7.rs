pub fn message(with_pii: bool, malformed: bool) -> String {
    let mut segments =
        vec!["MSH|^~\\&|VIETQORA|SIM|EDGE|LAB|20261211||ORU^R01|SIM-1|P|2.5".to_owned()];
    if with_pii {
        segments.push("PID|1||PATIENT-PII||NGUYEN^TEST".to_owned());
    }
    segments.push(if malformed {
        // Syntactically incomplete OBX: retained by capture-first and
        // recoverable after a corrected dialect profile.
        "OBX;1;NM;QC-GLU^Glucose;;5.2;mmol/L".to_owned()
    } else {
        "OBX|1|NM|QC-GLU^Glucose||5.2|mmol/L|||F".to_owned()
    });
    format!("\u{0b}{}\r\u{1c}\r", segments.join("\r"))
}
