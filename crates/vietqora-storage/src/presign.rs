//! DTO quy trình tải tệp 2 bước (`presign` → `commit`) và bộ ký AWS SigV4 (Presigned URL & Header Auth).

use chrono::{DateTime, Utc};
use ring::hmac;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use vietqora_domain::{ApiError, EvidenceFileStatus};

use crate::config::StorageConfig;

const MAX_SIGV4_EXPIRES_SECS: u64 = 604_800; // 7 ngày theo chuẩn AWS SigV4
const EMPTY_PAYLOAD_SHA256: &str =
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// Phương thức HTTP được phép ký Presigned URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresignMethod {
    Get,
    Put,
    Head,
    Delete,
}

impl PresignMethod {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Put => "PUT",
            Self::Head => "HEAD",
            Self::Delete => "DELETE",
        }
    }
}

/// Payload yêu cầu cấp Presigned PUT URL (`POST /api/v1/files/presign`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresignUploadRequest {
    pub owner_module: String,
    pub owner_id: Uuid,
    #[serde(default)]
    pub slot_code: Option<String>,
    pub file_name: String,
    pub mime_type: String,
    #[serde(alias = "size_bytes")]
    pub file_size_bytes: u64,
    #[serde(alias = "sha256")]
    pub client_sha256: String,
}

/// Phản hồi cấp Presigned PUT URL (Bước 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresignUploadResponse {
    pub file_id: Uuid,
    pub upload_url: String,
    pub s3_key: String,
    pub content_type: String,
    pub expires_in: u64,
}

/// Payload xác nhận sau khi client PUT xong lên S3 (`POST /api/v1/files/commit`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitUploadRequest {
    pub file_id: Uuid,
    #[serde(default)]
    pub s3_key: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
}

/// Phản hồi sau khi server xác minh đối tượng S3 và khớp 100% `SHA-256`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitUploadResponse {
    pub file_id: Uuid,
    pub s3_key: String,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: u64,
    pub sha256: String,
    pub status: EvidenceFileStatus,
}

/// Phản hồi cấp Presigned GET URL ngắn hạn (`GET /api/v1/files/{id}/download-url`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadUrlResponse {
    pub file_id: Uuid,
    pub download_url: String,
    pub expires_in: u64,
}

/// Bộ header AWS SigV4 đã ký sẵn cho lệnh `CopyObject` phía server.
#[derive(Debug, Clone)]
pub struct SignedCopyRequest {
    pub url: String,
    pub amz_date: String,
    pub content_sha256: String,
    pub copy_source: String,
    pub content_type: String,
    pub authorization: String,
}

/// Ký AWS Signature Version 4 Query-String Presigned URL cho thao tác nội bộ phía server (`endpoint`).
pub fn sign_presigned_url(
    cfg: &StorageConfig,
    method: PresignMethod,
    s3_key: &str,
    expires_secs: u64,
    now: DateTime<Utc>,
) -> Result<String, ApiError> {
    sign_presigned_url_inner(
        cfg,
        &cfg.endpoint,
        method,
        s3_key,
        None,
        None,
        None,
        expires_secs,
        now,
    )
}

/// Ký Presigned PUT URL cho trình duyệt (dùng `S3_PUBLIC_ENDPOINT` nếu có), khóa chặt `content-type`.
pub fn sign_presigned_put_url(
    cfg: &StorageConfig,
    s3_key: &str,
    content_type: &str,
    expires_secs: u64,
    now: DateTime<Utc>,
) -> Result<String, ApiError> {
    let ct = content_type.trim().to_ascii_lowercase();
    sign_presigned_url_inner(
        cfg,
        cfg.presign_endpoint(),
        PresignMethod::Put,
        s3_key,
        Some(&ct),
        None,
        None,
        expires_secs,
        now,
    )
}

