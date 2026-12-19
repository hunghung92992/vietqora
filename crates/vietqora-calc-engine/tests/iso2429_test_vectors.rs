//! Test vectors TV-2429 cho scorer thuần Rust.
use vietqora_calc_engine::CalcError;
use vietqora_calc_engine::iso2429::{
    CriterionEvalInput, CriterionStatus, QualityLevel, StarLevel, SubItemEvalInput,
    canonical_evaluation_json, escape_excel_text_cell, load_manifest, quality_level_by_percentage,
    score_cabinet, validate_excel_text_cell,
};

fn all_with(status: CriterionStatus) -> Vec<CriterionEvalInput> {
    load_manifest()
        .expect("manifest test fixture")
        .chapters
        .iter()
        .flat_map(|chapter| chapter.criteria.iter())
        .map(|criterion| CriterionEvalInput {
            criterion_code: criterion.code.clone(),
            status,
            sub_items: criterion
                .sub_items
                .iter()
                .map(|item| SubItemEvalInput {
                    code: item.code.clone(),
                    passed: true,
                })
                .collect(),
            note: None,
        })
        .collect()
}

fn input(code: &str, status: CriterionStatus) -> CriterionEvalInput {
    CriterionEvalInput {
        criterion_code: code.to_owned(),
        status,
        sub_items: Vec::new(),
        note: None,
    }
}

#[test]
fn tv_2429_01_manifest_baseline() {
    let manifest = load_manifest().expect("manifest");
    assert_eq!(manifest.chapters.len(), 12);
    assert_eq!(manifest.criteria_count(), 169);
    assert_eq!(manifest.sub_item_count(), 226);
    assert_eq!(manifest.total_max_score(), 268);
    assert_eq!(manifest.star_count(StarLevel::Star1), 15);
    assert_eq!(manifest.star_count(StarLevel::Star3), 18);
    assert_eq!(
        manifest
            .chapters
            .iter()
            .map(|c| c.total_max_score())
            .collect::<Vec<_>>(),
        vec![23, 10, 21, 13, 30, 13, 23, 57, 11, 14, 21, 32]
    );
    assert_eq!(
        manifest
            .chapters
            .iter()
            .map(|c| c
                .criteria
                .iter()
                .filter(|x| x.star_level == StarLevel::Star1)
                .count())
            .collect::<Vec<_>>(),
        vec![1, 0, 1, 1, 2, 0, 1, 6, 0, 0, 1, 2]
    );
    assert_eq!(
        manifest
            .chapters
            .iter()
            .map(|c| c
                .criteria
                .iter()
                .filter(|x| x.star_level == StarLevel::Star3)
                .count())
            .collect::<Vec<_>>(),
        vec![0, 1, 1, 1, 1, 1, 1, 5, 1, 2, 1, 3]
    );
}

#[test]
fn tv_2429_02_all_dat() {
    let result = score_cabinet(&all_with(CriterionStatus::Dat)).expect("score");
    assert_eq!(result.applied_max, 268.0);
    assert_eq!(result.earned, 268.0);
    assert_eq!(result.percentage, 100.0);
    assert_eq!(result.level_by_score, QualityLevel::Muc5);
    assert_eq!(result.final_level, QualityLevel::Muc5);
}

#[test]
fn tv_2429_03_all_k_and_empty_are_zero() {
    let result = score_cabinet(&all_with(CriterionStatus::KhongDat)).expect("score");
    assert_eq!(result.applied_max, 268.0);
    assert_eq!(result.earned, 0.0);
    assert_eq!(result.percentage, 0.0);
    assert_eq!(result.final_level, QualityLevel::ChuaXepMuc);
    let empty = score_cabinet(&[]).expect("empty score");
    assert_eq!(empty.applied_max, 268.0);
    assert_eq!(empty.percentage, 0.0);
}

#[test]
fn tv_2429_04_partial_requires_half_and_valid_subitems() {
    let criterion = load_manifest()
        .expect("manifest")
        .chapters
        .iter()
        .flat_map(|c| c.criteria.iter())
        .find(|c| c.sub_items.len() == 3)
        .expect("three subitems");
    let mut items: Vec<_> = criterion
        .sub_items
        .iter()
        .map(|i| SubItemEvalInput {
            code: i.code.clone(),
            passed: false,
        })
        .collect();
    items[0].passed = true;
    assert!(
        score_cabinet(&[CriterionEvalInput {
            criterion_code: criterion.code.clone(),
            status: CriterionStatus::MotPhan,
            sub_items: items.clone(),
            note: None
        }])
        .is_err()
    );
    items[1].passed = true;
    assert!(
        score_cabinet(&[CriterionEvalInput {
            criterion_code: criterion.code.clone(),
            status: CriterionStatus::MotPhan,
            sub_items: items.clone(),
            note: None
        }])
        .is_ok()
    );
    assert!(score_cabinet(&[input(&criterion.code, CriterionStatus::MotPhan)]).is_err());
}

