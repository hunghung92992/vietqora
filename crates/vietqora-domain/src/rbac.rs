//! Mô hình tài khoản 3 tầng (`ACC-001`–`003`), 6 vai trò RBAC,
//! 7 cờ quyền nhạy cảm (`PermissionFlag`) và phân quyền theo phạm vi (`ScopedPermissions`)
//! chuẩn `WEB_SPEC.md v3.0-RS §1.4`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 3 mức phân quyền chi tiết cho từng trang con (`public.users.scoped_permissions.page_permissions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PageAccessLevel {
    /// Ẩn khỏi thanh điều hướng và chặn `403` mọi yêu cầu API của trang.
    None,
    /// Chỉ cho phép xem dữ liệu (`GET`/`HEAD`), chặn `403` mọi thao tác ghi/sửa/xóa.
    View,
    /// Cho phép xem và thao tác ghi/sửa trong phạm vi vai trò (không áp dụng cho `VIEWER`).
    Edit,
}

/// Danh mục 20 mã trang con chuẩn mà Quản trị Lab có thể phân quyền chi tiết.
pub const ALLOWED_PAGE_KEYS: [&str; 20] = [
    "dashboard",
    "catalogs",
    "iqc",
    "eqa",
    "validation",
    "capa",
    "iso-2429",
    "hiv-dossier",
    "documents",
    "equipment-inventory",
    "lis-bridge",
    "calendar",
    "reports",
    "audit-logs",
    "slides",
    "test-library",
    "3d-simulation",
    "regulations",
    "news",
    "articles",
];

pub fn is_valid_page_key(key: &str) -> bool {
    ALLOWED_PAGE_KEYS.contains(&key)
}

pub fn knowledge_mod_to_page_key(module_code: &str) -> Option<&'static str> {
    match module_code {
        "MOD-005" => Some("slides"),
        "MOD-006" => Some("test-library"),
        "MOD-007" => Some("3d-simulation"),
        "MOD-008" => Some("regulations"),
        "MOD-009" => Some("news"),
        "MOD-010" => Some("articles"),
        _ => None,
    }
}

/// Loại tài khoản `ACC-001`..`ACC-003`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccountTier {
    #[serde(rename = "ACC-001")]
    Super,
    #[serde(rename = "ACC-002")]
    LabAdmin,
    #[serde(rename = "ACC-003")]
    LabMember,
}

/// 6 vai trò RBAC chuẩn `WEB_SPEC.md v3.0-RS §1.4.1` (`public.users.role`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RoleCode {
    SuperAdmin,
    LabAdmin,
    TruongKhoa,
    Qa,
    LabStaff,
    Viewer,
}

impl RoleCode {
    pub const ALL: [RoleCode; 6] = [
        Self::SuperAdmin,
        Self::LabAdmin,
        Self::TruongKhoa,
        Self::Qa,
        Self::LabStaff,
        Self::Viewer,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SuperAdmin => "SUPER_ADMIN",
            Self::LabAdmin => "LAB_ADMIN",
            Self::TruongKhoa => "TRUONG_KHOA",
            Self::Qa => "QA",
            Self::LabStaff => "LAB_STAFF",
            Self::Viewer => "VIEWER",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.as_str() == code)
    }

    /// Loại tài khoản suy ra từ vai trò (`ACC-001` / `ACC-002` / `ACC-003`).
    pub const fn account_tier(self) -> AccountTier {
        match self {
            Self::SuperAdmin => AccountTier::Super,
            Self::LabAdmin => AccountTier::LabAdmin,
            Self::TruongKhoa | Self::Qa | Self::LabStaff | Self::Viewer => AccountTier::LabMember,
        }
    }

    /// `VIEWER` bị khóa chỉ đọc tuyệt đối 2 lớp (UI + API 403 + RLS).
    pub const fn is_read_only(self) -> bool {
        matches!(self, Self::Viewer)
    }

    /// Vai trò có thẩm quyền phê duyệt cấp cơ sở (vẫn kết hợp với cờ quyền nhạy cảm).
    pub const fn may_approve(self) -> bool {
        matches!(
            self,
            Self::SuperAdmin | Self::LabAdmin | Self::TruongKhoa | Self::Qa
        )
    }

    /// Vai trò có toàn quyền quản trị trong Lab (`LAB_ADMIN` hoặc `SUPER_ADMIN`).
    pub const fn is_lab_admin_or_super(self) -> bool {
        matches!(self, Self::SuperAdmin | Self::LabAdmin)
    }
}

