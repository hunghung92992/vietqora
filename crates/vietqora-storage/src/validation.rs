//! Kiểm định tên tệp, khóa prefix `{tenant_id}/...`, whitelist MIME/đuôi tệp/magic bytes và đối chiếu `SHA-256`.

use sha2::{Digest, Sha256};
use uuid::Uuid;

use vietqora_domain::ApiError;

use crate::config::MAX_FILE_SIZE_BYTES;

const MAX_FILE_NAME_CHARS: usize = 255;
const MAX_S3_KEY_BYTES: usize = 1024;
const MAX_LOGO_S3_KEY_BYTES: usize = 512;

/// Danh sách MIME ảnh an toàn cho logo cơ quan Lab (cấm tuyệt đối SVG/HTML để chống XSS).
const ALLOWED_LOGO_MIMES: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];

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

/// Danh sách mã phân hệ hợp lệ được phép lưu tệp bằng chứng (không bao gồm `MOD-018` Audit bất biến).
const ALLOWED_OWNER_MODULES: [&str; 19] = [
    "MOD-001",
    "MOD-002",
    "MOD-003",
    "MOD-003-CAT",
    "MOD-004",
    "MOD-005",
    "MOD-006",
    "MOD-007",
    "MOD-008",
    "MOD-009",
    "MOD-010",
    "MOD-011",
    "MOD-012",
    "MOD-013",
    "MOD-014",
    "MOD-015",
    "MOD-016",
    "MOD-017",
    "DOCUMENTS",
];

/// Kiểm định kích thước tệp (`1 byte ..= MAX_FILE_SIZE_BYTES`).
pub fn validate_file_size(size_bytes: u64) -> Result<(), ApiError> {
    if size_bytes == 0 {
        return Err(ApiError::validation(
            "Kích thước tệp bằng chứng phải lớn hơn 0 byte.",
        ));
    }
    if size_bytes > MAX_FILE_SIZE_BYTES {
        return Err(ApiError::validation(format!(
            "Kích thước tệp vượt quá giới hạn tối đa {} MiB.",
            MAX_FILE_SIZE_BYTES / (1024 * 1024)
        )));
    }
    Ok(())
}

/// Chuẩn hóa và kiểm định mã phân hệ chủ sở hữu tệp (`MOD-001`..`MOD-017`, `MOD-003-CAT`, `DOCUMENTS`).
pub fn validate_owner_module(raw: &str) -> Result<String, ApiError> {
    let normalized = raw.trim().to_ascii_uppercase();
    if ALLOWED_OWNER_MODULES.contains(&normalized.as_str()) {
        Ok(normalized)
    } else {
        Err(ApiError::validation(format!(
            "Mã phân hệ `{raw}` không được phép tải tệp bằng chứng."
        )))
    }
}

/// Kiểm định chuỗi `SHA-256` gồm đúng 64 ký tự hex và trả bản chữ thường chuẩn hóa.
pub fn validate_sha256_hex(raw: &str) -> Result<String, ApiError> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.len() != 64 || !normalized.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ApiError::validation(
            "Chuỗi SHA-256 khai báo phải gồm đúng 64 ký tự hex.",
        ));
    }
    Ok(normalized)
}

/// Xác minh `s3_key` thuộc đúng prefix `{tenant_id}/` và không chứa dấu hiệu Path Traversal.
pub fn validate_tenant_s3_key(tenant_id: Uuid, s3_key: &str) -> Result<(), ApiError> {
    let prefix = format!("{tenant_id}/");
    if !s3_key.starts_with(&prefix) || s3_key.len() <= prefix.len() {
        return Err(ApiError::forbidden());
    }
    if s3_key.len() > MAX_S3_KEY_BYTES
        || s3_key.contains("..")
        || s3_key.contains('\\')
        || s3_key.contains("//")
        || s3_key.chars().any(|c| c.is_control())
    {
        return Err(ApiError::validation(
            "Đường dẫn đối tượng S3 chứa ký tự không hợp lệ hoặc dấu hiệu Path Traversal.",
        ));
    }
    Ok(())
}

