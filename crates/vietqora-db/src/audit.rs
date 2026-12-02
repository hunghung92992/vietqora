//! Bộ ghi & kiểm tra **`Audit Hash Chain`** (`MOD-018`, chuẩn ISO 15189 & 21 CFR Part 11).
//!
//! Công thức chuỗi băm bất biến (`WEB_SPEC.md §3.14` & `IMPLEMENTATION_PLAN.md §2.4`):
//! `H_n = SHA256(prev_hash || '|' || timestamp_rfc3339_nano || '|' || actor_id || '|' || action || '|' || canonical_json(before) || '|' || canonical_json(after))`
//!
//! Chống race condition khi ghi đồng thời: khóa tuần tự theo tenant bằng
//! `pg_advisory_xact_lock(hashtext('audit:' || tenant_id::text))` bên trong [`TenantTx`].

use std::collections::BTreeMap;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use vietqora_domain::{ApiError, AuditRecordInput};

use crate::tenant_tx::TenantTx;

/// Mã băm khởi nguồn (`64` ký tự `'0'`) cho bản ghi `audit_logs` đầu tiên của mỗi Lab.
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Một mục đã lưu trong `audit_logs` dùng để đối chiếu toàn vẹn chuỗi băm.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditHashEntry {
    pub id: i64,
    pub actor_id: Uuid,
    pub action: String,
    pub before_json: Option<serde_json::Value>,
    pub after_json: Option<serde_json::Value>,
    pub prev_hash: String,
    pub current_hash: String,
    pub created_at: DateTime<Utc>,
}

/// Kết quả kiểm tra chuỗi băm kiểm toán (`POST /api/v1/audit-logs/verify-chain`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainVerificationResult {
    pub valid: bool,
    pub checked_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub broken_at_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Tuần tự hóa JSON theo thứ tự khóa tăng dần (deterministic) để băm lại khớp 100%.
pub fn canonical_json(value: Option<&serde_json::Value>) -> String {
    match value {
        None => "null".to_owned(),
        Some(v) => {
            let normalized = sort_json_value(v);
            serde_json::to_string(&normalized).unwrap_or_else(|_| "null".to_owned())
        }
    }
}

fn sort_json_value(v: &serde_json::Value) -> serde_json::Value {
    match v {
        serde_json::Value::Object(map) => {
            let sorted: BTreeMap<String, serde_json::Value> = map
                .iter()
                .map(|(k, val)| (k.clone(), sort_json_value(val)))
                .collect();
            let mut out = serde_json::Map::with_capacity(sorted.len());
            for (k, val) in sorted {
                out.insert(k, val);
            }
            serde_json::Value::Object(out)
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(sort_json_value).collect())
        }
        other => other.clone(),
    }
}