/// Lớp 2 — 7 cờ quyền nhạy cảm (`public.users.permission_flags TEXT[]`, `WEB_SPEC.md §1.4.2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PermissionFlag {
    /// Xem đơn giá/thành tiền kho, chi phí hủy hết hạn & chi phí bảo trì.
    ViewInventoryFinancial,
    /// Mở khóa khẩn cấp máy đang `Hard-Lock` (bắt buộc nhập lý do & ghi vết đỏ).
    EmergencyUnlockHardlock,
    /// Mở khóa ngược sổ IQC tháng / đợt EQA / phiếu SKPH đã đóng.
    ReopenLockedPeriod,
    /// Ký duyệt `Chốt hồ sơ` XNGTSD (`MOD-002`) và tự động mở khóa Lô Kho FEFO.
    ApproveValidationDossier,
    /// Cấu hình cổng COM/TCP/FILE, Driver Profile và chạy Sandbox tại `/lis-bridge`.
    ManageLisBridgeSandbox,
    /// Xuất dữ liệu thô (`CSV/JSON`) hàng loạt từ `MOD-016`.
    ExportRawBiData,
    /// Tra cứu và xuất Biên bản Kiểm toán từ `MOD-018`.
    ViewExportAuditLogs,
}

impl PermissionFlag {
    pub const ALL: [PermissionFlag; 7] = [
        Self::ViewInventoryFinancial,
        Self::EmergencyUnlockHardlock,
        Self::ReopenLockedPeriod,
        Self::ApproveValidationDossier,
        Self::ManageLisBridgeSandbox,
        Self::ExportRawBiData,
        Self::ViewExportAuditLogs,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ViewInventoryFinancial => "VIEW_INVENTORY_FINANCIAL",
            Self::EmergencyUnlockHardlock => "EMERGENCY_UNLOCK_HARDLOCK",
            Self::ReopenLockedPeriod => "REOPEN_LOCKED_PERIOD",
            Self::ApproveValidationDossier => "APPROVE_VALIDATION_DOSSIER",
            Self::ManageLisBridgeSandbox => "MANAGE_LIS_BRIDGE_SANDBOX",
            Self::ExportRawBiData => "EXPORT_RAW_BI_DATA",
            Self::ViewExportAuditLogs => "VIEW_EXPORT_AUDIT_LOGS",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.as_str() == code)
    }
}

/// Phân quyền chi tiết theo phạm vi (`public.users.scoped_permissions JSONB`).
///
/// Ví dụ JSON chuẩn `WEB_SPEC.md §4.2`:
/// `{"iso2429_chapters": [1, 2, 12], "knowledge_mods": ["MOD-005"], "documents_editor": true}`
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopedPermissions {
    /// Các ngăn chương 2429-BYT (1..=12) mà thành viên được phép cập nhật (Cấp 1).
    #[serde(default)]
    pub iso2429_chapters: Vec<u8>,
    /// Các ngăn Tủ Hồ sơ Khẳng định HIV (1..=8) mà thành viên được phép cập nhật (Cấp 1).
    #[serde(default)]
    pub hiv_drawers: Vec<u8>,
    /// Các phân hệ Tri thức (`MOD-005`..`MOD-010`) mà thành viên được mở Content Studio.
    #[serde(default)]
    pub knowledge_mods: Vec<String>,
    /// Quyền quản lý/soạn thảo SOP & Biểu mẫu tại `/documents` (Cấp 1).
    #[serde(default)]
    pub documents_editor: bool,
    /// Scoped right to edit protocol validation guides.
    #[serde(default)]
    pub validation_guide_editor: bool,
    /// Ma trận phân quyền chi tiết theo từng trang con (`page_key -> NONE | VIEW | EDIT`).
    /// Trang không có trong bản đồ này giữ nguyên quyền mặc định theo vai trò.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub page_permissions: BTreeMap<String, PageAccessLevel>,
}

impl ScopedPermissions {
    /// Mức quyền ghi đè cho một trang con (nếu Quản trị Lab đã cấu hình).
    pub fn page_access(&self, page_key: &str) -> Option<PageAccessLevel> {
        self.page_permissions.get(page_key).copied()
    }
    /// Kiểm tra thành viên có được chỉ định chỉnh sửa ngăn chương 2429 (1..=12).
    pub fn can_edit_iso2429_chapter(&self, chapter: u8) -> bool {
        (1..=12).contains(&chapter) && self.iso2429_chapters.contains(&chapter)
    }

    /// Kiểm tra thành viên có được chỉ định chỉnh sửa ngăn Tủ hồ sơ HIV (1..=8).
    pub fn can_edit_hiv_drawer(&self, drawer: u8) -> bool {
        (1..=8).contains(&drawer) && self.hiv_drawers.contains(&drawer)
    }

    /// Kiểm tra thành viên có được chỉ định mở Content Studio cho phân hệ tri thức (`MOD-005`..`MOD-010`).
    pub fn can_edit_knowledge_mod(&self, module_code: &str) -> bool {
        self.knowledge_mods.iter().any(|m| m == module_code)
    }

