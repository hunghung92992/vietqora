//! Mô hình tài khoản 3 tầng, vai trò RBAC và vòng đời Lab (`WEB_SPEC §2`, D-10).

use serde::{Deserialize, Serialize};

/// Vai trò RBAC — khớp CHECK `iam_users.role_code` (6 giá trị, có `LAB_STAFF`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RoleCode {
    Superadmin,
    Admin,
    TruongKhoa,
    Qa,
    LabStaff,
    Viewer,
}

impl RoleCode {
    pub const ALL: [RoleCode; 6] = [
        Self::Superadmin,
        Self::Admin,
        Self::TruongKhoa,
        Self::Qa,
        Self::LabStaff,
        Self::Viewer,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Superadmin => "SUPERADMIN",
            Self::Admin => "ADMIN",
            Self::TruongKhoa => "TRUONG_KHOA",
            Self::Qa => "QA",
            Self::LabStaff => "LAB_STAFF",
            Self::Viewer => "VIEWER",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.as_str() == code)
    }

    /// Loại tài khoản suy ra từ vai trò.
    pub const fn account_tier(self) -> AccountTier {
        match self {
            Self::Superadmin => AccountTier::Super,
            Self::Admin => AccountTier::LabAdmin,
            _ => AccountTier::LabMember,
        }
    }

    /// `VIEWER` bị khóa chỉ đọc tuyệt đối (`WEB_SPEC §2.4`).
    pub const fn is_read_only(self) -> bool {
        matches!(self, Self::Viewer)
    }

    /// Được chốt hồ sơ MV / khóa CAPA theo ma trận `WEB_SPEC §3.1`
    /// (quyền chi tiết vẫn phải kiểm tra thêm ở `iam_member_permissions`).
    pub const fn may_approve(self) -> bool {
        matches!(
            self,
            Self::Superadmin | Self::Admin | Self::TruongKhoa | Self::Qa
        )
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

/// Vòng đời Lab `LAB-01`..`LAB-05` (`saas_tenants.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LabStatus {
    #[serde(rename = "LAB-01")]
    Pending,
    #[serde(rename = "LAB-02")]
    Approved,
    #[serde(rename = "LAB-03")]
    Rejected,
    #[serde(rename = "LAB-04")]
    Active,
    #[serde(rename = "LAB-05")]
    Suspended,
}

impl LabStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "LAB-01",
            Self::Approved => "LAB-02",
            Self::Rejected => "LAB-03",
            Self::Active => "LAB-04",
            Self::Suspended => "LAB-05",
        }
    }

    /// Chỉ `LAB-04` được truy cập phân hệ nghiệp vụ.
    pub const fn allows_business_access(self) -> bool {
        matches!(self, Self::Active)
    }

    /// Chuyển trạng thái hợp lệ theo sơ đồ `WEB_SPEC §2.3`.
    pub const fn can_transition_to(self, next: LabStatus) -> bool {
        matches!(
            (self, next),
            (Self::Pending, Self::Approved)
                | (Self::Pending, Self::Rejected)
                | (Self::Approved, Self::Active)
                | (Self::Active, Self::Suspended)
                | (Self::Suspended, Self::Active)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lab_staff_exists_and_roundtrips() {
        assert_eq!(RoleCode::from_code("LAB_STAFF"), Some(RoleCode::LabStaff));
        assert_eq!(
            serde_json::to_string(&RoleCode::LabStaff).unwrap(),
            "\"LAB_STAFF\""
        );
        assert_eq!(
            serde_json::to_string(&RoleCode::TruongKhoa).unwrap(),
            "\"TRUONG_KHOA\""
        );
        assert_eq!(RoleCode::ALL.len(), 6);
    }

    #[test]
    fn tiers() {
        assert_eq!(RoleCode::Superadmin.account_tier(), AccountTier::Super);
        assert_eq!(RoleCode::Admin.account_tier(), AccountTier::LabAdmin);
        assert_eq!(RoleCode::LabStaff.account_tier(), AccountTier::LabMember);
        assert!(RoleCode::Viewer.is_read_only());
        assert!(!RoleCode::LabStaff.may_approve());
    }

    #[test]
    fn lab_lifecycle() {
        assert!(LabStatus::Pending.can_transition_to(LabStatus::Approved));
        assert!(!LabStatus::Rejected.can_transition_to(LabStatus::Active));
        assert!(!LabStatus::Pending.can_transition_to(LabStatus::Active));
        assert!(LabStatus::Suspended.can_transition_to(LabStatus::Active));
        assert!(LabStatus::Active.allows_business_access());
        assert!(!LabStatus::Suspended.allows_business_access());
        assert_eq!(
            serde_json::to_string(&LabStatus::Active).unwrap(),
            "\"LAB-04\""
        );
    }
}
