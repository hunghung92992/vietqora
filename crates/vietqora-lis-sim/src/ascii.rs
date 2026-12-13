pub fn message(malformed: bool) -> String {
    if malformed {
        "QC-GLU,5.2".to_owned()
    } else {
        "QC-GLU,5.2,mmol/L,QC-L1".to_owned()
    }
}