#[test]
fn tv_2429_05_kad_removes_score_and_star_requirement() {
    let criterion = load_manifest()
        .expect("manifest")
        .chapters
        .iter()
        .flat_map(|c| c.criteria.iter())
        .find(|c| c.allow_kad)
        .expect("KAD criterion");
    let result =
        score_cabinet(&[input(&criterion.code, CriterionStatus::KhongApDung)]).expect("KAD");
    assert!(result.percentage.is_finite());
    let denied = load_manifest()
        .expect("manifest")
        .chapters
        .iter()
        .flat_map(|c| c.criteria.iter())
        .find(|c| !c.allow_kad)
        .expect("non KAD");
    assert_eq!(
        score_cabinet(&[input(&denied.code, CriterionStatus::KhongApDung)]),
        Err(CalcError::KadNotAllowed)
    );
}

#[test]
fn tv_2429_06_and_07_star_gates_are_explained() {
    let manifest = load_manifest().expect("manifest");
    let star1 = manifest
        .chapters
        .iter()
        .flat_map(|c| c.criteria.iter())
        .find(|c| c.star_level == StarLevel::Star1)
        .expect("1 star");
    let star3 = manifest
        .chapters
        .iter()
        .flat_map(|c| c.criteria.iter())
        .find(|c| c.star_level == StarLevel::Star3)
        .expect("3 star");
    let mut inputs = all_with(CriterionStatus::Dat);
    inputs.retain(|i| i.criterion_code != star1.code && i.criterion_code != star3.code);
    let result = score_cabinet(&inputs).expect("score");
    assert_eq!(result.level_by_score, QualityLevel::Muc5);
    assert_eq!(result.final_level, QualityLevel::ChuaXepMuc);
    assert_eq!(
        result.star_gate_trace.missing_star1_codes,
        vec![star1.code.clone()]
    );
    inputs.push(input(&star1.code, CriterionStatus::Dat));
    let result = score_cabinet(&inputs).expect("score");
    assert_eq!(result.final_level, QualityLevel::Muc2);
    assert_eq!(
        result.star_gate_trace.missing_star3_codes,
        vec![star3.code.clone()]
    );
}

#[test]
fn tv_2429_08_to_09_roundtrip_and_boundary_levels() {
    for (target, expected) in [
        (f64::NAN, QualityLevel::ChuaXepMuc),
        (f64::INFINITY, QualityLevel::ChuaXepMuc),
        (f64::NEG_INFINITY, QualityLevel::ChuaXepMuc),
        (19.99_f64, QualityLevel::ChuaXepMuc),
        (20.0, QualityLevel::Muc1),
        (34.99, QualityLevel::Muc1),
        (35.0, QualityLevel::Muc2),
        (64.99, QualityLevel::Muc2),
        (65.0, QualityLevel::Muc3),
        (84.99, QualityLevel::Muc3),
        (85.0, QualityLevel::Muc4),
        (94.99, QualityLevel::Muc4),
        (95.0, QualityLevel::Muc5),
    ] {
        assert_eq!(quality_level_by_percentage(target), expected);
    }
}

#[test]
fn tv_2429_01_manifest_contains_no_pii() {
    let manifest_json = serde_json::to_string(load_manifest().expect("manifest")).expect("json");
    for marker in ["@", "P|", "PID|", "Bệnh nhân:", "Người đánh giá", "09"] {
        assert!(
            !manifest_json.contains(marker),
            "found forbidden marker {marker}"
        );
    }
    let has_long_digits = manifest_json
        .split(|c: char| !c.is_ascii_digit())
        .any(|run| run.len() >= 10);
    assert!(
        !has_long_digits,
        "manifest must not contain phone/CCCD digit runs"
    );
}

#[test]
fn tv_2429_10_formula_guard_and_canonical_order() {
    for raw in [
        "=SUM(A1)",
        "+cmd",
        "-1+1",
        "@SUM",
        "  =1+1",
        "\t=1+1",
        "\r=1+1",
        "\u{200B}=1+1",
    ] {
        assert_eq!(
            validate_excel_text_cell(raw),
            Err(CalcError::ExcelFormulaInjection)
        );
        assert!(escape_excel_text_cell(raw).starts_with('\''));
    }
    let a = all_with(CriterionStatus::KhongDat);
    let mut b = a.clone();
    b.reverse();
    assert_eq!(
        canonical_evaluation_json(&score_cabinet(&a).expect("a")),
        canonical_evaluation_json(&score_cabinet(&b).expect("b"))
    );
    assert_eq!(
        score_cabinet(&[input("99.99", CriterionStatus::Dat)]),
        Err(CalcError::UnknownCriterion)
    );
    assert_eq!(
        score_cabinet(&[
            input("1.1", CriterionStatus::Dat),
            input("1.1", CriterionStatus::Dat)
        ]),
        Err(CalcError::DuplicateCriterion)
    );
}
