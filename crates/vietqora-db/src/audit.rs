//! Bộ ghi & kiểm tra **`Audit Hash Chain`** (`MOD-018`, chuẩn ISO 15189 & 21 CFR Part 11).
//!
//! Công thức chuỗi băm bất biến (`WEB_SPEC.md §3.14` & `IMPLEMENTATION_PLAN.md §2.4`):
//! `H_n = SHA256(prev_hash || '|' || timestamp_rfc3339_micros || '|' || actor_id || '|' || action || '|' || canonical_json(before) || '|' || canonical_json(after))`
//!
//! Chống race condition khi ghi đồng thời: khóa tuần tự theo tenant bằng
//! `pg_advisory_xact_lock(hashtextextended('audit:' || tenant_id::text, 0))` bên trong [`TenantTx`].

use std::collections::BTreeMap;

use chrono::{DateTime, SecondsFormat, Timelike, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use vietqora_domain::{ApiError, AuditRecordInput};

use crate::tenant_tx::TenantTx;

/// Mã băm khởi nguồn (`64` ký tự `'0'`) cho bản ghi `audit_logs` đầu tiên của mỗi Lab.
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

const VERIFY_BATCH_SIZE: i64 = 1000;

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

/// Bản ghi đầy đủ đọc từ `public.audit_logs` phục vụ API `GET /api/v1/audit-logs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditLogRecord {
    pub id: i64,
    pub tenant_id: Uuid,
    pub actor_id: Uuid,
    pub actor_is_super: bool,
    pub module_code: String,
    pub action: String,
    pub is_high_risk: bool,
    pub before_json: Option<serde_json::Value>,
    pub after_json: Option<serde_json::Value>,
    pub reason: Option<String>,
    pub ip_addr: Option<String>,
    pub prev_hash: String,
    pub current_hash: String,
    pub created_at: DateTime<Utc>,
}

/// Bộ lọc truy vấn `public.audit_logs` trong phạm vi Lab hiện tại.
#[derive(Debug, Clone, Default)]
pub struct AuditLogFilter {
    pub module_code: Option<String>,
    pub action: Option<String>,
    pub is_high_risk: Option<bool>,
    pub actor_id: Option<Uuid>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub limit: i64,
    pub offset: i64,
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

/// Chuẩn hóa mốc thời gian về đúng độ phân giải microsecond của PostgreSQL `TIMESTAMPTZ`
/// để đảm bảo băm lại sau khi đọc từ CSDL khớp 100% từng bit.
pub fn normalize_audit_timestamp(dt: DateTime<Utc>) -> DateTime<Utc> {
    let micros = dt.timestamp_subsec_micros();
    dt.with_nanosecond(micros * 1_000).unwrap_or(dt)
}

/// Ẩn đệ quy các trường bí mật (`password_hash`, `totp_secret_enc`, `secret_key`, token...)
/// trước khi băm và ghi vào `audit_logs`.
pub fn redact_sensitive_json(value: Option<&serde_json::Value>) -> Option<serde_json::Value> {
    value.map(redact_value)
}

fn is_sensitive_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k.contains("password")
        || k.contains("passwd")
        || k.contains("passphrase")
        || k.contains("secret")
        || k.contains("private_key")
        || k.contains("api_key")
        || k.contains("access_key")
        || k.contains("signing_key")
        || k.contains("enc_key")
        || k.contains("token")
        || k.contains("credential")
        || k.contains("otpauth")
        || k.contains("totp_code")
        || k.contains("recovery_code")
        || k.contains("backup_code")
        || k.contains("x-amz-signature")
        || matches!(
            k.as_str(),
            "jwt" | "bearer" | "authorization" | "cookie" | "set-cookie"
        )
}