/// Kiểm tra MIME thuộc danh sách ảnh an toàn cho logo cơ quan Lab (`image/png`, `image/jpeg`, `image/webp`).
pub fn is_allowed_logo_mime(mime_type: &str) -> bool {
    let normalized = mime_type.trim().to_ascii_lowercase();
    ALLOWED_LOGO_MIMES.contains(&normalized.as_str())
}

/// Suy luận MIME ảnh an toàn từ phần mở rộng của `logo_s3_key` (chỉ PNG, JPEG, WebP).
pub fn infer_safe_logo_mime_from_key(s3_key: &str) -> Option<&'static str> {
    let file_name = s3_key.trim().rsplit('/').next()?;
    let (stem, ext) = file_name.rsplit_once('.')?;
    if stem.is_empty() || stem.starts_with('.') {
        return None;
    }
    match ext.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

/// Xác minh `logo_s3_key` thuộc đúng prefix `{tenant_id}/`, không trỏ tới `_staging/` hay `_verifying/`,
/// không Path Traversal và có phần mở rộng ảnh an toàn (`.png`, `.jpg`, `.jpeg`, `.webp` — chặn tuyệt đối `.svg`).
pub fn validate_tenant_logo_s3_key(tenant_id: Uuid, s3_key: &str) -> Result<(), ApiError> {
    let key = s3_key.trim();
    if key.len() > MAX_LOGO_S3_KEY_BYTES {
        return Err(ApiError::validation(
            "Đường dẫn `logo_s3_key` vượt quá giới hạn tối đa 512 ký tự.",
        ));
    }
    validate_tenant_s3_key(tenant_id, key)?;
    let lower_key = key.to_ascii_lowercase();
    if lower_key.contains("/_staging/") || lower_key.contains("/_verifying/") {
        return Err(ApiError::validation(
            "Đường dẫn `logo_s3_key` không được trỏ tới tệp tạm chưa xác nhận.",
        ));
    }
    if infer_safe_logo_mime_from_key(key).is_none() {
        return Err(ApiError::validation(
            "Logo cơ quan chỉ hỗ trợ định dạng ảnh PNG, JPEG hoặc WebP (cấm SVG/HTML và tên tệp rỗng).",
        ));
    }
    Ok(())
}