/// Ký Presigned GET URL cho trình duyệt kèm `response-content-disposition=attachment` (chống XSS inline).
pub fn sign_presigned_get_attachment_url(
    cfg: &StorageConfig,
    s3_key: &str,
    download_file_name: Option<&str>,
    expires_secs: u64,
    now: DateTime<Utc>,
) -> Result<String, ApiError> {
    let disposition = download_file_name.map(|name| {
        let safe: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            .collect();
        let final_name = if safe.is_empty() {
            "evidence".to_owned()
        } else {
            safe
        };
        format!("attachment; filename=\"{final_name}\"")
    });
    sign_presigned_url_inner(
        cfg,
        cfg.presign_endpoint(),
        PresignMethod::Get,
        s3_key,
        None,
        disposition.as_deref(),
        None,
        expires_secs,
        now,
    )
}

/// Ký Presigned GET URL hiển thị inline ảnh đã kiểm định, ghim chặt `response-content-type`
/// (`image/png`, `image/jpeg`, `image/webp`) trong chữ ký AWS SigV4 để chống XSS ngay cả khi mở URL trực tiếp.
pub fn sign_presigned_get_inline_image_url(
    cfg: &StorageConfig,
    s3_key: &str,
    response_content_type: &str,
    expires_secs: u64,
    now: DateTime<Utc>,
) -> Result<String, ApiError> {
    let ct = response_content_type.trim().to_ascii_lowercase();
    sign_presigned_url_inner(
        cfg,
        cfg.presign_endpoint(),
        PresignMethod::Get,
        s3_key,
        None,
        None,
        Some(&ct),
        expires_secs,
        now,
    )
}

#[allow(clippy::too_many_arguments)]
fn sign_presigned_url_inner(
    cfg: &StorageConfig,
    endpoint: &str,
    method: PresignMethod,
    s3_key: &str,
    signed_content_type: Option<&str>,
    response_content_disposition: Option<&str>,
    response_content_type: Option<&str>,
    expires_secs: u64,
    now: DateTime<Utc>,
) -> Result<String, ApiError> {
    if expires_secs == 0 || expires_secs > MAX_SIGV4_EXPIRES_SECS {
        return Err(ApiError::validation(
            "Thời hạn Presigned URL phải nằm trong khoảng 1..=604800 giây.",
        ));
    }

    let (scheme, host, canonical_host, base_path) = parse_endpoint_parts(endpoint)?;
    let canonical_uri = build_canonical_uri(base_path, &cfg.bucket, s3_key);

    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let credential_scope = format!("{date_stamp}/{}/s3/aws4_request", cfg.region);
    let credential = format!("{}/{credential_scope}", cfg.access_key);

    let (signed_headers, canonical_headers) = match signed_content_type {
        Some(ct) => (
            "content-type;host",
            format!("content-type:{ct}\nhost:{canonical_host}\n"),
        ),
        None => ("host", format!("host:{canonical_host}\n")),
    };

    let mut params = vec![
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_owned()),
        ("X-Amz-Credential", credential),
        ("X-Amz-Date", amz_date.clone()),
        ("X-Amz-Expires", expires_secs.to_string()),
        ("X-Amz-SignedHeaders", signed_headers.to_owned()),
    ];
    if let Some(disp) = response_content_disposition {
        params.push(("response-content-disposition", disp.to_owned()));
    }
    if let Some(rct) = response_content_type {
        params.push(("response-content-type", rct.to_owned()));
    }
    params.sort_by(|a, b| a.0.cmp(b.0));

    let canonical_query = params
        .iter()
        .map(|(k, v)| format!("{}={}", uri_encode_segment(k), uri_encode_segment(v)))
        .collect::<Vec<_>>()
        .join("&");

    let canonical_request = format!(
        "{}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\n{signed_headers}\nUNSIGNED-PAYLOAD",
        method.as_str()
    );

    let canonical_request_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
    let string_to_sign =
        format!("AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_request_hash}");

    let signing_key = derive_signing_key(&cfg.secret_key, &date_stamp, &cfg.region, "s3");
    let signature = hex::encode(hmac_sha256(&signing_key, string_to_sign.as_bytes()));

    Ok(format!(
        "{scheme}://{host}{canonical_uri}?{canonical_query}&X-Amz-Signature={signature}"
    ))
}