fn redact_value(v: &serde_json::Value) -> serde_json::Value {
    match v {
        serde_json::Value::Object(map) => {
            let mut out = serde_json::Map::with_capacity(map.len());
            for (k, val) in map {
                if is_sensitive_key(k) {
                    out.insert(k.clone(), serde_json::Value::String("<redacted>".to_owned()));
                } else {
                    out.insert(k.clone(), redact_value(val));
                }
            }
            serde_json::Value::Object(out)
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(redact_value).collect())
        }
        other => other.clone(),
    }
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
        serde_json::Value::Number(num) => {
            // PostgreSQL `jsonb` (kiểu `numeric`) không có `-0.0` (chuyển thành `0.0`).
            // Chuẩn hóa `-0.0` -> `0.0` để tránh lệch hash vĩnh viễn sau khi đọc lại từ `jsonb`.
            if let Some(f) = num.as_f64()
                && f == 0.0
                && f.is_sign_negative()
                && let Some(pos_zero) = serde_json::Number::from_f64(0.0)
            {
                return serde_json::Value::Number(pos_zero);
            }
            serde_json::Value::Number(num.clone())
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
    let ts = normalize_audit_timestamp(created_at).to_rfc3339_opts(SecondsFormat::Micros, true);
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

/// Bộ xác minh chuỗi băm tăng dần (dùng chung cho cả in-memory lẫn đọc theo lô từ CSDL).
struct ChainVerifier {
    expected_prev: String,
    checked_count: usize,
}

impl ChainVerifier {
    fn new() -> Self {
        Self {
            expected_prev: GENESIS_HASH.to_owned(),
            checked_count: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        id: i64,
        actor_id: Uuid,
        action: &str,
        before_json: Option<&serde_json::Value>,
        after_json: Option<&serde_json::Value>,
        prev_hash: &str,
        current_hash: &str,
        created_at: DateTime<Utc>,
    ) -> Result<(), ChainVerificationResult> {
        self.checked_count += 1;

        if prev_hash != self.expected_prev {
            return Err(ChainVerificationResult {
                valid: false,
                checked_count: self.checked_count,
                broken_at_id: Some(id),
                reason: Some(
                    "prev_hash không khớp current_hash của bản ghi liền trước".to_owned(),
                ),
            });
        }

        let recomputed = compute_audit_hash(
            prev_hash,
            created_at,
            actor_id,
            action,
            before_json,
            after_json,
        );
        if current_hash != recomputed {
            return Err(ChainVerificationResult {
                valid: false,
                checked_count: self.checked_count,
                broken_at_id: Some(id),
                reason: Some(
                    "current_hash không khớp nội dung bản ghi (nghi ngờ sửa đổi)".to_owned(),
                ),
            });
        }

        self.expected_prev = current_hash.to_owned();
        Ok(())
    }

    fn finish(self) -> ChainVerificationResult {
        ChainVerificationResult {
            valid: true,
            checked_count: self.checked_count,
            broken_at_id: None,
            reason: None,
        }
    }
}

/// Kiểm tra tuần tự toàn bộ chuỗi bản ghi `audit_logs` (đã sắp theo `id ASC`).
pub fn verify_chain_entries(entries: &[AuditHashEntry]) -> ChainVerificationResult {
    let mut verifier = ChainVerifier::new();
    for entry in entries {
        if let Err(broken) = verifier.step(
            entry.id,
            entry.actor_id,
            &entry.action,
            entry.before_json.as_ref(),
            entry.after_json.as_ref(),
            &entry.prev_hash,
            &entry.current_hash,
            entry.created_at,
        ) {
            return broken;
        }
    }
    verifier.finish()
}

/// Ghi nối tiếp một bản ghi vào `public.audit_logs` trong [`TenantTx`],
/// sử dụng `pg_advisory_xact_lock` (64-bit) theo `tenant_id` để chống đứt chuỗi khi ghi đồng thời.
pub async fn append_audit_log(
    tx: &mut TenantTx<'_>,
    entry: &AuditRecordInput,
) -> Result<i64, ApiError> {
    let tenant_id = tx.tenant_id();
    let actor_id = tx.user_id();
    let actor_is_super = tx.context().actor_is_super();

    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('audit:' || $1, 0))")
        .bind(tenant_id.to_string())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %tenant_id, "append_audit_log: lỗi pg_advisory_xact_lock");
            ApiError::database_unavailable()
        })?;

    let prev_hash: String = sqlx::query_scalar(
        "SELECT current_hash FROM public.audit_logs
         WHERE tenant_id = $1
         ORDER BY id DESC
         LIMIT 1",
    )
    .bind(tenant_id)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "append_audit_log: lỗi đọc prev_hash");
        ApiError::database_unavailable()
    })?
    .unwrap_or_else(|| GENESIS_HASH.to_owned());

    let normalized_ts = normalize_audit_timestamp(entry.created_at);
    // Vừa ẩn trường nhạy cảm, vừa chuẩn hóa `-0.0` -> `0.0` trước khi băm và ghi `jsonb`
    let safe_before = redact_sensitive_json(entry.before_json.as_ref()).map(|v| sort_json_value(&v));
    let safe_after = redact_sensitive_json(entry.after_json.as_ref()).map(|v| sort_json_value(&v));
    let valid_ip = entry
        .ip_addr
        .as_deref()
        .map(str::trim)
        .filter(|s| s.parse::<std::net::IpAddr>().is_ok())
        .map(str::to_owned);

    let current_hash = compute_audit_hash(
        &prev_hash,
        normalized_ts,
        actor_id,
        &entry.action,
        safe_before.as_ref(),
        safe_after.as_ref(),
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
    .bind(&safe_before)
    .bind(&safe_after)
    .bind(&entry.reason)
    .bind(&valid_ip)
    .bind(&prev_hash)
    .bind(&current_hash)
    .bind(normalized_ts)
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, action = %entry.action, "append_audit_log: lỗi INSERT audit_logs");
        ApiError::database_unavailable()
    })?;

    Ok(id)
}

