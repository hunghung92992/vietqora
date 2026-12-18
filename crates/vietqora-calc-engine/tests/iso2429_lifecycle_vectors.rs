use vietqora_calc_engine::CalcError;
use vietqora_calc_engine::iso2429::*;

fn all_rows(status: &str) -> Vec<ExcelImportRow> {
    load_manifest()
        .expect("manifest")
        .chapters
        .iter()
        .flat_map(|chapter| {
            chapter
                .criteria
                .iter()
                .map(move |criterion| ExcelImportRow {
                    chapter_no: chapter.chapter_no,
                    criterion_code: criterion.code.clone(),
                    status_label: status.to_owned(),
                    sub_items: criterion
                        .sub_items
                        .iter()
                        .map(|item| SubItemEvalInput {
                            code: item.code.clone(),
                            passed: true,
                        })
                        .collect(),
                    comment: None,
                    evidence_note: None,
                })
        })
        .collect()
}

fn score_all_dat() -> CabinetScoreResult {
    let inputs = all_rows("Đ")
        .into_iter()
        .map(|row| CriterionEvalInput {
            criterion_code: row.criterion_code,
            status: CriterionStatus::Dat,
            sub_items: row.sub_items,
            note: None,
        })
        .collect::<Vec<_>>();
    score_cabinet(&inputs).expect("score")
}

fn evidence(status: EvidenceLifecycleStatus, until: Option<i32>) -> EvidenceRecord {
    EvidenceRecord {
        source_id: "e-1".to_owned(),
        chapter_no: 1,
        criterion_code: "1.1".to_owned(),
        evidence_scope: EvidenceScope::MultiYear,
        status,
        source_kind: EvidenceSourceKind::S3,
        s3_key: Some("tenant/e-1.pdf".to_owned()),
        sha256: Some("a".repeat(64)),
        valid_from_year: 2026,
        valid_until_year: until,
    }
}

#[test]
fn tv_2429_08_inherits_only_active_multi_year_without_copying_s3() {
    let annual = AnnualSlotKey {
        chapter_no: 3,
        criterion_code: "3.1".to_owned(),
    };
    let items = vec![
        evidence(EvidenceLifecycleStatus::Active, Some(2027)),
        evidence(EvidenceLifecycleStatus::Superseded, None),
        evidence(EvidenceLifecycleStatus::Active, Some(2026)),
    ];
    let first = plan_year_transition(2027, &items, std::slice::from_ref(&annual)).expect("plan");
    let second = plan_year_transition(2027, &items, std::slice::from_ref(&annual)).expect("plan");
    assert_eq!(first, second);
    assert_eq!(first.inherited.len(), 1);
    assert_eq!(first.inherited[0].s3_key, Some("tenant/e-1.pdf".to_owned()));
    assert_eq!(first.inherited[0].sha256, Some("a".repeat(64)));
    assert_eq!(first.cloned_s3_objects, 0);
    assert_eq!(
        first.annual_missing[0].status,
        EvidenceLifecycleStatus::Missing
    );
}

#[test]
fn tv_2429_09_snapshot_hash_is_canonical_and_detects_tampering() {
    let score = score_all_dat();
    let entries = vec![
        PinnedEvidenceEntry {
            id: "b".to_owned(),
            chapter_no: 2,
            criterion_code: "2.1".to_owned(),
            file_name: "b.pdf".to_owned(),
            sha256: "b".repeat(64),
            evidence_scope: "MULTI_YEAR".to_owned(),
            source_kind: "S3".to_owned(),
            sop_version: None,
            valid_at_lock: true,
        },
        PinnedEvidenceEntry {
            id: "a".to_owned(),
            chapter_no: 1,
            criterion_code: "1.1".to_owned(),
            file_name: "a.pdf".to_owned(),
            sha256: "a".repeat(64),
            evidence_scope: "ANNUAL".to_owned(),
            source_kind: "S3".to_owned(),
            sop_version: None,
            valid_at_lock: true,
        },
    ];
    let (payload, hash) =
        build_pinned_snapshot(2026, "cabinet".to_owned(), score, entries).expect("snapshot");
    let mut reordered = payload.clone();
    reordered.pinned_evidence.reverse();
    assert_eq!(
        verify_cabinet_snapshot(&reordered, &hash),
        Ok(SnapshotVerifyStatus::Valid)
    );
    let mut changed = payload;
    changed.pinned_evidence[0].file_name = "changed.pdf".to_owned();
    assert!(matches!(
        verify_cabinet_snapshot(&changed, &hash),
        Ok(SnapshotVerifyStatus::Tampered { .. })
    ));
    assert!(is_valid_sha256_hex(&"a".repeat(64)));
    assert!(!is_valid_sha256_hex(&"A".repeat(64)));
    assert!(!is_valid_sha256_hex("not-a-hash"));
}

#[test]
fn tv_2429_10_excel_import_guards_text_pii_and_status() {
    let metadata = LabMetadataImport {
        fields: vec![("lab_code".to_owned(), "LAB-SYNTHETIC".to_owned())],
    };
    let rows = all_rows("K");
    let imported = validate_excel_import(&metadata, &rows).expect("import");
    let before = score_cabinet(&imported).expect("before");
    let after = score_cabinet(&imported).expect("after");
    assert!(verify_roundtrip_canonical(&before, &after).expect("roundtrip"));
    for value in ["=CMD()", "  +1+1", "\t@SUM"] {
        let mut bad = all_rows("K");
        bad[0].comment = Some(value.to_owned());
        assert_eq!(
            validate_excel_import(&metadata, &bad),
            Err(CalcError::ExcelFormulaInjection)
        );
    }
    let mut legal_note = all_rows("K");
    legal_note[0].comment =
        Some("Quyết định 2429/QĐ-BYT ngày 12/06/2017 và ISO 15189:2022".to_owned());
    assert!(validate_excel_import(&metadata, &legal_note).is_ok());
    for phone in ["0901234567", "090-123-4567", "Liên hệ +84 912 345 678"] {
        let mut pii = all_rows("K");
        pii[0].comment = Some(phone.to_owned());
        assert_eq!(
            validate_excel_import(&metadata, &pii),
            Err(CalcError::InvalidExcelImport)
        );
    }
    let mut invalid = all_rows("UNKNOWN");
    assert_eq!(
        validate_excel_import(&metadata, &invalid),
        Err(CalcError::InvalidExcelImport)
    );
    invalid[0].status_label = "K".to_owned();
    invalid[0].chapter_no = 12;
    assert_eq!(
        validate_excel_import(&metadata, &invalid),
        Err(CalcError::UnknownCriterion)
    );
}
