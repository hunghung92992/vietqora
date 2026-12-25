//! Cấu hình kết nối Supabase Storage S3-compatible (`S3_ENDPOINT`).

use std::fmt;

/// Tên bucket riêng tư mặc định trên Supabase Storage (`Bước 1.4`).
pub const DEFAULT_BUCKET: &str = "vietqora-evidence";
/// Giới hạn kích thước tối đa mỗi tệp bằng chứng (50 MiB, khớp `supabase/config.jsonc`).
pub const MAX_FILE_SIZE_BYTES: u64 = 50 * 1024 * 1024;
/// Giới hạn kích thước tối đa cho ảnh logo cơ quan của Lab (2 MiB).
pub const MAX_LOGO_FILE_SIZE_BYTES: u64 = 2 * 1024 * 1024;
/// TTL mặc định của Presigned PUT URL (giây) — ngắn hạn để giảm cửa sổ replay trên staging key.
pub const DEFAULT_PUT_TTL_SECS: u64 = 120;
/// TTL mặc định của Presigned GET URL (giây).
pub const DEFAULT_GET_TTL_SECS: u64 = 120;
/// TTL ngắn hạn cho Presigned GET URL hiển thị inline ảnh logo cơ quan (30 phút, đồng bộ ngưỡng Auto-Lock).
pub const DEFAULT_LOGO_GET_TTL_SECS: u64 = 1800;

#[derive(Clone, PartialEq, Eq)]
pub struct StorageConfig {
    /// Endpoint nội bộ dùng cho thao tác server-to-server (`HEAD`, `GET` verify, `CopyObject`, `DELETE`).
    pub endpoint: String,
    /// Endpoint công khai (HTTPS) dùng để ký Presigned PUT/GET trả về cho trình duyệt (tùy chọn).
    /// Khi `None`, mặc định dùng `endpoint`.
    pub public_endpoint: Option<String>,
    pub bucket: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    pub presign_put_ttl_secs: u64,
    pub presign_get_ttl_secs: u64,
}

impl StorageConfig {
    pub fn new(
        endpoint: impl Into<String>,
        region: impl Into<String>,
        access_key: impl Into<String>,
        secret_key: impl Into<String>,
    ) -> Self {
        Self {
            endpoint: endpoint.into().trim_end_matches('/').to_owned(),
            public_endpoint: None,
            bucket: DEFAULT_BUCKET.to_owned(),
            region: region.into(),
            access_key: access_key.into(),
            secret_key: secret_key.into(),
            presign_put_ttl_secs: DEFAULT_PUT_TTL_SECS,
            presign_get_ttl_secs: DEFAULT_GET_TTL_SECS,
        }
    }

    pub fn with_public_endpoint(mut self, public_endpoint: impl Into<String>) -> Self {
        let trimmed = public_endpoint
            .into()
            .trim()
            .trim_end_matches('/')
            .to_owned();
        self.public_endpoint = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self
    }

    pub fn presign_endpoint(&self) -> &str {
        self.public_endpoint.as_deref().unwrap_or(&self.endpoint)
    }
}

// Không bao giờ in `access_key` hay `secret_key` ra log.
impl fmt::Debug for StorageConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StorageConfig")
            .field("endpoint", &self.endpoint)
            .field("public_endpoint", &self.public_endpoint)
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .field("access_key", &"<redacted>")
            .field("secret_key", &"<redacted>")
            .field("presign_put_ttl_secs", &self.presign_put_ttl_secs)
            .field("presign_get_ttl_secs", &self.presign_get_ttl_secs)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_redacts_s3_credentials() {
        let cfg = StorageConfig::new(
            "http://127.0.0.1:54321/storage/v1/s3/",
            "local",
            "ak_secret_123",
            "sk_super_secret_456",
        );
        assert_eq!(cfg.endpoint, "http://127.0.0.1:54321/storage/v1/s3");
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("ak_secret_123"));
        assert!(!dbg.contains("sk_super_secret_456"));
    }
}