/// Ký AWS SigV4 Authorization Header cho lệnh `CopyObject` (`PUT /{bucket}/{dest_key}`).
pub fn sign_copy_object_request(
    cfg: &StorageConfig,
    source_key: &str,
    dest_key: &str,
    content_type: &str,
    now: DateTime<Utc>,
) -> Result<SignedCopyRequest, ApiError> {
    let (scheme, host, canonical_host, base_path) = parse_endpoint_parts(&cfg.endpoint)?;
    let canonical_uri = build_canonical_uri(base_path, &cfg.bucket, dest_key);
    let copy_source = format!(
        "/{}/{}",
        uri_encode_segment(&cfg.bucket),
        encode_s3_key(source_key)
    );
    let ct = content_type.trim().to_ascii_lowercase();

    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let credential_scope = format!("{date_stamp}/{}/s3/aws4_request", cfg.region);

    let signed_headers = "content-type;host;x-amz-content-sha256;x-amz-copy-source;x-amz-date;x-amz-metadata-directive";
    let canonical_headers = format!(
        "content-type:{ct}\nhost:{canonical_host}\nx-amz-content-sha256:{EMPTY_PAYLOAD_SHA256}\nx-amz-copy-source:{copy_source}\nx-amz-date:{amz_date}\nx-amz-metadata-directive:REPLACE\n"
    );

    let canonical_request = format!(
        "PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{EMPTY_PAYLOAD_SHA256}"
    );
    let canonical_request_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
    let string_to_sign =
        format!("AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_request_hash}");

    let signing_key = derive_signing_key(&cfg.secret_key, &date_stamp, &cfg.region, "s3");
    let signature = hex::encode(hmac_sha256(&signing_key, string_to_sign.as_bytes()));

    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}",
        cfg.access_key
    );

    Ok(SignedCopyRequest {
        url: format!("{scheme}://{host}{canonical_uri}"),
        amz_date,
        content_sha256: EMPTY_PAYLOAD_SHA256.to_owned(),
        copy_source,
        content_type: ct,
        authorization,
    })
}

fn build_canonical_uri(base_path: &str, bucket: &str, s3_key: &str) -> String {
    format!(
        "{}/{}/{}",
        base_path.trim_end_matches('/'),
        uri_encode_segment(bucket),
        encode_s3_key(s3_key)
    )
}

fn encode_s3_key(s3_key: &str) -> String {
    s3_key
        .split('/')
        .map(uri_encode_segment)
        .collect::<Vec<_>>()
        .join("/")
}

