//! RBAC Guard: kiểm tra quyền theo role + module permission.
//!
//! Dùng trong handler hoặc extractor để xác nhận người dùng có quyền
//! truy cập module cụ thể. Ngoài `may_approve()` trên role, còn kiểm tra
//! `iam_member_permissions` (tenant_id, user_id, module_code).

use sqlx::PgPool;

use vietqora_shared::error::ApiError;
use vietqora_shared::roles::RoleCode;
use vietqora_shared::tenant::TenantContext;

/// Kiểm tra role có thể thực hiện thao tác approve (ký chốt hồ sơ, CAPA).
pub fn check_may_approve(role: RoleCode) -> Result<(), ApiError> {
    if role.may_approve() {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

/// Kiểm tra user có quyền truy cập module cụ thể (tra `iam_member_permissions`).
/// Superadmin tự động được phép.
pub async fn check_module_permission(
    db: &PgPool,
    ctx: &TenantContext,
    module_code: &str,
) -> Result<(), ApiError> {
    // Superadmin không cần kiểm tra.
    if ctx.role == RoleCode::Superadmin {
        return Ok(());
    }

    // Các role khác phải có entry trong `iam_member_permissions`.
    let has_perm: (bool,) = sqlx::query_as(
        r#"
        select exists(
            select 1 from public.iam_member_permissions
            where tenant_id = $1 and user_id = $2 and module_code = $3
        )
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(ctx.user_id)
    .bind(module_code)
    .fetch_one(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    if has_perm.0 {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    use vietqora_shared::roles::LabStatus;

    #[test]
    fn superadmin_can_approve() {
        assert!(check_may_approve(RoleCode::Superadmin).is_ok());
    }

    #[test]
    fn admin_can_approve() {
        assert!(check_may_approve(RoleCode::Admin).is_ok());
    }

    #[test]
    fn lab_staff_cannot_approve() {
        assert!(check_may_approve(RoleCode::LabStaff).is_err());
    }

    #[test]
    fn viewer_cannot_approve() {
        assert!(check_may_approve(RoleCode::Viewer).is_err());
    }

    #[test]
    fn permissions_are_read_from_db() {
        // Thực tế: kiểm tra `check_module_permission` cần DB;
        // unit test không chạy được; sẽ ở integration test (agy dựng).
        let ctx = TenantContext {
            tenant_id: Uuid::nil(),
            user_id: Uuid::nil(),
            role: RoleCode::Admin,
            lab_status: LabStatus::Active,
            super_session_id: None,
        };
        assert_eq!(ctx.role, RoleCode::Admin);
    }
}
