//! Vòng đời Lab (`LAB-01`..`LAB-05`) và mẫu **Type-State** cưỡng chế ở thời điểm biên dịch
//! cho vòng đời Lab và trạng thái khóa bất biến (`LOCKED SHA-256`).

use std::marker::PhantomData;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::ApiError;

/// Vòng đời Lab `LAB-01`..`LAB-05` (`public.tenants.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LabStatus {
    /// `LAB-01`: Đăng ký mới, chờ Super duyệt.
    Pending,
    /// `LAB-02`: Đã được Super duyệt, chờ kích hoạt.
    Approved,
    /// `LAB-03`: Bị từ chối.
    Rejected,
    /// `LAB-04`: Đang hoạt động bình thường.
    Active,
    /// `LAB-05`: Tạm ngưng / Hết hạn gói.
    Suspended,
}

impl LabStatus {
    /// Giá trị lưu trong cột `tenants.status` (`WEB_SPEC.md §4.2`).
    pub const fn as_db_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Approved => "APPROVED",
            Self::Rejected => "REJECTED",
            Self::Active => "ACTIVE",
            Self::Suspended => "SUSPENDED",
        }
    }

    /// Mã nghiệp vụ hiển thị (`LAB-01`..`LAB-05`).
    pub const fn lab_code(self) -> &'static str {
        match self {
            Self::Pending => "LAB-01",
            Self::Approved => "LAB-02",
            Self::Rejected => "LAB-03",
            Self::Active => "LAB-04",
            Self::Suspended => "LAB-05",
        }
    }

    /// Parse linh hoạt từ cả chuỗi DB (`ACTIVE`) lẫn mã nghiệp vụ (`LAB-04`).
    pub fn from_code(raw: &str) -> Option<Self> {
        match raw {
            "PENDING" | "LAB-01" => Some(Self::Pending),
            "APPROVED" | "LAB-02" => Some(Self::Approved),
            "REJECTED" | "LAB-03" => Some(Self::Rejected),
            "ACTIVE" | "LAB-04" => Some(Self::Active),
            "SUSPENDED" | "LAB-05" => Some(Self::Suspended),
            _ => None,
        }
    }

    /// Chỉ `LAB-04 (ACTIVE)` được truy cập phân hệ nghiệp vụ.
    pub const fn allows_business_access(self) -> bool {
        matches!(self, Self::Active)
    }

    /// Chuyển trạng thái hợp lệ theo sơ đồ `WEB_SPEC.md §2.2`.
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

// --------------------- Type-State cho Vòng đời Lab --------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingLab;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApprovedLab;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RejectedLab;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveLab;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuspendedLab;

/// Máy trạng thái vòng đời Lab được kiểm chứng ngay lúc biên dịch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabLifecycle<S> {
    pub tenant_id: Uuid,
    _state: PhantomData<S>,
}

impl LabLifecycle<PendingLab> {
    pub fn register(tenant_id: Uuid) -> Self {
        Self {
            tenant_id,
            _state: PhantomData,
        }
    }

    pub fn approve(self) -> LabLifecycle<ApprovedLab> {
        LabLifecycle {
            tenant_id: self.tenant_id,
            _state: PhantomData,
        }
    }

    pub fn reject(self) -> LabLifecycle<RejectedLab> {
        LabLifecycle {
            tenant_id: self.tenant_id,
            _state: PhantomData,
        }
    }

    pub const fn status(&self) -> LabStatus {
        LabStatus::Pending
    }
}

impl LabLifecycle<ApprovedLab> {
    pub fn activate(self) -> LabLifecycle<ActiveLab> {
        LabLifecycle {
            tenant_id: self.tenant_id,
            _state: PhantomData,
        }
    }

    pub const fn status(&self) -> LabStatus {
        LabStatus::Approved
    }
}

impl LabLifecycle<RejectedLab> {
    pub const fn status(&self) -> LabStatus {
        LabStatus::Rejected
    }
}

impl LabLifecycle<ActiveLab> {
    pub fn suspend(self) -> LabLifecycle<SuspendedLab> {
        LabLifecycle {
            tenant_id: self.tenant_id,
            _state: PhantomData,
        }
    }

    pub const fn status(&self) -> LabStatus {
        LabStatus::Active
    }
}

impl LabLifecycle<SuspendedLab> {
    pub fn reactivate(self) -> LabLifecycle<ActiveLab> {
        LabLifecycle {
            tenant_id: self.tenant_id,
            _state: PhantomData,
        }
    }