/// Chuẩn hóa tên tệp và chống Path Traversal (`..`, `/`, `\`, ký tự điều khiển, vượt 255 ký tự).
pub fn sanitize_file_name(raw_name: &str) -> Result<String, ApiError> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation("Tên tệp không được để trống."));
    }
    if trimmed.chars().count() > MAX_FILE_NAME_CHARS {
        return Err(ApiError::validation(format!(
            "Tên tệp vượt quá giới hạn tối đa {MAX_FILE_NAME_CHARS} ký tự."
        )));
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

/// Kiểm định phần mở rộng tệp khớp với `mime_type` đã khai báo (chống giả mạo đuôi `.html`/`.svg`).
pub fn validate_file_extension_for_mime(file_name: &str, mime_type: &str) -> Result<(), ApiError> {
    let normalized_mime = mime_type.trim().to_ascii_lowercase();
    let ext = file_name
        .trim()
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();

    let allowed = match normalized_mime.as_str() {
        "application/pdf" => matches!(ext.as_str(), "pdf"),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => {
            matches!(ext.as_str(), "docx")
        }
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => {
            matches!(ext.as_str(), "xlsx")
        }
        "image/png" => matches!(ext.as_str(), "png"),
        "image/jpeg" => matches!(ext.as_str(), "jpg" | "jpeg"),
        "image/webp" => matches!(ext.as_str(), "webp"),
        "text/csv" => matches!(ext.as_str(), "csv"),
        "video/mp4" => matches!(ext.as_str(), "mp4"),
        "video/webm" => matches!(ext.as_str(), "webm"),
        "audio/mpeg" => matches!(ext.as_str(), "mp3"),
        "audio/wav" => matches!(ext.as_str(), "wav"),
        "audio/ogg" => matches!(ext.as_str(), "ogg"),
        "audio/mp4" => matches!(ext.as_str(), "m4a"),
        "audio/webm" => matches!(ext.as_str(), "weba"),
        "model/gltf-binary" => matches!(ext.as_str(), "glb"),
        _ => false,
    };

    if !allowed {
        return Err(ApiError::validation(format!(
            "Phần mở rộng tệp `{file_name}` không khớp với MIME `{mime_type}`."
        )));
    }
    Ok(())
}

/// Kiểm định chữ ký nhị phân (magic bytes) ở phần đầu payload để chống giả mạo MIME / HTML-XSS.
pub fn validate_magic_bytes(mime_type: &str, head_bytes: &[u8]) -> Result<(), ApiError> {
    let normalized_mime = mime_type.trim().to_ascii_lowercase();
    let valid = match normalized_mime.as_str() {
        "application/pdf" => head_bytes.starts_with(b"%PDF-"),
        "image/png" => head_bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        "image/jpeg" => head_bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/webp" => {
            head_bytes.len() >= 12 && &head_bytes[0..4] == b"RIFF" && &head_bytes[8..12] == b"WEBP"
        }
        "video/mp4" | "audio/mp4" => head_bytes.len() >= 12 && &head_bytes[4..8] == b"ftyp",
        "video/webm" | "audio/webm" => head_bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]),
        "audio/mpeg" => {
            head_bytes.starts_with(b"ID3")
                || (head_bytes.len() >= 2
                    && head_bytes[0] == 0xFF
                    && (head_bytes[1] & 0xE0) == 0xE0)
        }
        "audio/wav" => {
            head_bytes.len() >= 12 && &head_bytes[0..4] == b"RIFF" && &head_bytes[8..12] == b"WAVE"
        }
        "audio/ogg" => head_bytes.starts_with(b"OggS"),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => {
            head_bytes.starts_with(&[b'P', b'K', 0x03, 0x04])
        }
        "model/gltf-binary" => head_bytes.starts_with(b"glTF"),
        "text/csv" => {
            if let Ok(text) = std::str::from_utf8(head_bytes) {
                let lower = text.trim_start().to_ascii_lowercase();
                !head_bytes.contains(&0)
                    && !lower.starts_with("<!doctype")
                    && !lower.starts_with("<html")
                    && !lower.starts_with("<script")
                    && !lower.starts_with("<svg")
            } else {
                false
            }
        }
        _ => false,
    };

    if !valid {
        return Err(ApiError::file_integrity_mismatch(format!(
            "Nội dung tệp thực tế (magic bytes) không khớp với định dạng `{mime_type}` đã khai báo."
        )));
    }
    Ok(())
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

/// Tạo S3 key bất biến đích khóa cứng theo prefix Lab:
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
    let key = format!("{tenant_id}/{module}/{owner_id}/{file_id}_{safe_name}");
    if key.len() > MAX_S3_KEY_BYTES {
        return Err(ApiError::validation(
            "Đường dẫn lưu trữ S3 vượt quá giới hạn tối đa 1024 byte.",
        ));
    }
    Ok(key)
}

/// Tạo S3 key staging tạm thời cho Presigned PUT URL (`{tenant_id}/_staging/{file_id}_{sanitized_name}`).
/// Client CHỈ được cấp quyền PUT vào staging key này; server sẽ sao chép sang key đích bất biến khi `commit`
/// để ngăn tuyệt đối việc ghi đè tệp đã `COMMITTED` bằng `upload_url` cũ.
pub fn build_staging_s3_key(
    tenant_id: Uuid,
    file_id: Uuid,
    raw_file_name: &str,
) -> Result<String, ApiError> {
    let safe_name = sanitize_file_name(raw_file_name)?;
    let key = format!("{tenant_id}/_staging/{file_id}_{safe_name}");
    if key.len() > MAX_S3_KEY_BYTES {
        return Err(ApiError::validation(
            "Đường dẫn staging S3 vượt quá giới hạn tối đa 1024 byte.",
        ));
    }
    Ok(key)
}