/// Tính `current_hash` (`64` ký tự hex chữ thường) cho một dòng `audit_logs`.
pub fn compute_audit_hash(
    prev_hash: &str,
    created_at: DateTime<Utc>,
    actor_id: Uuid,
    action: &str,
    before_json: Option<&serde_json::Value>,
    after_json: Option<&serde_json::Value>,
) -> String {
    let ts = created_at.to_rfc3339_opts(SecondsFormat::Nanos, true);
    let before = canonical_json(before_json);
    let after = canonical_json(after_json);

    let mut hasher = Sha256::new();
    hasher.update(prev_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(ts.as_bytes());
    hasher.update(b"|");
    hasher.update(actor_id.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(action.as_bytes());
    hasher.update(b"|");
    hasher.update(before.as_bytes());
    hasher.update(b"|");
    hasher.update(after.as_bytes());

    hex::encode(hasher.finalize())
}

/// Kiểm tra tuần tự toàn bộ chuỗi bản ghi `audit_logs` (đã sắp theo `id ASC`).
pub fn verify_chain_entries(entries: &[AuditHashEntry]) -> ChainVerificationResult {
    let mut expected_prev = GENESIS_HASH.to_owned();
    for entry in entries {
        if entry.prev_hash != expected_prev {
            return ChainVerificationResult {
                valid: false,
                checked_count: entries.len(),
                broken_at_id: Some(entry.id),
                reason: Some("prev_hash không khớp current_hash của bản ghi liền trước".to_owned()),
            };
        }
        let recomputed = compute_audit_hash(
            &entry.prev_hash,
            entry.created_at,
            entry.actor_id,
            &entry.action,
            entry.before_json.as_ref(),
            entry.after_json.as_ref(),
        );
        if entry.current_hash != recomputed {
            return ChainVerificationResult {
                valid: false,
                checked_count: entries.len(),
                broken_at_id: Some(entry.id),
                reason: Some("current_hash không khớp nội dung bản ghi (nghi ngờ sửa đổi)".to_owned()),
            };
        }
        expected_prev = entry.current_hash.clone();
    }

    ChainVerificationResult {
        valid: true,
        checked_count: entries.len(),
        broken_at_id: None,
        reason: None,
    }
}

/// Ghi nối tiếp một bản ghi vào `public.audit_logs` trong [`TenantTx`],
/// sử dụng `pg_advisory_xact_lock` theo `tenant_id` để chống đứt chuỗi khi ghi đồng thời.
pub async fn append_audit_log(
    tx: &mut TenantTx<'_>,
    entry: &AuditRecordInput,
) -> Result<i64, ApiError> {
    let tenant_id = tx.tenant_id();
    let actor_id = tx.user_id();
    let actor_is_super = tx.context().actor_is_super();

    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('audit:' || $1))")
        .bind(tenant_id.to_string())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    let prev_hash: String = sqlx::query_scalar(
        "SELECT current_hash FROM public.audit_logs
         WHERE tenant_id = $1
         ORDER BY id DESC
         LIMIT 1",
    )
    .bind(tenant_id)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .unwrap_or_else(|| GENESIS_HASH.to_owned());

    let current_hash = compute_audit_hash(
        &prev_hash,
        entry.created_at,
        actor_id,
        &entry.action,
        entry.before_json.as_ref(),
        entry.after_json.as_ref(),
    );

    let id: i64 = sqlx::query_scalar(
        "INSERT INTO public.audit_logs (
            tenant_id, actor_id, actor_is_super, module_code, action,
            is_high_risk, before_json, after_json, reason, ip_addr,
            prev_hash, current_hash, created_at
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::inet, $11, $12, $13)
         RETURNING id",
    )
    .bind(tenant_id)
    .bind(actor_id)
    .bind(actor_is_super)
    .bind(&entry.module_code)
    .bind(&entry.action)
    .bind(entry.is_high_risk)
    .bind(&entry.before_json)
    .bind(&entry.after_json)
    .bind(&entry.reason)
    .bind(&entry.ip_addr)
    .bind(&prev_hash)
    .bind(&current_hash)
    .bind(entry.created_at)
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn canonical_json_is_key_order_independent() {
        let a = serde_json::json!({ "b": 1, "a": { "z": true, "m": 2 } });
        let b = serde_json::json!({ "a": { "m": 2, "z": true }, "b": 1 });
        assert_eq!(canonical_json(Some(&a)), canonical_json(Some(&b)));
    }

    #[test]
    fn verify_chain_passes_valid_sequence_and_catches_tampering() {
        let actor = Uuid::new_v4();
        let t1 = Utc.with_ymd_and_hms(2026, 12, 2, 10, 0, 0).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 12, 2, 10, 1, 0).unwrap();

        let h1 = compute_audit_hash(
            GENESIS_HASH,
            t1,
            actor,
            "LAB_APPROVED",
            None,
            Some(&serde_json::json!({ "status": "APPROVED" })),
        );
        let h2 = compute_audit_hash(
            &h1,
            t2,
            actor,
            "HARD_LOCK_UNLOCK",
            Some(&serde_json::json!({ "locked": true })),
            Some(&serde_json::json!({ "locked": false })),
        );

        let mut entries = vec![
            AuditHashEntry {
                id: 1,
                actor_id: actor,
                action: "LAB_APPROVED".to_owned(),
                before_json: None,
                after_json: Some(serde_json::json!({ "status": "APPROVED" })),
                prev_hash: GENESIS_HASH.to_owned(),
                current_hash: h1,
                created_at: t1,
            },
            AuditHashEntry {
                id: 2,
                actor_id: actor,
                action: "HARD_LOCK_UNLOCK".to_owned(),
                before_json: Some(serde_json::json!({ "locked": true })),
                after_json: Some(serde_json::json!({ "locked": false })),
                prev_hash: String::new(),
                current_hash: h2,
                created_at: t2,
            },
        ];
        entries[1].prev_hash = entries[0].current_hash.clone();

        let ok = verify_chain_entries(&entries);
        assert!(ok.valid);
        assert_eq!(ok.checked_count, 2);

        // Giả mạo nội dung bản ghi số 1 → phải phát hiện đứt chuỗi ngay tại id = 1.
        entries[0].action = "TAMPERED".to_owned();
        let bad = verify_chain_entries(&entries);
        assert!(!bad.valid);
        assert_eq!(bad.broken_at_id, Some(1));
    }
}