    pub const fn status(&self) -> LabStatus {
        LabStatus::Suspended
    }
}

// --------------------- Type-State cho Khóa Hồ sơ LOCKED ---------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnlockedRecord;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockedRecord;

/// Cưỡng chế tính bất biến cho hồ sơ đã chốt (`CAPA`, `Validation Dossier`, `EQA Round`, `Tủ 2429`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockableRecord<S> {
    pub record_id: Uuid,
    integrity_hash: Option<String>,
    _state: PhantomData<S>,
}

impl LockableRecord<UnlockedRecord> {
    pub fn open(record_id: Uuid) -> Self {
        Self {
            record_id,
            integrity_hash: None,
            _state: PhantomData,
        }
    }

    /// Chốt khóa hồ sơ với mã băm `SHA-256` (64 ký tự hex hợp lệ).
    pub fn lock(self, sha256_hex: impl Into<String>) -> Result<LockableRecord<LockedRecord>, ApiError> {
        let hash = sha256_hex.into();
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ApiError::validation(
                "Mã băm SHA-256 khóa hồ sơ phải gồm đúng 64 ký tự thập lục phân.",
            ));
        }
        Ok(LockableRecord {
            record_id: self.record_id,
            integrity_hash: Some(hash.to_ascii_lowercase()),
            _state: PhantomData,
        })
    }
}

impl LockableRecord<LockedRecord> {
    pub fn integrity_hash(&self) -> &str {
        self.integrity_hash.as_deref().unwrap_or_default()
    }

    /// Mở khóa ngược đòi hỏi lý do không rỗng (cờ `REOPEN_LOCKED_PERIOD` kiểm ở tầng quyền).
    pub fn reopen(self, reason: &str) -> Result<LockableRecord<UnlockedRecord>, ApiError> {
        if reason.trim().is_empty() {
            return Err(ApiError::validation(
                "Bắt buộc nhập lý do khi mở khóa ngược hồ sơ đã chốt.",
            ));
        }
        Ok(LockableRecord {
            record_id: self.record_id,
            integrity_hash: None,
            _state: PhantomData,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lab_status_transitions_and_parsing() {
        assert!(LabStatus::Pending.can_transition_to(LabStatus::Approved));
        assert!(LabStatus::Pending.can_transition_to(LabStatus::Rejected));
        assert!(!LabStatus::Pending.can_transition_to(LabStatus::Active));
        assert!(!LabStatus::Rejected.can_transition_to(LabStatus::Active));
        assert!(LabStatus::Approved.can_transition_to(LabStatus::Active));
        assert!(LabStatus::Active.can_transition_to(LabStatus::Suspended));
        assert!(LabStatus::Suspended.can_transition_to(LabStatus::Active));

        assert_eq!(LabStatus::from_code("ACTIVE"), Some(LabStatus::Active));
        assert_eq!(LabStatus::from_code("LAB-04"), Some(LabStatus::Active));
        assert_eq!(LabStatus::Active.as_db_str(), "ACTIVE");
        assert_eq!(LabStatus::Active.lab_code(), "LAB-04");
        assert!(LabStatus::Active.allows_business_access());
        assert!(!LabStatus::Suspended.allows_business_access());
    }

    #[test]
    fn typestate_lab_lifecycle_flow() {
        let id = Uuid::new_v4();
        let pending = LabLifecycle::register(id);
        assert_eq!(pending.status(), LabStatus::Pending);

        let approved = pending.approve();
        assert_eq!(approved.status(), LabStatus::Approved);

        let active = approved.activate();
        assert_eq!(active.status(), LabStatus::Active);

        let suspended = active.suspend();
        assert_eq!(suspended.status(), LabStatus::Suspended);

        let reactivated = suspended.reactivate();
        assert_eq!(reactivated.status(), LabStatus::Active);
    }

    #[test]
    fn typestate_lockable_record_enforces_hash_and_reopen_reason() {
        let id = Uuid::new_v4();
        let rec = LockableRecord::open(id);
        assert!(rec.clone().lock("invalid").is_err());

        let valid_hash = "a".repeat(64);
        let locked = rec.lock(valid_hash.clone()).unwrap();
        assert_eq!(locked.integrity_hash(), valid_hash);

        assert!(locked.clone().reopen("   ").is_err());
        let reopened = locked
            .reopen("Trưởng khoa yêu cầu bổ sung minh chứng")
            .unwrap();
        assert_eq!(reopened.record_id, id);
    }
}
