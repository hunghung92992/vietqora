use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::WorkerError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupS3Entry {
    pub object_key: String,
    pub sha256: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupManifest {
    pub backup_date: NaiveDate,
    pub schema_migration_count: u32,
    pub table_count: u32,
    pub dump_sha256: String,
    pub s3_objects: Vec<BackupS3Entry>,
    pub locked_cabinets_sha256: String,
}

fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn compute_manifest_sha256(manifest: &BackupManifest) -> Result<String, WorkerError> {
    if !is_valid_sha256_hex(&manifest.dump_sha256)
        || !is_valid_sha256_hex(&manifest.locked_cabinets_sha256)
        || manifest
            .s3_objects
            .iter()
            .any(|entry| entry.object_key.trim().is_empty() || !is_valid_sha256_hex(&entry.sha256))
    {
        return Err(WorkerError::InvalidManifest(
            "invalid SHA-256 or empty S3 object key in backup manifest".to_owned(),
        ));
    }
    let mut canonical = manifest.clone();
    canonical
        .s3_objects
        .sort_by(|left, right| left.object_key.cmp(&right.object_key));
    let encoded = serde_json::to_vec(&canonical)
        .map_err(|error| WorkerError::InvalidManifest(error.to_string()))?;
    Ok(hex::encode(Sha256::digest(encoded)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RestoreDimension {
    DbMigration,
    S3Integrity,
    RlsIsolation,
    AuditAndSnapshot,
    AuthJwksRevocation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreDrillChecks {
    pub db_migration: bool,
    pub s3_integrity: bool,
    pub rls_isolation: bool,
    pub audit_and_snapshot: bool,
    pub auth_jwks_revocation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreDrillReport {
    pub checks: RestoreDrillChecks,
    pub overall_passed: bool,
    pub failed_dimensions: Vec<RestoreDimension>,
    pub audit_action: String,
}

pub fn verify_restore_drill_5dim(checks: RestoreDrillChecks) -> RestoreDrillReport {
    let mut failed_dimensions = Vec::new();
    if !checks.db_migration {
        failed_dimensions.push(RestoreDimension::DbMigration);
    }
    if !checks.s3_integrity {
        failed_dimensions.push(RestoreDimension::S3Integrity);
    }
    if !checks.rls_isolation {
        failed_dimensions.push(RestoreDimension::RlsIsolation);
    }
    if !checks.audit_and_snapshot {
        failed_dimensions.push(RestoreDimension::AuditAndSnapshot);
    }
    if !checks.auth_jwks_revocation {
        failed_dimensions.push(RestoreDimension::AuthJwksRevocation);
    }
    let overall_passed = failed_dimensions.is_empty();
    RestoreDrillReport {
        checks,
        overall_passed,
        failed_dimensions,
        audit_action: if overall_passed {
            "RESTORE_PASSED"
        } else {
            "RESTORE_FAILED"
        }
        .to_owned(),
    }
}