fn parse_endpoint_parts(endpoint: &str) -> Result<(&str, &str, String, &str), ApiError> {
    let (scheme, rest) = if let Some(r) = endpoint.strip_prefix("https://") {
        ("https", r.trim_end_matches('/'))
    } else if let Some(r) = endpoint.strip_prefix("http://") {
        ("http", r.trim_end_matches('/'))
    } else {
        return Err(ApiError::validation(
            "S3_ENDPOINT phải bắt đầu bằng `http://` hoặc `https://`.",
        ));
    };

    let (host, base_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    if host.trim().is_empty() {
        return Err(ApiError::validation(
            "S3_ENDPOINT thiếu tên máy chủ (host).",
        ));
    }

    // Chuẩn hóa chữ thường và bỏ cổng mặc định (:443 với https, :80 với http) để khớp header `Host` của HTTP client.
    let lower_host = host.to_ascii_lowercase();
    let canonical_host = match scheme {
        "https" => lower_host
            .strip_suffix(":443")
            .unwrap_or(&lower_host)
            .to_owned(),
        "http" => lower_host
            .strip_suffix(":80")
            .unwrap_or(&lower_host)
            .to_owned(),
        _ => lower_host,
    };

    Ok((scheme, host, canonical_host, base_path))
}

fn derive_signing_key(secret_key: &str, date_stamp: &str, region: &str, service: &str) -> Vec<u8> {
    let k_secret = format!("AWS4{secret_key}");
    let k_date = hmac_sha256(k_secret.as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, service.as_bytes());
    hmac_sha256(&k_service, b"aws4_request")
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let signing_key = hmac::Key::new(hmac::HMAC_SHA256, key);
    hmac::sign(&signing_key, data).as_ref().to_vec()
}

/// RFC 3986 percent-encoding cho từng phân đoạn URI/query (AWS SigV4).
fn uri_encode_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                use std::fmt::Write as _;
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn signs_deterministic_sigv4_presigned_put_url() {
        let cfg = StorageConfig::new(
            "http://127.0.0.1:54321/storage/v1/s3",
            "local",
            "test-access-key",
            "test-secret-key",
        );
        let now = Utc.with_ymd_and_hms(2026, 12, 2, 12, 0, 0).unwrap();
        let url = sign_presigned_put_url(
            &cfg,
            "tenant-1/_staging/file_1.pdf",
            "application/pdf",
            120,
            now,
        )
        .unwrap();

        assert!(url.starts_with(
            "http://127.0.0.1:54321/storage/v1/s3/vietqora-evidence/tenant-1/_staging/file_1.pdf?"
        ));
        assert!(url.contains("X-Amz-Algorithm=AWS4-HMAC-SHA256"));
        assert!(url.contains("X-Amz-SignedHeaders=content-type%3Bhost"));
        assert!(url.contains("X-Amz-Expires=120"));
        assert!(url.contains("X-Amz-Signature="));

        let url2 = sign_presigned_put_url(
            &cfg,
            "tenant-1/_staging/file_1.pdf",
            "application/pdf",
            120,
            now,
        )
        .unwrap();
        assert_eq!(url, url2);

        // Chặn TTL bằng 0 hoặc vượt quá 7 ngày
        assert!(sign_presigned_url(&cfg, PresignMethod::Get, "a/b.pdf", 0, now).is_err());
        assert!(sign_presigned_url(&cfg, PresignMethod::Get, "a/b.pdf", 700_000, now).is_err());
    }

    #[test]
    fn browser_presign_uses_public_endpoint_while_internal_ops_use_internal_endpoint() {
        let cfg = StorageConfig::new("http://minio:9000", "ap-southeast-1", "ak", "sk")
            .with_public_endpoint("https://s3.vietqora.example.vn/");
        let now = Utc.with_ymd_and_hms(2026, 12, 25, 12, 0, 0).unwrap();

        let put_url =
            sign_presigned_put_url(&cfg, "t1/_staging/a.pdf", "application/pdf", 120, now).unwrap();
        assert!(
            put_url
                .starts_with("https://s3.vietqora.example.vn/vietqora-evidence/t1/_staging/a.pdf?")
        );

        let get_url =
            sign_presigned_get_attachment_url(&cfg, "t1/a.pdf", Some("a.pdf"), 120, now).unwrap();
        assert!(get_url.starts_with("https://s3.vietqora.example.vn/vietqora-evidence/t1/a.pdf?"));

        let head_url = sign_presigned_url(&cfg, PresignMethod::Head, "t1/a.pdf", 60, now).unwrap();
        assert!(head_url.starts_with("http://minio:9000/vietqora-evidence/t1/a.pdf?"));

        let copy = sign_copy_object_request(
            &cfg,
            "t1/_staging/a.pdf",
            "t1/a.pdf",
            "application/pdf",
            now,
        )
        .unwrap();
        assert_eq!(copy.url, "http://minio:9000/vietqora-evidence/t1/a.pdf");
    }
}
