pub fn message(with_pii: bool, malformed: bool) -> String {
    let mut records = vec!["H|\\^&|||VIETQORA|SIM".to_owned()];
    if with_pii {
        records.push("P|1||PATIENT-PII||NGUYEN^TEST".to_owned());
    }
    records.push("O|1|QC-L1-001".to_owned());
    records.push(if malformed {
        // Deliberately use a non-standard field separator. The frame is
        // capture-safe but fails the default parser until a matching dialect
        // profile is hot-reloaded by the Replay worker.
        "R;1;QC-GLU^Glucose;5.2;mmol/L".to_owned()
    } else {
        "R|1|QC-GLU^Glucose|5.2|mmol/L".to_owned()
    });
    records.push("L|1|N".to_owned());
    records.join("\r")
}
