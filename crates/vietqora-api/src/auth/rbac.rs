//! RBAC 2 lớp + Scoped Permissions Guard (`WEB_SPEC.md v3.0-RS §1.4`).

use vietqora_domain::{ApiError, PermissionFlag, RoleCode, TenantContext};

/// Chặn ghi đối với `VIEWER`, user bị Soft Lock và Lab không ở `ACTIVE (LAB-04)`.
pub fn require_write(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_can_write()
}

/// Kiểm tra cờ quyền nhạy cảm Lớp 2 (`permission_flags`).
pub fn require_flag(ctx: &TenantContext, flag: PermissionFlag) -> Result<(), ApiError> {
    ctx.require_flag(flag)
}

/// Chỉ cho phép `SUPER_ADMIN` (`ACC-001`).
pub fn require_super_admin(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_user_active()?;
    if ctx.role == RoleCode::SuperAdmin {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

/// Cho phép `LAB_ADMIN` trong Lab `ACTIVE` của mình hoặc `SUPER_ADMIN` (đang vào Lab hoặc hệ thống).
pub fn require_lab_admin(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_user_active()?;
    match ctx.role {
        RoleCode::SuperAdmin => Ok(()),
        RoleCode::LabAdmin => ctx.ensure_lab_active(),
        _ => Err(ApiError::forbidden()),
    }
}

/// Kiểm tra quyền cập nhật Cấp 1 cho 1 ngăn chương 2429-BYT (`1..=12`).
pub fn require_iso2429_chapter_edit(ctx: &TenantContext, chapter: u8) -> Result<(), ApiError> {
    ctx.ensure_lab_active()?;
    if ctx.can_edit_iso2429_chapter(chapter) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

/// Kiểm tra quyền cập nhật Cấp 1 cho 1 ngăn Tủ Hồ sơ Khẳng định HIV (`1..=8`).
pub fn require_hiv_drawer_edit(ctx: &TenantContext, drawer: u8) -> Result<(), ApiError> {
    ctx.ensure_lab_active()?;
    if ctx.can_edit_hiv_drawer(drawer) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

/// Kiểm tra quyền mở Content Studio cho phân hệ Tri thức (`MOD-005`..`MOD-010`).
pub fn require_knowledge_mod_edit(ctx: &TenantContext, module_code: &str) -> Result<(), ApiError> {
    ctx.ensure_lab_active()?;
    if ctx.can_edit_knowledge_mod(module_code) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

/// Kiểm tra quyền Cấp 1 quản lý/soạn thảo SOP & Biểu mẫu (`/documents`).
pub fn require_documents_edit(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_lab_active()?;
    if ctx.can_edit_documents() {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

pub fn require_validation_guide_edit(ctx: &TenantContext) -> Result<(), ApiError> {
    require_write(ctx)?;
    if ctx.role.may_approve() || ctx.scoped_permissions.can_edit_validation_guides() {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    use vietqora_domain::{LabStatus, ScopedPermissions};

    fn make_ctx(role: RoleCode) -> TenantContext {
        TenantContext {
            tenant_id: Uuid::nil(),
            user_id: Uuid::nil(),
            role,
            lab_status: LabStatus::Active,
            is_active: true,
            permission_flags: Vec::new(),
            scoped_permissions: ScopedPermissions::default(),
            super_session_id: None,
        }
    }

    #[test]
    fn viewer_blocked_from_all_write_and_scoped_mutations() {
        let viewer = make_ctx(RoleCode::Viewer);
        assert!(require_write(&viewer).is_err());
        assert!(require_iso2429_chapter_edit(&viewer, 1).is_err());
        assert!(require_hiv_drawer_edit(&viewer, 1).is_err());
        assert!(require_knowledge_mod_edit(&viewer, "MOD-005").is_err());
        assert!(require_documents_edit(&viewer).is_err());
    }

    #[test]
    fn flag_and_super_guards_work() {
        let super_ctx = make_ctx(RoleCode::SuperAdmin);
        assert!(require_super_admin(&super_ctx).is_ok());

        let mut staff = make_ctx(RoleCode::LabStaff);
        assert!(require_super_admin(&staff).is_err());
        assert!(require_flag(&staff, PermissionFlag::EmergencyUnlockHardlock).is_err());
        staff
            .permission_flags
            .push(PermissionFlag::EmergencyUnlockHardlock);
        assert!(require_flag(&staff, PermissionFlag::EmergencyUnlockHardlock).is_ok());
    }

    #[test]
    fn validation_guide_edit_all_six_roles_and_scoped_grant() {
        for role in RoleCode::ALL {
            let ctx = make_ctx(role);
            assert_eq!(
                require_validation_guide_edit(&ctx).is_ok(),
                role.may_approve()
            );
        }
        let mut staff = make_ctx(RoleCode::LabStaff);
        staff.scoped_permissions.validation_guide_editor = true;
        assert!(require_validation_guide_edit(&staff).is_ok());
        let mut viewer = make_ctx(RoleCode::Viewer);
        viewer.scoped_permissions.validation_guide_editor = true;
        assert!(require_validation_guide_edit(&viewer).is_err());
    }
}
