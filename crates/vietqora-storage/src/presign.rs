//! DTO quy trình tải tệp 2 bước (`presign` → `commit`) và bộ ký AWS SigV4 Presigned URL.

use chrono::{DateTime, Utc};
use ring::hmac;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use vietqora_domain::{ApiError, EvidenceFileStatus};

use crate::config::StorageConfig;

/// Phương thức HTTP được phép ký Presigned URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresignMethod {
    Get,
    Put,
    Delete,
}

impl PresignMethod {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
        }
    }
}

/// Payload yêu cầu cấp Presigned PUT URL (`POST /api/v1/files/presign`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresignUploadRequest {
    pub owner_module: String,
    pub owner_id: Uuid,
    pub slot_code: Option<String>,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: u64,
    pub client_sha256: String,
}

/// Phản hồi cấp Presigned PUT URL (Bước 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresignUploadResponse {
    pub file_id: Uuid,
    pub upload_url: String,
    pub s3_key: String,
    pub expires_in: u64,
}

/// Payload xác nhận sau khi client PUT xong lên S3 (`POST /api/v1/files/commit`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitUploadRequest {
    pub file_id: Uuid,
}

/// Phản hồi sau khi server xác minh đối tượng S3 và khớp 100% `SHA-256`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitUploadResponse {
    pub file_id: Uuid,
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

/// Ký AWS Signature Version 4 Query-String Presigned URL (tương thích Supabase Storage S3 / MinIO).
pub fn sign_presigned_url(
    cfg: &StorageConfig,
    method: PresignMethod,
    s3_key: &str,
    expires_secs: u64,
    now: DateTime<Utc>,
) -> Result<String, ApiError> {
    let (scheme, host_and_prefix) = parse_endpoint(&cfg.endpoint)?;
    let (host, base_path) = match host_and_prefix.find('/') {
        Some(idx) => (&host_and_prefix[..idx], &host_and_prefix[idx..]),
        None => (host_and_prefix, ""),
    };

    let canonical_uri = format!(
        "{}/{}/{}",
        base_path.trim_end_matches('/'),
        uri_encode_segment(&cfg.bucket),
        s3_key
            .split('/')
            .map(uri_encode_segment)
            .collect::<Vec<_>>()
            .join("/")
    );

    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let credential_scope = format!("{date_stamp}/{}/s3/aws4_request", cfg.region);
    let credential = format!("{}/{credential_scope}", cfg.access_key);

    let mut params = [
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_owned()),
        ("X-Amz-Credential", credential),
        ("X-Amz-Date", amz_date.clone()),
        ("X-Amz-Expires", expires_secs.to_string()),
        ("X-Amz-SignedHeaders", "host".to_owned()),
    ];
    params.sort_by(|a, b| a.0.cmp(b.0));

    let canonical_query = params
        .iter()
        .map(|(k, v)| format!("{}={}", uri_encode_segment(k), uri_encode_segment(v)))
        .collect::<Vec<_>>()
        .join("&");

    let canonical_headers = format!("host:{host}\n");
    let canonical_request = format!(
        "{}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\nhost\nUNSIGNED-PAYLOAD",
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

fn parse_endpoint(endpoint: &str) -> Result<(&str, &str), ApiError> {
    if let Some(rest) = endpoint.strip_prefix("https://") {
        Ok(("https", rest.trim_end_matches('/')))
    } else if let Some(rest) = endpoint.strip_prefix("http://") {
        Ok(("http", rest.trim_end_matches('/')))
    } else {
        Err(ApiError::validation(
            "S3_ENDPOINT phải bắt đầu bằng `http://` hoặc `https://`.",
        ))
    }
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
        let url = sign_presigned_url(
            &cfg,
            PresignMethod::Put,
            "tenant-1/MOD-012/owner-1/file_1.pdf",
            300,
            now,
        )
        .unwrap();

        assert!(url.starts_with(
            "http://127.0.0.1:54321/storage/v1/s3/vietqora-vault/tenant-1/MOD-012/owner-1/file_1.pdf?"
        ));
        assert!(url.contains("X-Amz-Algorithm=AWS4-HMAC-SHA256"));
        assert!(url.contains("X-Amz-Expires=300"));
        assert!(url.contains("X-Amz-Signature="));

        // Ký lại cùng đầu vào phải cho kết quả xác định 100%.
        let url2 = sign_presigned_url(
            &cfg,
            PresignMethod::Put,
            "tenant-1/MOD-012/owner-1/file_1.pdf",
            300,
            now,
        )
        .unwrap();
        assert_eq!(url, url2);
    }
}
