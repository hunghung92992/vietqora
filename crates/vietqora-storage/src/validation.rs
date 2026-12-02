//! Kiểm định tên tệp, khóa prefix `{tenant_id}/...`, whitelist MIME và đối chiếu `SHA-256`.

use sha2::{Digest, Sha256};
use uuid::Uuid;

use vietqora_domain::ApiError;

/// Danh sách MIME chuẩn được phép tải lên (`IMPLEMENTATION_PLAN.md §3.2`).
const BASE_ALLOWED_MIMES: [&str; 7] = [
    "application/pdf",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "image/png",
    "image/jpeg",
    "image/webp",
    "text/csv",
];

/// Chuẩn hóa tên tệp và chống Path Traversal (`..`, `/`, `\`, ký tự điều khiển).
pub fn sanitize_file_name(raw_name: &str) -> Result<String, ApiError> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation("Tên tệp không được để trống."));
    }
    if trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.chars().any(|c| c.is_control())
    {
        return Err(ApiError::validation(
            "Tên tệp chứa ký tự không hợp lệ hoặc có dấu hiệu Path Traversal.",
        ));
    }

    let safe: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();

    if safe.is_empty() || safe.starts_with('.') {
        return Err(ApiError::validation("Tên tệp sau chuẩn hóa không hợp lệ."));
    }
    Ok(safe)
}

/// Kiểm định mã phân hệ để gắn vào đường dẫn S3 (chỉ `A-Z`, `0-9`, `-`, `_`).
fn validate_segment(segment: &str, label: &str) -> Result<String, ApiError> {
    let trimmed = segment.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(ApiError::validation(format!(
            "Tham số `{label}` chứa ký tự không hợp lệ."
        )));
    }
    Ok(trimmed.to_owned())
}

/// Tạo S3 key khóa cứng theo prefix Lab:
/// `{tenant_id}/{owner_module}/{owner_id}/{file_id}_{sanitized_name}`.
pub fn build_tenant_s3_key(
    tenant_id: Uuid,
    owner_module: &str,
    owner_id: Uuid,
    file_id: Uuid,
    raw_file_name: &str,
) -> Result<String, ApiError> {
    let module = validate_segment(owner_module, "owner_module")?;
    let safe_name = sanitize_file_name(raw_file_name)?;
    Ok(format!("{tenant_id}/{module}/{owner_id}/{file_id}_{safe_name}"))
}

/// Kiểm định MIME theo whitelist; chỉ cho `model/gltf-binary` đối với `MOD-007`.
pub fn validate_mime_type(mime_type: &str, owner_module: &str) -> Result<(), ApiError> {
    let normalized = mime_type.trim().to_ascii_lowercase();
    if BASE_ALLOWED_MIMES.contains(&normalized.as_str()) {
        return Ok(());
    }
    if normalized == "model/gltf-binary" && owner_module.eq_ignore_ascii_case("MOD-007") {
        return Ok(());
    }
    Err(ApiError::validation(format!(
        "Định dạng tệp `{mime_type}` không thuộc danh mục MIME được phép cho `{owner_module}`."
    )))
}

/// Tính mã băm `SHA-256` dạng hex chữ thường (64 ký tự).
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Đối chiếu `SHA-256` thực tế từ payload S3 với chuỗi băm client đã khai báo.
pub fn verify_sha256_bytes(bytes: &[u8], expected_hex: &str) -> Result<String, ApiError> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ApiError::validation(
            "Chuỗi SHA-256 khai báo phải gồm đúng 64 ký tự hex.",
        ));
    }
    let actual = compute_sha256_hex(bytes);
    if actual != expected {
        return Err(ApiError::file_integrity_mismatch(
            "Mã băm SHA-256 thực tế của tệp trên S3 không khớp với giá trị đã khai báo.",
        ));
    }
    Ok(actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vietqora_domain::ErrorCode;

    #[test]
    fn builds_isolated_tenant_s3_key_and_rejects_traversal() {
        let tenant = Uuid::new_v4();
        let owner = Uuid::new_v4();
        let file_id = Uuid::new_v4();

        let key = build_tenant_s3_key(tenant, "MOD-012", owner, file_id, "bien ban 2429.pdf")
            .unwrap();
        assert!(key.starts_with(&format!("{tenant}/MOD-012/{owner}/{file_id}_")));
        assert!(key.ends_with("bien_ban_2429.pdf"));

        for bad in ["../etc/passwd", "a/b.pdf", "a\\b.pdf", ".hidden"] {
            assert!(build_tenant_s3_key(tenant, "MOD-012", owner, file_id, bad).is_err());
        }
    }

    #[test]
    fn mime_whitelist_enforces_glb_only_for_mod007_and_blocks_scripts() {
        assert!(validate_mime_type("application/pdf", "MOD-004").is_ok());
        assert!(validate_mime_type("image/png", "MOD-012").is_ok());
        assert!(validate_mime_type("model/gltf-binary", "MOD-007").is_ok());
        assert!(validate_mime_type("model/gltf-binary", "MOD-012").is_err());

        for dangerous in [
            "text/html",
            "image/svg+xml",
            "application/javascript",
            "application/x-msdownload",
        ] {
            assert!(validate_mime_type(dangerous, "MOD-012").is_err());
        }
    }

    #[test]
    fn sha256_verification_matches_and_rejects_forgery() {
        let payload = b"vietqora-evidence-bytes";
        let digest = compute_sha256_hex(payload);
        assert_eq!(verify_sha256_bytes(payload, &digest).unwrap(), digest);

        let fake = "0".repeat(64);
        let err = verify_sha256_bytes(payload, &fake).unwrap_err();
        assert_eq!(err.code, ErrorCode::FileIntegrityMismatch);
        assert_eq!(err.status, 422);
    }
}
