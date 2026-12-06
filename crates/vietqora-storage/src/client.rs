//! Client S3-compatible phục vụ quy trình 2 bước `presign` → `commit` xác thực `SHA-256`,
//! kiểm tra `Content-Type` + magic bytes và thăng hạng từ staging key sang key đích bất biến.

use std::time::Duration;

use chrono::Utc;
use reqwest::StatusCode;
use sha2::{Digest, Sha256};

use vietqora_domain::{ApiError, ErrorCode};

use crate::config::{MAX_FILE_SIZE_BYTES, StorageConfig};
use crate::presign::{
    PresignMethod, sign_copy_object_request, sign_presigned_get_attachment_url,
    sign_presigned_get_inline_image_url, sign_presigned_put_url, sign_presigned_url,
};
use crate::validation::{
    infer_safe_logo_mime_from_key, validate_file_size, validate_magic_bytes, validate_sha256_hex,
};

const MAGIC_BYTES_PEEK_LEN: usize = 64;
const INTERNAL_S3_OP_TTL_SECS: u64 = 60;

/// Trạng thái kiểm tra nhanh đối tượng trên S3 qua `HeadObject`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectHead {
    Missing,
    Present {
        content_length: Option<u64>,
        content_type: Option<String>,
    },
}

/// Phân loại lỗi khi xác minh đối tượng tải lên để tầng API quyết định dọn rác an toàn
/// (KHÔNG bao giờ xóa `PENDING_UPLOAD` hoặc đối tượng khi lỗi hạ tầng tạm thời / `Missing`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyObjectError {
    Missing,
    IntegrityMismatch(String),
    StorageUnavailable(String),
}

impl VerifyObjectError {
    /// Trả `true` khi lỗi là sai lệch toàn vẹn xác định (nên xóa tệp staging + bản ghi pending).
    pub const fn is_definitive_integrity_failure(&self) -> bool {
        matches!(self, Self::IntegrityMismatch(_))
    }

    pub fn into_api_error(self) -> ApiError {
        match self {
            Self::Missing => {
                ApiError::file_integrity_mismatch("Tệp chưa tồn tại trên kho lưu trữ S3.")
            }
            Self::IntegrityMismatch(msg) => ApiError::file_integrity_mismatch(msg),
            Self::StorageUnavailable(msg) => ApiError::new(ErrorCode::DatabaseUnavailable, msg),
        }
    }
}

#[derive(Clone)]
pub struct StorageClient {
    config: StorageConfig,
    http: reqwest::Client,
}