/// Truy vấn danh sách `public.audit_logs` của Lab hiện tại qua [`TenantTx`] RLS (hỗ trợ lọc & phân trang).
pub async fn query_audit_logs(
    tx: &mut TenantTx<'_>,
    filter: &AuditLogFilter,
) -> Result<(Vec<AuditLogRecord>, i64), ApiError> {
    let tenant_id = tx.tenant_id();

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT count(*)
        FROM public.audit_logs
        WHERE tenant_id = $1
          AND ($2::text IS NULL OR module_code = $2)
          AND ($3::text IS NULL OR action = $3)
          AND ($4::bool IS NULL OR is_high_risk = $4)
          AND ($5::uuid IS NULL OR actor_id = $5)
          AND ($6::timestamptz IS NULL OR created_at >= $6)
          AND ($7::timestamptz IS NULL OR created_at <= $7)
        "#,
    )
    .bind(tenant_id)
    .bind(&filter.module_code)
    .bind(&filter.action)
    .bind(filter.is_high_risk)
    .bind(filter.actor_id)
    .bind(filter.from)
    .bind(filter.to)
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "query_audit_logs: lỗi đếm audit_logs");
        ApiError::database_unavailable()
    })?;

    type AuditRow = (
        i64,
        Uuid,
        Uuid,
        bool,
        String,
        String,
        bool,
        Option<serde_json::Value>,
        Option<serde_json::Value>,
        Option<String>,
        Option<String>,
        String,
        String,
        DateTime<Utc>,
    );

    let rows: Vec<AuditRow> = sqlx::query_as(
        r#"
        SELECT
            id, tenant_id, actor_id, actor_is_super, module_code, action,
            is_high_risk, before_json, after_json, reason, host(ip_addr),
            prev_hash, current_hash, created_at
        FROM public.audit_logs
        WHERE tenant_id = $1
          AND ($2::text IS NULL OR module_code = $2)
          AND ($3::text IS NULL OR action = $3)
          AND ($4::bool IS NULL OR is_high_risk = $4)
          AND ($5::uuid IS NULL OR actor_id = $5)
          AND ($6::timestamptz IS NULL OR created_at >= $6)
          AND ($7::timestamptz IS NULL OR created_at <= $7)
        ORDER BY id DESC
        LIMIT $8 OFFSET $9
        "#,
    )
    .bind(tenant_id)
    .bind(&filter.module_code)
    .bind(&filter.action)
    .bind(filter.is_high_risk)
    .bind(filter.actor_id)
    .bind(filter.from)
    .bind(filter.to)
    .bind(filter.limit)
    .bind(filter.offset)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "query_audit_logs: lỗi đọc audit_logs");
        ApiError::database_unavailable()
    })?;

    let records = rows
        .into_iter()
        .map(|r| AuditLogRecord {
            id: r.0,
            tenant_id: r.1,
            actor_id: r.2,
            actor_is_super: r.3,
            module_code: r.4,
            action: r.5,
            is_high_risk: r.6,
            before_json: r.7,
            after_json: r.8,
            reason: r.9,
            ip_addr: r.10,
            prev_hash: r.11,
            current_hash: r.12,
            created_at: r.13,
        })
        .collect();

    Ok((records, total))
}