    /// Kiểm tra thành viên có được chỉ định quản lý tài liệu/SOP (`/documents`).
    pub const fn can_edit_documents(&self) -> bool {
        self.documents_editor
    }

    pub const fn can_edit_validation_guides(&self) -> bool {
        self.validation_guide_editor
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_roles_roundtrip_and_tiers() {
        assert_eq!(RoleCode::ALL.len(), 6);
        for role in RoleCode::ALL {
            assert_eq!(RoleCode::from_code(role.as_str()), Some(role));
            let json = serde_json::to_string(&role).unwrap();
            assert_eq!(json, format!("\"{}\"", role.as_str()));
        }
        assert_eq!(RoleCode::SuperAdmin.account_tier(), AccountTier::Super);
        assert_eq!(RoleCode::LabAdmin.account_tier(), AccountTier::LabAdmin);
        assert_eq!(RoleCode::TruongKhoa.account_tier(), AccountTier::LabMember);
        assert_eq!(RoleCode::Qa.account_tier(), AccountTier::LabMember);
        assert_eq!(RoleCode::LabStaff.account_tier(), AccountTier::LabMember);
        assert_eq!(RoleCode::Viewer.account_tier(), AccountTier::LabMember);
        assert!(RoleCode::Viewer.is_read_only());
        assert!(!RoleCode::LabStaff.may_approve());
    }

    #[test]
    fn seven_permission_flags_roundtrip() {
        assert_eq!(PermissionFlag::ALL.len(), 7);
        for flag in PermissionFlag::ALL {
            assert_eq!(PermissionFlag::from_code(flag.as_str()), Some(flag));
            let json = serde_json::to_string(&flag).unwrap();
            assert_eq!(json, format!("\"{}\"", flag.as_str()));
        }
    }

    #[test]
    fn scoped_permissions_checks_bounds_and_modules() {
        let perms: ScopedPermissions = serde_json::from_str(
            r#"{"iso2429_chapters":[1,12],"knowledge_mods":["MOD-005"],"documents_editor":true}"#,
        )
        .unwrap();
        assert!(perms.can_edit_iso2429_chapter(1));
        assert!(perms.can_edit_iso2429_chapter(12));
        assert!(!perms.can_edit_iso2429_chapter(0));
        assert!(!perms.can_edit_iso2429_chapter(13));
        assert!(!perms.can_edit_iso2429_chapter(5));
        assert!(perms.can_edit_knowledge_mod("MOD-005"));
        assert!(!perms.can_edit_knowledge_mod("MOD-007"));
        assert!(perms.can_edit_documents());
    }

    #[test]
    fn scoped_validation_guide_editor_defaults_to_false() {
        let perms: ScopedPermissions = serde_json::from_str(r#"{}"#).unwrap();
        assert!(!perms.can_edit_validation_guides());
        assert!(!perms.can_edit_hiv_drawer(1));
        let perms: ScopedPermissions =
            serde_json::from_str(r#"{"validation_guide_editor":true,"hiv_drawers":[1,4,8]}"#)
                .unwrap();
        assert!(perms.can_edit_validation_guides());
        assert!(perms.can_edit_hiv_drawer(1));
        assert!(perms.can_edit_hiv_drawer(4));
        assert!(perms.can_edit_hiv_drawer(8));
        assert!(!perms.can_edit_hiv_drawer(0));
        assert!(!perms.can_edit_hiv_drawer(9));
        assert!(!perms.can_edit_hiv_drawer(2));
    }

    #[test]
    fn page_permissions_roundtrip_and_knowledge_map() {
        assert_eq!(ALLOWED_PAGE_KEYS.len(), 20);
        assert!(is_valid_page_key("hiv-dossier"));
        assert!(!is_valid_page_key("system-admin"));
        assert_eq!(knowledge_mod_to_page_key("MOD-005"), Some("slides"));
        assert_eq!(knowledge_mod_to_page_key("MOD-010"), Some("articles"));
        assert_eq!(knowledge_mod_to_page_key("MOD-001"), None);

        let perms: ScopedPermissions = serde_json::from_str(
            r#"{"page_permissions":{"iqc":"VIEW","hiv-dossier":"NONE","capa":"EDIT"}}"#,
        )
        .unwrap();
        assert_eq!(perms.page_access("iqc"), Some(PageAccessLevel::View));
        assert_eq!(
            perms.page_access("hiv-dossier"),
            Some(PageAccessLevel::None)
        );
        assert_eq!(perms.page_access("capa"), Some(PageAccessLevel::Edit));
        assert_eq!(perms.page_access("eqa"), None);
    }
}