impl StorageClient {
    pub fn new(config: StorageConfig) -> Result<Self, ApiError> {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| ApiError::internal())?;
        Ok(Self { config, http })
    }

    pub fn config(&self) -> &StorageConfig {
        &self.config
    }

    /// Bước 1: Sinh Presigned PUT URL ngắn hạn khóa chặt `Content-Type` vào staging key.
    pub fn presign_put(&self, s3_key: &str, content_type: &str) -> Result<(String, u64), ApiError> {
        let ttl = self.config.presign_put_ttl_secs;
        let url = sign_presigned_put_url(&self.config, s3_key, content_type, ttl, Utc::now())?;
        Ok((url, ttl))
    }

    /// Sinh Presigned GET URL ngắn hạn phục vụ tải xuống riêng tư (kèm `Content-Disposition: attachment`).
    pub fn presign_get(
        &self,
        s3_key: &str,
        download_file_name: Option<&str>,
    ) -> Result<(String, u64), ApiError> {
        let ttl = self.config.presign_get_ttl_secs;
        let url = sign_presigned_get_attachment_url(
            &self.config,
            s3_key,
            download_file_name,
            ttl,
            Utc::now(),
        )?;
        Ok((url, ttl))
    }

    /// Sinh Presigned GET URL ngắn hạn phục vụ hiển thị inline ảnh đã qua kiểm định (logo PNG/JPEG/WebP),
    /// ghim chặt `response-content-type` trong chữ ký SigV4 để ngăn XSS inline.
    pub fn presign_inline_get(
        &self,
        s3_key: &str,
        ttl_secs: u64,
    ) -> Result<(String, u64), ApiError> {
        let safe_mime = infer_safe_logo_mime_from_key(s3_key).ok_or_else(|| {
            ApiError::validation(
                "Chỉ cho phép ký inline GET URL cho ảnh PNG, JPEG hoặc WebP an toàn.",
            )
        })?;
        let url = sign_presigned_get_inline_image_url(
            &self.config,
            s3_key,
            safe_mime,
            ttl_secs,
            Utc::now(),
        )?;
        Ok((url, ttl_secs))
    }

    /// Kiểm tra sự tồn tại, `Content-Length` và `Content-Type` của đối tượng trên S3 bằng `HEAD`.
    pub async fn head_object(&self, s3_key: &str) -> Result<ObjectHead, VerifyObjectError> {
        let url = sign_presigned_url(
            &self.config,
            PresignMethod::Head,
            s3_key,
            INTERNAL_S3_OP_TTL_SECS,
            Utc::now(),
        )
        .map_err(|e| VerifyObjectError::StorageUnavailable(e.detail))?;

        let resp = self.http.head(&url).send().await.map_err(|e| {
            tracing::error!(error = %e, s3_key, "StorageClient::head_object lỗi kết nối S3");
            VerifyObjectError::StorageUnavailable(
                "Kho lưu trữ S3 tạm thời không phản hồi, vui lòng thử lại.".to_owned(),
            )
        })?;

        if resp.status() == StatusCode::NOT_FOUND {
            return Ok(ObjectHead::Missing);
        }
        if resp.status().is_server_error() || resp.status() == StatusCode::TOO_MANY_REQUESTS {
            tracing::error!(status = %resp.status(), s3_key, "StorageClient::head_object S3 trả lỗi 5xx/429");
            return Err(VerifyObjectError::StorageUnavailable(
                "Kho lưu trữ S3 tạm thời gặp sự cố, vui lòng thử lại.".to_owned(),
            ));
        }
        if !resp.status().is_success() {
            return Ok(ObjectHead::Missing);
        }

        let content_length = resp
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok());
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| {
                s.split(';')
                    .next()
                    .unwrap_or(s)
                    .trim()
                    .to_ascii_lowercase()
            });

        Ok(ObjectHead::Present {
            content_length,
            content_type,
        })
    }

    /// Kiểm tra nhanh đối tượng có đang tồn tại trên S3 không.
    pub async fn object_exists(&self, s3_key: &str) -> Result<bool, ApiError> {
        match self.head_object(s3_key).await {
            Ok(ObjectHead::Present { .. }) => Ok(true),
            Ok(ObjectHead::Missing) => Ok(false),
            Err(err) => Err(err.into_api_error()),
        }
    }

    /// Xác minh đối tượng trên staging key: `HEAD` (tồn tại + kích thước + `Content-Type`)
    /// rồi stream `O(1)` RAM kiểm tra magic bytes, kích thước thực tế và `SHA-256`.
    /// KHÔNG tự xóa đối tượng bên trong hàm này để tầng gọi quyết định dọn rác nguyên tử.
    pub async fn verify_uploaded_object(
        &self,
        s3_key: &str,
        expected_size_bytes: u64,
        expected_mime_type: &str,
        expected_sha256: &str,
    ) -> Result<String, VerifyObjectError> {
        validate_file_size(expected_size_bytes)
            .map_err(|e| VerifyObjectError::IntegrityMismatch(e.detail))?;
        let expected_hex = validate_sha256_hex(expected_sha256)
            .map_err(|e| VerifyObjectError::IntegrityMismatch(e.detail))?;
        let expected_mime = expected_mime_type.trim().to_ascii_lowercase();

        match self.head_object(s3_key).await? {
            ObjectHead::Missing => return Err(VerifyObjectError::Missing),
            ObjectHead::Present {
                content_length,
                content_type,
            } => {
                if let Some(actual_len) = content_length
                    && (actual_len != expected_size_bytes || actual_len > MAX_FILE_SIZE_BYTES)
                {
                    return Err(VerifyObjectError::IntegrityMismatch(
                        "Dung lượng tệp thực tế trên S3 không khớp giá trị đã khai báo.".to_owned(),
                    ));
                }
                if let Some(actual_ct) = content_type
                    && actual_ct != expected_mime
                {
                    return Err(VerifyObjectError::IntegrityMismatch(format!(
                        "Content-Type thực tế trên S3 (`{actual_ct}`) không khớp `{expected_mime}` đã khai báo."
                    )));
                }
            }
        }

        let get_url = sign_presigned_url(
            &self.config,
            PresignMethod::Get,
            s3_key,
            INTERNAL_S3_OP_TTL_SECS,
            Utc::now(),
        )
        .map_err(|e| VerifyObjectError::StorageUnavailable(e.detail))?;

        let mut resp = self.http.get(&get_url).send().await.map_err(|e| {
            tracing::error!(error = %e, s3_key, "StorageClient::verify_uploaded_object lỗi GET S3");
            VerifyObjectError::StorageUnavailable(
                "Kho lưu trữ S3 tạm thời không phản hồi khi xác minh tệp.".to_owned(),
            )
        })?;

        if resp.status() == StatusCode::NOT_FOUND {
            return Err(VerifyObjectError::Missing);
        }
        if resp.status().is_server_error() || resp.status() == StatusCode::TOO_MANY_REQUESTS {
            tracing::error!(status = %resp.status(), s3_key, "StorageClient::verify_uploaded_object S3 trả 5xx/429");
            return Err(VerifyObjectError::StorageUnavailable(
                "Kho lưu trữ S3 tạm thời gặp sự cố khi đọc tệp.".to_owned(),
            ));
        }
        if !resp.status().is_success() {
            return Err(VerifyObjectError::Missing);
        }

        let mut hasher = Sha256::new();
        let mut actual_size: u64 = 0;
        let mut head_buf: Vec<u8> = Vec::with_capacity(MAGIC_BYTES_PEEK_LEN);

        while let Some(chunk) = resp.chunk().await.map_err(|e| {
            tracing::error!(error = %e, s3_key, "StorageClient::verify_uploaded_object lỗi đọc stream S3");
            VerifyObjectError::StorageUnavailable(
                "Đọc luồng dữ liệu từ kho lưu trữ S3 bị gián đoạn.".to_owned(),
            )
        })? {
            actual_size = actual_size.saturating_add(chunk.len() as u64);
            if actual_size > expected_size_bytes || actual_size > MAX_FILE_SIZE_BYTES {
                drop(resp);
                return Err(VerifyObjectError::IntegrityMismatch(
                    "Dung lượng tệp thực tế trên S3 vượt quá giá trị đã khai báo.".to_owned(),
                ));
            }
            if head_buf.len() < MAGIC_BYTES_PEEK_LEN {
                let take = (MAGIC_BYTES_PEEK_LEN - head_buf.len()).min(chunk.len());
                head_buf.extend_from_slice(&chunk[..take]);
            }
            hasher.update(&chunk);
        }

        if actual_size != expected_size_bytes {
            return Err(VerifyObjectError::IntegrityMismatch(
                "Dung lượng tệp thực tế trên S3 không khớp giá trị đã khai báo.".to_owned(),
            ));
        }

        validate_magic_bytes(&expected_mime, &head_buf)
            .map_err(|e| VerifyObjectError::IntegrityMismatch(e.detail))?;

        let actual_sha256 = hex::encode(hasher.finalize());
        if actual_sha256 != expected_hex {
            return Err(VerifyObjectError::IntegrityMismatch(
                "Mã băm SHA-256 thực tế của tệp trên S3 không khớp với giá trị đã khai báo."
                    .to_owned(),
            ));
        }

        Ok(actual_sha256)
    }

    /// Thăng hạng đối tượng từ staging key sang key đích bất biến bằng S3 `CopyObject`
    /// để client không bao giờ có quyền PUT ghi đè đối tượng đã `COMMITTED`.
    pub async fn copy_object(
        &self,
        source_key: &str,
        dest_key: &str,
        content_type: &str,
    ) -> Result<(), ApiError> {
        let signed =
            sign_copy_object_request(&self.config, source_key, dest_key, content_type, Utc::now())?;
        let resp = self
            .http
            .put(&signed.url)
            .header(reqwest::header::CONTENT_TYPE, &signed.content_type)
            .header("x-amz-content-sha256", &signed.content_sha256)
            .header("x-amz-copy-source", &signed.copy_source)
            .header("x-amz-date", &signed.amz_date)
            .header("x-amz-metadata-directive", "REPLACE")
            .header(reqwest::header::AUTHORIZATION, &signed.authorization)
            .send()
            .await
            .map_err(|e| {
                tracing::error!(error = %e, source_key, dest_key, "StorageClient::copy_object lỗi kết nối S3");
                ApiError::new(
                    ErrorCode::DatabaseUnavailable,
                    "Không thể sao chép đối tượng sang kho lưu trữ bất biến S3.",
                )
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            tracing::error!(%status, source_key, dest_key, body, "StorageClient::copy_object thất bại");
            return Err(ApiError::new(
                ErrorCode::DatabaseUnavailable,
                "Không thể hoàn tất thăng hạng tệp sang kho lưu trữ bất biến S3.",
            ));
        }
        Ok(())
    }

    /// Xóa object trên S3 (dọn staging key sau khi thăng hạng hoặc khi `SHA-256` không khớp).
    pub async fn delete_object(&self, s3_key: &str) -> Result<(), ApiError> {
        let url = sign_presigned_url(
            &self.config,
            PresignMethod::Delete,
            s3_key,
            INTERNAL_S3_OP_TTL_SECS,
            Utc::now(),
        )?;
        let resp = self.http.delete(&url).send().await.map_err(|e| {
            tracing::warn!(error = %e, s3_key, "StorageClient::delete_object lỗi kết nối S3");
            ApiError::internal()
        })?;
        if !resp.status().is_success() && resp.status() != StatusCode::NOT_FOUND {
            tracing::warn!(status = %resp.status(), s3_key, "StorageClient::delete_object trả trạng thái lỗi");
            return Err(ApiError::internal());
        }
        Ok(())
    }
}
