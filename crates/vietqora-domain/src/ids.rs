//! Newtype IDs định kiểu chặt tránh nhầm lẫn giữa các UUID thực thể.

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! define_id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            pub const fn from_uuid(id: Uuid) -> Self {
                Self(id)
            }

            pub const fn as_uuid(self) -> Uuid {
                self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl From<Uuid> for $name {
            fn from(value: Uuid) -> Self {
                Self(value)
            }
        }

        impl From<$name> for Uuid {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

define_id!(TenantId, "Mã định danh duy nhất của Phòng xét nghiệm (`tenants.id`).");
define_id!(UserId, "Mã định danh người dùng (`public.users.id` = `auth.users.id`).");
define_id!(EquipmentId, "Mã định danh thiết bị (`equipment.id`).");
define_id!(TestCatalogId, "Mã định danh xét nghiệm (`test_catalogs.id`).");
define_id!(QcLotId, "Mã định danh lô QC (`qc_lots.id`).");
define_id!(EvidenceFileId, "Mã định danh tệp bằng chứng (`evidence_files.id`).");
define_id!(SuperSessionId, "Mã phiên can thiệp Super Admin (`super_lab_sessions.id`).");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newtype_ids_serialize_transparently() {
        let raw = Uuid::nil();
        let tid = TenantId::from_uuid(raw);
        assert_eq!(tid.as_uuid(), raw);
        assert_eq!(
            serde_json::to_string(&tid).unwrap(),
            format!("\"{raw}\"")
        );
    }
}
