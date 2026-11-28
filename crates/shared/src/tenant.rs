//! Ngữ cảnh tenant (Lab) của một request đã xác thực.
//!
//! 1 tenant = 1 Lab = `saas_tenants.id` (D-02). `TenantContext` chỉ được dựng
//! bởi middleware sau khi xác thực JWT; các tầng truy vấn dùng nó để
//! `set_config('app.current_tenant_id', …)` trong transaction (RLS).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::ApiError;
use crate::roles::{AccountTier, LabStatus, RoleCode};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenantContext {
    /// Lab đang làm việc (với Super: Lab chọn qua `Lab Switcher`).
    pub tenant_id: Uuid,
    /// `iam_users.id` = `auth.users.id`.
    pub user_id: Uuid,
    pub role: RoleCode,
    pub lab_status: LabStatus,
    /// Phiên can thiệp Super (`iam_super_lab_sessions.id`) nếu có.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub super_session_id: Option<Uuid>,
}

impl TenantContext {
    pub fn account_tier(&self) -> AccountTier {
        self.role.account_tier()
    }

    /// `actor_is_super` dùng cho audit (`FR-064`).
    pub fn actor_is_super(&self) -> bool {
        matches!(self.role, RoleCode::Superadmin)
    }

    /// Chặn truy cập phân hệ nghiệp vụ khi Lab không ở `LAB-04`.
    pub fn ensure_lab_active(&self) -> Result<(), ApiError> {
        if self.lab_status.allows_business_access() {
            Ok(())
        } else {
            Err(ApiError::lab_not_active())
        }
    }

    /// Lớp chặn ghi thô (VIEWER + Lab không hoạt động). Quyền chi tiết theo
    /// module vẫn kiểm tra ở `iam_member_permissions`.
    pub fn ensure_can_write(&self) -> Result<(), ApiError> {
        self.ensure_lab_active()?;
        if self.role.is_read_only() {
            return Err(ApiError::forbidden());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(role: RoleCode, status: LabStatus) -> TenantContext {
        TenantContext {
            tenant_id: Uuid::nil(),
            user_id: Uuid::nil(),
            role,
            lab_status: status,
            super_session_id: None,
        }
    }

    #[test]
    fn viewer_cannot_write() {
        let e = ctx(RoleCode::Viewer, LabStatus::Active)
            .ensure_can_write()
            .unwrap_err();
        assert_eq!(e.status, 403);
        assert!(
            ctx(RoleCode::LabStaff, LabStatus::Active)
                .ensure_can_write()
                .is_ok()
        );
    }

    #[test]
    fn suspended_lab_blocks_everyone() {
        let e = ctx(RoleCode::Admin, LabStatus::Suspended)
            .ensure_can_write()
            .unwrap_err();
        assert_eq!(e.title, "LAB_NOT_ACTIVE");
        assert!(
            ctx(RoleCode::Admin, LabStatus::Pending)
                .ensure_lab_active()
                .is_err()
        );
    }

    #[test]
    fn super_flag() {
        assert!(ctx(RoleCode::Superadmin, LabStatus::Active).actor_is_super());
        assert!(!ctx(RoleCode::Admin, LabStatus::Active).actor_is_super());
    }
}
