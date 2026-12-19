//! # vietqora-storage
//!
//! Client **Supabase Storage S3-compatible** (`S3_ENDPOINT`) của VIETQORA (`v3.0-RS`):
//! - Cô lập tuyệt đối theo prefix `{tenant_id}/{owner_module}/{owner_id}/{file_id}_{safe_name}`.
//! - Whitelist MIME + đuôi tệp + magic bytes chuẩn y tế (cấm tuyệt đối `.html`, `.svg`, `.exe`, `.js`; chỉ cho `.glb` ở `MOD-007`).
//! - Quy trình tải tệp bảo mật 2 bước: [`presign`] (AWS SigV4 Presigned PUT URL trên staging key, khóa `Content-Type`)
//!   → [`client`] tự stream tính lại **`SHA-256`**, kiểm magic bytes và thăng hạng (`CopyObject`) sang key đích bất biến.

pub mod client;
pub mod config;
pub mod presign;
pub mod validation;

pub use client::{ObjectHead, StorageClient, VerifyObjectError};
pub use config::{
    DEFAULT_BUCKET, DEFAULT_GET_TTL_SECS, DEFAULT_LOGO_GET_TTL_SECS, DEFAULT_PUT_TTL_SECS,
    MAX_FILE_SIZE_BYTES, MAX_LOGO_FILE_SIZE_BYTES, StorageConfig,
};
pub use presign::{
    CommitUploadRequest, CommitUploadResponse, DownloadUrlResponse, PresignMethod,
    PresignUploadRequest, PresignUploadResponse, SignedCopyRequest, sign_copy_object_request,
    sign_presigned_get_attachment_url, sign_presigned_get_inline_image_url, sign_presigned_put_url,
    sign_presigned_url,
};
pub use validation::{
    build_staging_s3_key, build_tenant_s3_key, build_verifying_s3_key, compute_sha256_hex,
    infer_safe_logo_mime_from_key, is_allowed_logo_mime, is_allowed_validation_video_mime,
    sanitize_file_name, validate_file_extension_for_mime, validate_file_size, validate_magic_bytes,
    validate_mime_type, validate_owner_module, validate_sha256_hex, validate_tenant_logo_s3_key,
    validate_tenant_s3_key, verify_sha256_bytes,
};
