use super::types::CabinetScoreResult;
use crate::CalcError;
use hex::encode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedEvidenceEntry {
    pub id: String,
    pub chapter_no: u8,
    pub criterion_code: String,
    pub file_name: String,
    pub sha256: String,
    pub evidence_scope: String,
    pub source_kind: String,
    pub sop_version: Option<String>,
    pub valid_at_lock: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CabinetSnapshotPayload {
    pub fiscal_year: i32,
    pub cabinet_id: String,
    pub score_result: CabinetScoreResult,
    pub pinned_evidence: Vec<PinnedEvidenceEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotVerifyStatus {
    Valid,
    Tampered { expected: String, actual: String },
}

pub fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn build_pinned_snapshot(
    fiscal_year: i32,
    cabinet_id: String,
    score_result: CabinetScoreResult,
    mut pinned_evidence: Vec<PinnedEvidenceEntry>,
) -> Result<(CabinetSnapshotPayload, String), CalcError> {
    if fiscal_year < 2020
        || cabinet_id.is_empty()
        || !pinned_evidence
            .iter()
            .any(|entry| entry.evidence_scope == "ANNUAL")
        || pinned_evidence.iter().any(|entry| {
            !is_valid_sha256_hex(&entry.sha256)
                || !entry.valid_at_lock
                || !matches!(entry.evidence_scope.as_str(), "ANNUAL" | "MULTI_YEAR")
                || !matches!(entry.source_kind.as_str(), "S3" | "SOP" | "LIVE_LINK")
                || entry.evidence_scope == "ANNUAL" && entry.file_name.trim().is_empty()
        })
    {
        return Err(CalcError::InvalidSnapshot);
    }
    pinned_evidence.sort_by(|left, right| {
        (
            left.chapter_no,
            left.criterion_code.as_str(),
            left.id.as_str(),
        )
            .cmp(&(
                right.chapter_no,
                right.criterion_code.as_str(),
                right.id.as_str(),
            ))
    });
    let payload = CabinetSnapshotPayload {
        fiscal_year,
        cabinet_id,
        score_result,
        pinned_evidence,
    };
    let hash = snapshot_hash(&payload)?;
    Ok((payload, hash))
}

pub fn verify_cabinet_snapshot(
    payload: &CabinetSnapshotPayload,
    stored_hash: &str,
) -> Result<SnapshotVerifyStatus, CalcError> {
    if !is_valid_sha256_hex(stored_hash) {
        return Err(CalcError::InvalidSnapshot);
    }
    let actual = snapshot_hash(payload)?;
    let matches = stored_hash
        .as_bytes()
        .iter()
        .zip(actual.as_bytes())
        .fold(0u8, |difference, (expected, computed)| {
            difference | (expected ^ computed)
        })
        == 0
        && stored_hash.len() == actual.len();
    if matches {
        Ok(SnapshotVerifyStatus::Valid)
    } else {
        Ok(SnapshotVerifyStatus::Tampered {
            expected: stored_hash.to_owned(),
            actual,
        })
    }
}

fn snapshot_hash(payload: &CabinetSnapshotPayload) -> Result<String, CalcError> {
    let mut canonical = payload.clone();
    canonical.pinned_evidence.sort_by(|left, right| {
        (
            left.chapter_no,
            left.criterion_code.as_str(),
            left.id.as_str(),
        )
            .cmp(&(
                right.chapter_no,
                right.criterion_code.as_str(),
                right.id.as_str(),
            ))
    });
    let json = serde_json::to_vec(&canonical).map_err(|_| CalcError::CanonicalJsonFailed)?;
    Ok(encode(Sha256::digest(json)))
}
