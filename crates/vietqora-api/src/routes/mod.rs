//! Nhóm route của `vietqora-api`.
//! - `/health` ở gốc (công khai).
//! - `/api/v1/*` là không gian API chuẩn hóa (`WEB_SPEC.md v3.0-RS §4.3`).

pub mod api_v1;
pub mod health;
