use super::support::db_error;
use serde_json::Value;
use std::collections::HashSet;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::Iso2429Manifest;
use vietqora_db::TenantTx;
use vietqora_domain::ApiError;

pub(super) fn sort_criterion_codes(codes: &mut [String]) {
    codes.sort_by(|a, b| parse_code_key(a).cmp(&parse_code_key(b)));
}

fn parse_code_key(code: &str) -> (u32, u32, &str) {
    let mut parts = code.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(999);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(999);
    (major, minor, code)
}

pub(super) fn resolve_related_codes(
    manifest: &Iso2429Manifest,
    primary_code: &str,
    raw_codes: Option<&[String]>,
) -> Result<Vec<(u8, String)>, ApiError> {
    let Some(list) = raw_codes else {
        return Ok(Vec::new());
    };
    let mut seen = HashSet::new();
    seen.insert(primary_code.trim().to_owned());
    let mut resolved = Vec::new();
    for raw in list {
        let code = raw.trim();
        if code.is_empty() || !seen.insert(code.to_owned()) {
            continue;
        }
        let ch = manifest
            .chapters
            .iter()
            .find(|c| c.criteria.iter().any(|k| k.code == code))
            .map(|c| c.chapter_no)
            .ok_or_else(|| {
                ApiError::validation(format!(
                    "Mã tiêu chí liên quan `{code}` không nằm trong danh mục 169 tiêu chí 2429-BYT."
                ))
            })?;
        resolved.push((ch, code.to_owned()));
    }
    Ok(resolved)
}

pub(super) fn validate_sub_item_codes(
    manifest: &Iso2429Manifest,
    criterion_code: &str,
    raw_codes: Option<&[String]>,
) -> Result<Vec<String>, ApiError> {
    let Some(list) = raw_codes else {
        return Ok(Vec::new());
    };
    let crit = manifest
        .chapters
        .iter()
        .flat_map(|c| c.criteria.iter())
        .find(|k| k.code == criterion_code);
    let allowed: Vec<&str> = crit
        .map(|k| k.sub_items.iter().map(|s| s.code.as_str()).collect())
        .unwrap_or_default();
    let mut picked = HashSet::new();
    for raw in list {
        let code = raw.trim();
        if code.is_empty() {
            continue;
        }
        if !allowed.contains(&code) {
            return Err(ApiError::validation(format!(
                "Mã tiểu mục `{code}` không thuộc tiêu chí `{criterion_code}`."
            )));
        }
        picked.insert(code.to_owned());
    }
    Ok(allowed
        .into_iter()
        .filter(|c| picked.contains(*c))
        .map(str::to_owned)
        .collect())
}

pub(super) fn validate_evidence_url(link_json: &Value) -> Result<(), ApiError> {
    let Some(url) = link_json.get("url").and_then(Value::as_str) else {
        return Ok(());
    };
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(ApiError::validation("Đường dẫn minh chứng không hợp lệ."));
    }
    let lower = trimmed.to_ascii_lowercase();
    let allowed = lower.starts_with("https://")
        || lower.starts_with("http://localhost:")
        || lower.starts_with("http://127.0.0.1:");
    if !allowed {
        return Err(ApiError::validation(
            "Đường dẫn minh chứng chỉ chấp nhận giao thức HTTPS an toàn.",
        ));
    }
    let after = trimmed.split_once("://").map(|(_, r)| r).unwrap_or("");
    let authority = after.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(ApiError::validation("Đường dẫn minh chứng không hợp lệ."));
    }
    Ok(())
}

pub(super) async fn ensure_cabinet_unlocked(
    tx: &mut TenantTx<'_>,
    tenant: Uuid,
    cabinet_id: Option<Uuid>,
    require_exists: bool,
) -> Result<(), ApiError> {
    let Some(cab_id) = cabinet_id else {
        return Ok(());
    };
    let cab_st: Option<String> = sqlx::query_scalar(
        "SELECT status FROM public.iso2429_cabinets WHERE tenant_id=$1 AND id=$2 FOR SHARE",
    )
    .bind(tenant)
    .bind(cab_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "check cabinet"))?;
    match cab_st.as_deref() {
        None if require_exists => Err(ApiError::not_found("Không tìm thấy tủ hồ sơ 2429-BYT.")),
        Some("LOCKED") => Err(ApiError::record_locked(
            "Tủ hồ sơ 2429-BYT đã LOCKED, không thể thay đổi bằng chứng.",
        )),
        _ => Ok(()),
    }
}
