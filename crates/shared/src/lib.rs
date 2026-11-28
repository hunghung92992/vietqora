//! # vietqora-shared
//!
//! Kiểu dữ liệu dùng chung cho toàn bộ workspace VIETQORA:
//! - [`ApiError`] / [`ErrorCode`]: lỗi chuẩn hóa (RFC 9457 Problem Details).
//! - [`ApiResponse`]: vỏ phản hồi thành công.
//! - [`TenantContext`]: ngữ cảnh Lab (tenant) của request đã xác thực.
//! - [`RoleCode`], [`AccountTier`], [`LabStatus`]: mô hình tài khoản & vòng đời Lab.
//! - [`WestgardRule`]: danh mục mã quy tắc Westgard (12 quy tắc + `7T`).
//! - [`AlertSource`], [`CapaSource`]: nguồn cảnh báo (6) và nguồn sự cố CAPA (5).

pub mod error;
pub mod response;
pub mod roles;
pub mod sources;
pub mod tenant;
pub mod westgard;

pub use error::{ApiError, ErrorCode};
pub use response::ApiResponse;
pub use roles::{AccountTier, LabStatus, RoleCode};
pub use sources::{AlertSource, CapaSource};
pub use tenant::TenantContext;
pub use westgard::{RuleScope, RuleSeverity, WestgardRule};