/// Tạo S3 key kiểm định nội bộ chỉ dành cho server (`{tenant_id}/_verifying/{file_id}_{attempt_id}_{sanitized_name}`).
/// Client không bao giờ nhận Presigned PUT URL cho prefix `_verifying/`, giúp triệt tiêu lỗ hổng TOCTOU
/// tráo payload giữa lúc server đang xác minh SHA-256/magic bytes và lúc thăng hạng sang key đích bất biến.
pub fn build_verifying_s3_key(
    tenant_id: Uuid,
    file_id: Uuid,
    attempt_id: Uuid,
    raw_file_name: &str,
) -> Result<String, ApiError> {
    let safe_name = sanitize_file_name(raw_file_name)?;
    let key = format!("{tenant_id}/_verifying/{file_id}_{attempt_id}_{safe_name}");
    if key.len() > MAX_S3_KEY_BYTES {
        return Err(ApiError::validation(
            "Đường dẫn kiểm định S3 vượt quá giới hạn tối đa 1024 byte.",
        ));
    }
    Ok(key)
}

/// Kiểm định MIME theo whitelist; chỉ cho `model/gltf-binary` đối với `MOD-007`.
pub fn is_allowed_validation_video_mime(mime_type: &str) -> bool {
    matches!(
        mime_type.trim().to_ascii_lowercase().as_str(),
        "video/mp4" | "video/webm"
    )
}

/// Kiểm định MIME media (video/âm thanh) an toàn cho hồ sơ minh chứng 2429-BYT (`MOD-004`).
pub fn is_allowed_iso2429_media_mime(mime_type: &str) -> bool {
    matches!(
        mime_type.trim().to_ascii_lowercase().as_str(),
        "video/mp4"
            | "video/webm"
            | "audio/mpeg"
            | "audio/wav"
            | "audio/ogg"
            | "audio/mp4"
            | "audio/webm"
    )
}

