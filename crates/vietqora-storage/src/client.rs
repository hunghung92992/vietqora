//! Client S3-compatible phục vụ quy trình 2 bước `presign` → `commit` xác thực `SHA-256`.

use std::time::Duration;

use chrono::Utc;

use vietqora_domain::ApiError;

use crate::config::StorageConfig;
use crate::presign::{PresignMethod, sign_presigned_url};
use crate::validation::verify_sha256_bytes;

#[derive(Clone)]
pub struct StorageClient {
    config: StorageConfig,
    http: reqwest::Client,
}

impl StorageClient {
    pub fn new(config: StorageConfig) -> Result<Self, ApiError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| ApiError::internal())?;
        Ok(Self { config, http })
    }

    pub fn config(&self) -> &StorageConfig {
        &self.config
    }

    /// Bước 1: Sinh Presigned PUT URL ngắn hạn để client tải trực tiếp lên `S3_ENDPOINT`.
    pub fn presign_put(&self, s3_key: &str) -> Result<(String, u64), ApiError> {
        let ttl = self.config.presign_put_ttl_secs;
        let url = sign_presigned_url(&self.config, PresignMethod::Put, s3_key, ttl, Utc::now())?;
        Ok((url, ttl))
    }

    /// Sinh Presigned GET URL ngắn hạn phục vụ tải xuống riêng tư.
    pub fn presign_get(&self, s3_key: &str) -> Result<(String, u64), ApiError> {
        let ttl = self.config.presign_get_ttl_secs;
        let url = sign_presigned_url(&self.config, PresignMethod::Get, s3_key, ttl, Utc::now())?;
        Ok((url, ttl))
    }

    /// Bước 3 (`commit`): Server tự tải object từ S3, kiểm tra kích thước & tính lại `SHA-256`.
    /// Nếu không khớp sẽ tự động xóa object rác trên S3 và trả `422 FILE_INTEGRITY_MISMATCH`.
    pub async fn verify_uploaded_object(
        &self,
        s3_key: &str,
        expected_size_bytes: u64,
        expected_sha256: &str,
    ) -> Result<String, ApiError> {
        let (get_url, _) = self.presign_get(s3_key)?;
        let resp = self
            .http
            .get(&get_url)
            .send()
            .await
            .map_err(|_| ApiError::file_integrity_mismatch("Không truy cập được đối tượng trên S3."))?;

        if !resp.status().is_success() {
            return Err(ApiError::file_integrity_mismatch(
                "Tệp chưa tồn tại trên kho lưu trữ S3.",
            ));
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|_| ApiError::file_integrity_mismatch("Không đọc được dữ liệu tệp từ S3."))?;

        if bytes.len() as u64 != expected_size_bytes {
            let _ = self.delete_object(s3_key).await;
            return Err(ApiError::file_integrity_mismatch(
                "Dung lượng tệp thực tế trên S3 không khớp giá trị đã khai báo.",
            ));
        }

        match verify_sha256_bytes(&bytes, expected_sha256) {
            Ok(verified) => Ok(verified),
            Err(err) => {
                let _ = self.delete_object(s3_key).await;
                Err(err)
            }
        }
    }

    /// Xóa object trên S3 (dọn rác `PENDING_UPLOAD` hoặc khi `SHA-256` không khớp).
    pub async fn delete_object(&self, s3_key: &str) -> Result<(), ApiError> {
        let url = sign_presigned_url(
            &self.config,
            PresignMethod::Delete,
            s3_key,
            60,
            Utc::now(),
        )?;
        let _ = self.http.delete(&url).send().await;
        Ok(())
    }
}
