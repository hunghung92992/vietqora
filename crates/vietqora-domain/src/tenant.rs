//! Ngữ cảnh tenant (Lab) của một request đã xác thực (`WEB_SPEC.md v3.0-RS`).
//!
//! `TenantContext` chỉ được dựng bởi auth middleware sau khi xác minh JWT JWKS
//! và tra `public.users` + `public.tenants`; tầng `vietqora-db::TenantTx` sử dụng nó
//! để `SET LOCAL ROLE vietqora_api` và `set_config` cho PostgreSQL RLS.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::ApiError;
use crate::lifecycle::LabStatus;
use crate::rbac::{
    AccountTier, PageAccessLevel, PermissionFlag, RoleCode, ScopedPermissions,
    knowledge_mod_to_page_key,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenantContext {
    /// Lab đang làm việc (với `SUPER_ADMIN`: Lab đã chọn qua `Super Lab Switcher`).
    pub tenant_id: Uuid,
    /// `public.users.id` = `auth.users.id`.
    pub user_id: Uuid,
    pub role: RoleCode,
    pub lab_status: LabStatus,
    /// Soft Lock nhân sự nghỉ việc (`public.users.is_active`).
    pub is_active: bool,
    /// Lớp 2: 7 cờ quyền nhạy cảm (`public.users.permission_flags`).
    #[serde(default)]
    pub permission_flags: Vec<PermissionFlag>,
    /// Phạm vi phân quyền chi tiết (`public.users.scoped_permissions`).
    #[serde(default)]
    pub scoped_permissions: ScopedPermissions,
    /// Phiên can thiệp Super (`super_lab_sessions.id`) nếu có.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub super_session_id: Option<Uuid>,
}

impl TenantContext {
    pub const fn account_tier(&self) -> AccountTier {
        self.role.account_tier()
    }

    /// `actor_is_super` ghi vào `audit_logs`.
    pub const fn actor_is_super(&self) -> bool {
        matches!(self.role, RoleCode::SuperAdmin)
    }

    pub const fn is_viewer(&self) -> bool {
        self.role.is_read_only()
    }

    /// Kiểm tra người dùng có sở hữu cờ quyền nhạy cảm (Lớp 2).
    /// `SUPER_ADMIN` và `LAB_ADMIN` mặc định có đủ quyền trong phạm vi Lab.
    pub fn has_flag(&self, flag: PermissionFlag) -> bool {
        self.role.is_lab_admin_or_super() || self.permission_flags.contains(&flag)
    }

    /// Chặn tức thời tài khoản bị Soft Lock (`is_active = false`).
    pub fn ensure_user_active(&self) -> Result<(), ApiError> {
        if self.is_active {
            Ok(())
        } else {
            Err(ApiError::account_disabled())
        }
    }

    /// Chặn truy cập phân hệ nghiệp vụ khi Lab không ở `LAB-04 (ACTIVE)`.
    pub fn ensure_lab_active(&self) -> Result<(), ApiError> {
        self.ensure_user_active()?;
        if self.lab_status.allows_business_access() {
            Ok(())
        } else {
            Err(ApiError::lab_not_active())
        }
    }

    /// Lớp chặn ghi 2 lớp: Lab phải `ACTIVE`, user phải `is_active`, và không phải `VIEWER`.
    pub fn ensure_can_write(&self) -> Result<(), ApiError> {
        self.ensure_lab_active()?;
        if self.is_viewer() {
            return Err(ApiError::forbidden());
        }
        Ok(())
    }

    /// Bắt buộc có cờ quyền nhạy cảm cụ thể (và tài khoản + Lab đang hoạt động).
    pub fn require_flag(&self, flag: PermissionFlag) -> Result<(), ApiError> {
        self.ensure_lab_active()?;
        if self.has_flag(flag) {
            Ok(())
        } else {
            Err(ApiError::forbidden())
        }
    }

    /// Mức phân quyền trang con có hiệu lực sau khi áp dụng bất biến bảo mật:
    /// - `SUPER_ADMIN` và `LAB_ADMIN` luôn bỏ qua giới hạn `page_permissions`.
    /// - `VIEWER` không bao giờ được nâng lên `Edit` (tự động hạ về `View`).
    pub fn effective_page_access(&self, page_key: &str) -> Option<PageAccessLevel> {
        if self.role.is_lab_admin_or_super() {
            return None;
        }
        match self.scoped_permissions.page_access(page_key) {
            Some(PageAccessLevel::Edit) if self.is_viewer() => Some(PageAccessLevel::View),
            other => other,
        }
    }

    /// Kiểm tra thành viên có được xem trang con (`page_key`) hay không.
    pub fn can_view_page(&self, page_key: &str) -> bool {
        self.effective_page_access(page_key) != Some(PageAccessLevel::None)
    }

    /// Kiểm tra thành viên có được thao tác ghi/sửa trên trang con (`page_key`) hay không.
    pub fn can_edit_page(&self, page_key: &str) -> bool {
        if self.is_viewer() {
            return false;
        }
        matches!(
            self.effective_page_access(page_key),
            None | Some(PageAccessLevel::Edit)
        )
    }

    /// Quyền cập nhật ngăn chương 2429-BYT (Cấp 1: `LAB_ADMIN`/`SUPER_ADMIN` hoặc được chỉ định).
    pub fn can_edit_iso2429_chapter(&self, chapter: u8) -> bool {
        if self.is_viewer() || !self.is_active || !self.lab_status.allows_business_access() {
            return false;
        }
        if !(1..=12).contains(&chapter) {
            return false;
        }
        match self.effective_page_access("iso-2429") {
            Some(PageAccessLevel::None | PageAccessLevel::View) => false,
            Some(PageAccessLevel::Edit) => true,
            None => {
                self.role.is_lab_admin_or_super()
                    || self.scoped_permissions.can_edit_iso2429_chapter(chapter)
            }
        }
    }

    /// Quyền cập nhật ngăn Tủ Hồ sơ Khẳng định HIV (1..=8).
    pub fn can_edit_hiv_drawer(&self, drawer: u8) -> bool {
        if self.is_viewer() || !self.is_active || !self.lab_status.allows_business_access() {
            return false;
        }
        if !(1..=8).contains(&drawer) {
            return false;
        }
        match self.effective_page_access("hiv-dossier") {
            Some(PageAccessLevel::None | PageAccessLevel::View) => false,
            Some(PageAccessLevel::Edit) => true,
            None => self.role.may_approve() || self.scoped_permissions.can_edit_hiv_drawer(drawer),
        }
    }

    /// Quyền mở Content Studio phân hệ Tri thức (`MOD-005`..`MOD-010`).
    pub fn can_edit_knowledge_mod(&self, module_code: &str) -> bool {
        if self.is_viewer() || !self.is_active || !self.lab_status.allows_business_access() {
            return false;
        }
        if let Some(page_key) = knowledge_mod_to_page_key(module_code) {
            match self.effective_page_access(page_key) {
                Some(PageAccessLevel::None | PageAccessLevel::View) => return false,
                Some(PageAccessLevel::Edit) => return true,
                None => {}
            }
        }
        self.role.is_lab_admin_or_super()
            || self.scoped_permissions.can_edit_knowledge_mod(module_code)
    }

    /// Quyền quản lý tài liệu/SOP (`/documents` — Cấp 1).
    pub fn can_edit_documents(&self) -> bool {
        if self.is_viewer() || !self.is_active || !self.lab_status.allows_business_access() {
            return false;
        }
        match self.effective_page_access("documents") {
            Some(PageAccessLevel::None | PageAccessLevel::View) => false,
            Some(PageAccessLevel::Edit) => true,
            None => {
                self.role.is_lab_admin_or_super() || self.scoped_permissions.can_edit_documents()
            }
        }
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
            is_active: true,
            permission_flags: Vec::new(),
            scoped_permissions: ScopedPermissions::default(),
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
    fn soft_locked_user_is_blocked_immediately() {
        let mut c = ctx(RoleCode::LabAdmin, LabStatus::Active);
        c.is_active = false;
        let err = c.ensure_lab_active().unwrap_err();
        assert_eq!(err.status, 403);
        assert_eq!(err.title, "ACCOUNT_DISABLED");
    }

    #[test]
    fn suspended_lab_blocks_everyone() {
        let e = ctx(RoleCode::LabAdmin, LabStatus::Suspended)
            .ensure_can_write()
            .unwrap_err();
        assert_eq!(e.title, "LAB_NOT_ACTIVE");
        assert!(
            ctx(RoleCode::LabAdmin, LabStatus::Pending)
                .ensure_lab_active()
                .is_err()
        );
    }

    #[test]
    fn layer2_flags_and_scoped_permissions_enforced() {
        let mut qa = ctx(RoleCode::Qa, LabStatus::Active);
        assert!(
            qa.require_flag(PermissionFlag::ViewInventoryFinancial)
                .is_err()
        );
        qa.permission_flags
            .push(PermissionFlag::ViewInventoryFinancial);
        assert!(
            qa.require_flag(PermissionFlag::ViewInventoryFinancial)
                .is_ok()
        );

        assert!(!qa.can_edit_iso2429_chapter(3));
        qa.scoped_permissions.iso2429_chapters.push(3);
        assert!(qa.can_edit_iso2429_chapter(3));
        assert!(!qa.can_edit_iso2429_chapter(4));

        // LAB_ADMIN mặc định mở toàn bộ 12 ngăn & cờ quyền trong Lab của mình
        let admin = ctx(RoleCode::LabAdmin, LabStatus::Active);
        assert!(admin.has_flag(PermissionFlag::EmergencyUnlockHardlock));
        assert!(admin.can_edit_iso2429_chapter(12));
        assert!(admin.can_edit_documents());
        assert!(admin.can_edit_knowledge_mod("MOD-007"));
    }

    #[test]
    fn super_flag() {
        assert!(ctx(RoleCode::SuperAdmin, LabStatus::Active).actor_is_super());
        assert!(!ctx(RoleCode::LabAdmin, LabStatus::Active).actor_is_super());
    }

    #[test]
    fn page_permissions_invariants_for_staff_admin_and_viewer() {
        let mut staff = ctx(RoleCode::LabStaff, LabStatus::Active);
        staff
            .scoped_permissions
            .page_permissions
            .insert("hiv-dossier".into(), PageAccessLevel::None);
        staff
            .scoped_permissions
            .page_permissions
            .insert("iqc".into(), PageAccessLevel::View);
        staff
            .scoped_permissions
            .page_permissions
            .insert("documents".into(), PageAccessLevel::Edit);
        assert!(!staff.can_view_page("hiv-dossier"));
        assert!(!staff.can_edit_hiv_drawer(1));
        assert!(staff.can_view_page("iqc"));
        assert!(!staff.can_edit_page("iqc"));
        assert!(staff.can_edit_documents());

        let mut admin = ctx(RoleCode::LabAdmin, LabStatus::Active);
        admin
            .scoped_permissions
            .page_permissions
            .insert("iqc".into(), PageAccessLevel::None);
        assert!(admin.can_view_page("iqc"));
        assert!(admin.can_edit_page("iqc"));

        let mut viewer = ctx(RoleCode::Viewer, LabStatus::Active);
        viewer
            .scoped_permissions
            .page_permissions
            .insert("iqc".into(), PageAccessLevel::Edit);
        viewer
            .scoped_permissions
            .page_permissions
            .insert("capa".into(), PageAccessLevel::None);
        assert_eq!(
            viewer.effective_page_access("iqc"),
            Some(PageAccessLevel::View)
        );
        assert!(!viewer.can_edit_page("iqc"));
        assert!(!viewer.can_view_page("capa"));
    }
}