pub fn validate_mime_type(mime_type: &str, owner_module: &str) -> Result<(), ApiError> {
    let normalized = mime_type.trim().to_ascii_lowercase();
    if BASE_ALLOWED_MIMES.contains(&normalized.as_str()) {
        return Ok(());
    }
    if normalized == "model/gltf-binary" && owner_module.eq_ignore_ascii_case("MOD-007") {
        return Ok(());
    }
    if is_allowed_validation_video_mime(&normalized) && owner_module.eq_ignore_ascii_case("MOD-002")
    {
        return Ok(());
    }
    if is_allowed_iso2429_media_mime(&normalized) && owner_module.eq_ignore_ascii_case("MOD-004") {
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
    let expected = validate_sha256_hex(expected_hex)?;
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

        let key =
            build_tenant_s3_key(tenant, "MOD-012", owner, file_id, "bien ban 2429.pdf").unwrap();
        assert!(key.starts_with(&format!("{tenant}/MOD-012/{owner}/{file_id}_")));
        assert!(key.ends_with("bien_ban_2429.pdf"));

        let staging = build_staging_s3_key(tenant, file_id, "bien ban 2429.pdf").unwrap();
        assert_eq!(
            staging,
            format!("{tenant}/_staging/{file_id}_bien_ban_2429.pdf")
        );

        for bad in ["../etc/passwd", "a/b.pdf", "a\\b.pdf", ".hidden"] {
            assert!(build_tenant_s3_key(tenant, "MOD-012", owner, file_id, bad).is_err());
        }
        assert!(sanitize_file_name(&format!("{}.pdf", "a".repeat(260))).is_err());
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
    fn extension_and_magic_bytes_match_declared_mime() {
        assert!(validate_file_extension_for_mime("report.pdf", "application/pdf").is_ok());
        assert!(validate_file_extension_for_mime("evil.html", "application/pdf").is_err());
        assert!(validate_file_extension_for_mime("model.glb", "model/gltf-binary").is_ok());

        assert!(validate_magic_bytes("application/pdf", b"%PDF-1.7\n").is_ok());
        assert!(validate_magic_bytes("application/pdf", b"<script>alert(1)</script>").is_err());
        assert!(validate_magic_bytes("model/gltf-binary", b"glTF\x02\x00\x00\x00").is_ok());
        assert!(validate_magic_bytes("text/csv", b"col1,col2\n1,2\n").is_ok());
        assert!(validate_magic_bytes("text/csv", b"<html><script>x</script></html>").is_err());
    }

    #[test]
    fn validation_videos_require_allowed_mime_extension_and_magic_bytes() {
        assert!(is_allowed_validation_video_mime("video/mp4"));
        assert!(is_allowed_validation_video_mime("VIDEO/WEBM"));
        assert!(!is_allowed_validation_video_mime("video/quicktime"));
        assert!(validate_mime_type("video/mp4", "MOD-002").is_ok());
        assert!(validate_mime_type("video/mp4", "MOD-011").is_err());
        assert!(validate_file_extension_for_mime("guide.mp4", "video/mp4").is_ok());
        assert!(validate_file_extension_for_mime("guide.webm", "video/webm").is_ok());
        assert!(validate_magic_bytes("video/mp4", b"\0\0\0\x18ftypisomisom").is_ok());
        assert!(validate_magic_bytes("video/mp4", b"<html>bad</html>").is_err());
        assert!(validate_magic_bytes("video/webm", &[0x1A, 0x45, 0xDF, 0xA3]).is_ok());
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

    #[test]
    fn validates_file_size_owner_module_and_tenant_s3_key() {
        let tenant_a = Uuid::new_v4();
        let tenant_b = Uuid::new_v4();

        assert!(validate_file_size(1).is_ok());
        assert!(validate_file_size(crate::config::MAX_FILE_SIZE_BYTES).is_ok());
        assert!(validate_file_size(0).is_err());
        assert!(validate_file_size(crate::config::MAX_FILE_SIZE_BYTES + 1).is_err());

        assert_eq!(validate_owner_module(" mod-012 ").unwrap(), "MOD-012");
        assert_eq!(validate_owner_module("DOCUMENTS").unwrap(), "DOCUMENTS");
        assert!(validate_owner_module("MOD-018").is_err());
        assert!(validate_owner_module("../EVIL").is_err());
        assert!(validate_owner_module("UNKNOWN-999").is_err());

        let good_key = format!("{tenant_a}/MOD-012/{}/file.pdf", Uuid::new_v4());
        assert!(validate_tenant_s3_key(tenant_a, &good_key).is_ok());
        assert!(validate_tenant_s3_key(tenant_b, &good_key).is_err());
        assert!(
            validate_tenant_s3_key(tenant_a, &format!("{tenant_a}/../{tenant_b}/a.pdf")).is_err()
        );
        assert!(validate_tenant_s3_key(tenant_a, &format!("{tenant_a}//MOD-012/a.pdf")).is_err());

        assert_eq!(
            validate_sha256_hex(&"A".repeat(64)).unwrap(),
            "a".repeat(64)
        );
        assert!(validate_sha256_hex("not-hex").is_err());

        // Kiểm định logo_s3_key & MIME logo (chặn SVG, staging, chéo Lab)
        assert!(is_allowed_logo_mime("image/png"));
        assert!(is_allowed_logo_mime("IMAGE/WEBP"));
        assert!(!is_allowed_logo_mime("image/svg+xml"));
        assert!(!is_allowed_logo_mime("application/pdf"));

        let ok_logo = format!("{tenant_a}/MOD-017/{tenant_a}/{}_logo.png", Uuid::new_v4());
        assert!(validate_tenant_logo_s3_key(tenant_a, &ok_logo).is_ok());
        assert!(validate_tenant_logo_s3_key(tenant_b, &ok_logo).is_err());
        assert!(
            validate_tenant_logo_s3_key(tenant_a, &format!("{tenant_a}/_staging/a.png")).is_err()
        );
        assert!(
            validate_tenant_logo_s3_key(tenant_a, &format!("{tenant_a}/_STAGING/a.png")).is_err()
        );
        assert!(
            validate_tenant_logo_s3_key(tenant_a, &format!("{tenant_a}/_verifying/a.png")).is_err()
        );
        assert!(validate_tenant_logo_s3_key(tenant_a, &format!("{tenant_a}/.png")).is_err());
        assert!(
            validate_tenant_logo_s3_key(tenant_a, &format!("{tenant_a}/branding/evil.svg"))
                .is_err()
        );
        assert!(
            validate_tenant_logo_s3_key(tenant_a, &format!("{tenant_a}/branding/doc.pdf")).is_err()
        );
    }
}