/// Đọc tuần tự toàn bộ `audit_logs` của Lab hiện tại theo từng lô `1000` bản ghi
/// bên trong [`TenantTx`] RLS và xác minh tính toàn vẹn chuỗi băm từ `GENESIS_HASH`.
pub async fn verify_tenant_chain(
    tx: &mut TenantTx<'_>,
) -> Result<ChainVerificationResult, ApiError> {
    let tenant_id = tx.tenant_id();

    type HashRow = (
        i64,
        Uuid,
        String,
        Option<serde_json::Value>,
        Option<serde_json::Value>,
        String,
        String,
        DateTime<Utc>,
    );

    let mut verifier = ChainVerifier::new();
    let mut last_id: i64 = 0;

    loop {
        let rows: Vec<HashRow> = sqlx::query_as(
            r#"
            SELECT
                id, actor_id, action, before_json, after_json,
                prev_hash, current_hash, created_at
            FROM public.audit_logs
            WHERE tenant_id = $1 AND id > $2
            ORDER BY id ASC
            LIMIT $3
            "#,
        )
        .bind(tenant_id)
        .bind(last_id)
        .bind(VERIFY_BATCH_SIZE)
        .fetch_all(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %tenant_id, "verify_tenant_chain: lỗi đọc lô audit_logs");
            ApiError::database_unavailable()
        })?;

        if rows.is_empty() {
            break;
        }

        let batch_len = rows.len() as i64;
        for (id, actor_id, action, before_json, after_json, prev_hash, current_hash, created_at) in
            rows
        {
            last_id = id;
            if let Err(broken) = verifier.step(
                id,
                actor_id,
                &action,
                before_json.as_ref(),
                after_json.as_ref(),
                &prev_hash,
                &current_hash,
                created_at,
            ) {
                return Ok(broken);
            }
        }

        if batch_len < VERIFY_BATCH_SIZE {
            break;
        }
    }

    Ok(verifier.finish())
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

    #[test]
    fn normalizes_timestamp_to_postgres_microsecond_precision() {
        let actor = Uuid::new_v4();
        let with_nanos = Utc
            .with_ymd_and_hms(2026, 12, 2, 10, 0, 0)
            .unwrap()
            + chrono::Duration::nanoseconds(123_456_789);
        let pg_micros = Utc
            .with_ymd_and_hms(2026, 12, 2, 10, 0, 0)
            .unwrap()
            + chrono::Duration::microseconds(123_456);

        assert_eq!(normalize_audit_timestamp(with_nanos), pg_micros);
        assert_eq!(
            compute_audit_hash(GENESIS_HASH, with_nanos, actor, "ACT", None, None),
            compute_audit_hash(GENESIS_HASH, pg_micros, actor, "ACT", None, None)
        );
    }

    #[test]
    fn redacts_sensitive_credentials_recursively_before_audit() {
        let raw = serde_json::json!({
            "email": "qa@lab.vn",
            "password_hash": "$2b$12$secret",
            "totp_secret_enc": "v1:ciphertext",
            "totp_enabled": true,
            "nested": {
                "s3_secret_key": "sk_live_123",
                "refresh_token": "tok_abc",
                "safe_flag": "VIEW_EXPORT_AUDIT_LOGS"
            },
            "items": [
                { "otpauth_uri": "otpauth://totp/...", "role": "QA" }
            ]
        });
        let clean = redact_sensitive_json(Some(&raw)).unwrap();
        assert_eq!(clean["email"], "qa@lab.vn");
        assert_eq!(clean["totp_enabled"], true);
        assert_eq!(clean["password_hash"], "<redacted>");
        assert_eq!(clean["totp_secret_enc"], "<redacted>");
        assert_eq!(clean["nested"]["s3_secret_key"], "<redacted>");
        assert_eq!(clean["nested"]["refresh_token"], "<redacted>");
        assert_eq!(clean["nested"]["safe_flag"], "VIEW_EXPORT_AUDIT_LOGS");
        assert_eq!(clean["items"][0]["otpauth_uri"], "<redacted>");
        assert_eq!(clean["items"][0]["role"], "QA");
    }

    #[test]
    fn canonical_json_normalizes_negative_zero_for_postgres_jsonb() {
        let neg = serde_json::json!({ "z_score": -0.0_f64 });
        let pos = serde_json::json!({ "z_score": 0.0_f64 });
        assert_eq!(canonical_json(Some(&neg)), canonical_json(Some(&pos)));
    }
}
