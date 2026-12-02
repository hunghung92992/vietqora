//! # vietqora-storage
//!
//! Client **Supabase Storage S3-compatible** (`S3_ENDPOINT`) của VIETQORA (`v3.0-RS`):
//! - Cô lập tuyệt đối theo prefix `{tenant_id}/{owner_module}/{owner_id}/{file_id}_{safe_name}`.
//! - Whitelist MIME chuẩn y tế (cấm tuyệt đối `.html`, `.svg`, `.exe`, `.js`; chỉ cho `.glb` ở `MOD-007`).
//! - Quy trình tải tệp bảo mật 2 bước: [`presign`] (AWS SigV4 Presigned PUT/GET URL) → [`client`]
//!   tự tải & tính lại **`SHA-256`** trên server trước khi xác nhận `COMMITTED`.

pub mod client;
pub mod config;
pub mod presign;
pub mod validation;

pub use client::StorageClient;
pub use config::{DEFAULT_BUCKET, DEFAULT_GET_TTL_SECS, DEFAULT_PUT_TTL_SECS, StorageConfig};
pub use presign::{
    CommitUploadRequest, CommitUploadResponse, DownloadUrlResponse, PresignMethod,
    PresignUploadRequest, PresignUploadResponse, sign_presigned_url,
};
pub use validation::{
    build_tenant_s3_key, compute_sha256_hex, sanitize_file_name, validate_mime_type,
    verify_sha256_bytes,
};
