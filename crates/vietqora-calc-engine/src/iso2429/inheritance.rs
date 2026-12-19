use crate::CalcError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvidenceScope {
    MultiYear,
    Annual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvidenceLifecycleStatus {
    Active,
    Superseded,
    Archived,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvidenceSourceKind {
    S3,
    Sop,
    LiveLink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnualSlotKey {
    pub chapter_no: u8,
    pub criterion_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub source_id: String,
    pub chapter_no: u8,
    pub criterion_code: String,
    pub evidence_scope: EvidenceScope,
    pub status: EvidenceLifecycleStatus,
    pub source_kind: EvidenceSourceKind,
    pub s3_key: Option<String>,
    pub sha256: Option<String>,
    pub valid_from_year: i32,
    pub valid_until_year: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearTransitionPlan {
    pub target_year: i32,
    pub inherited: Vec<EvidenceRecord>,
    pub annual_missing: Vec<EvidenceRecord>,
    pub cloned_s3_objects: u32,
}

pub fn plan_year_transition(
    target_year: i32,
    previous_items: &[EvidenceRecord],
    annual_required_keys: &[AnnualSlotKey],
) -> Result<YearTransitionPlan, CalcError> {
    if !(1900..=2200).contains(&target_year) {
        return Err(CalcError::InvalidParameter("target_year"));
    }
    let mut inherited: Vec<_> = previous_items
        .iter()
        .filter(|item| {
            item.evidence_scope == EvidenceScope::MultiYear
                && item.status == EvidenceLifecycleStatus::Active
                && item.valid_from_year <= target_year
                && item.valid_until_year.is_none_or(|year| year >= target_year)
        })
        .cloned()
        .collect();
    inherited.sort_by(|left, right| {
        (
            left.chapter_no,
            left.criterion_code.as_str(),
            left.source_id.as_str(),
        )
            .cmp(&(
                right.chapter_no,
                right.criterion_code.as_str(),
                right.source_id.as_str(),
            ))
    });

    let mut annual_missing: Vec<_> = annual_required_keys
        .iter()
        .map(|key| EvidenceRecord {
            source_id: format!(
                "annual-{target_year}-{}-{}",
                key.chapter_no, key.criterion_code
            ),
            chapter_no: key.chapter_no,
            criterion_code: key.criterion_code.clone(),
            evidence_scope: EvidenceScope::Annual,
            status: EvidenceLifecycleStatus::Missing,
            source_kind: EvidenceSourceKind::S3,
            s3_key: None,
            sha256: None,
            valid_from_year: target_year,
            valid_until_year: Some(target_year),
        })
        .collect();
    annual_missing.sort_by(|left, right| {
        (
            left.chapter_no,
            left.criterion_code.as_str(),
            left.source_id.as_str(),
        )
            .cmp(&(
                right.chapter_no,
                right.criterion_code.as_str(),
                right.source_id.as_str(),
            ))
    });
    Ok(YearTransitionPlan {
        target_year,
        inherited,
        annual_missing,
        cloned_s3_objects: 0,
    })
}
