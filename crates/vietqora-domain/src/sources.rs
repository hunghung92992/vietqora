//! 6 nguồn cảnh báo (`MOD-015`) và 7 nguồn tiếp nhận SKPH/CAPA (`MOD-012`)
//! chuẩn `WEB_SPEC.md v3.0-RS §3.7 & §3.11`.

use serde::{Deserialize, Serialize};

/// 6 nguồn cảnh báo tự động (`alerts.source_module`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AlertSource {
    /// Thiết bị & Hiệu chuẩn.
    EquipmentCalibration,
    /// Kho FEFO & Lô QC.
    InventoryFefo,
    /// Nội kiểm IQC (Westgard / Hard-Lock).
    IqcHardLock,
    /// Cầu nối LIS (mất kết nối > 5 phút).
    LisBridge,
    /// Ngoại kiểm EQA.
    Eqa,
    /// SKPH/CAPA & XNGTSD.
    CapaValidation,
}

impl AlertSource {
    pub const ALL: [AlertSource; 6] = [
        Self::EquipmentCalibration,
        Self::InventoryFefo,
        Self::IqcHardLock,
        Self::LisBridge,
        Self::Eqa,
        Self::CapaValidation,
    ];
}

/// 7 nguồn tiếp nhận SKPH/CAPA (`capa_tickets.source_type`, `WEB_SPEC.md §3.7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CapaSource {
    Iqc,
    Eqa,
    Equipment,
    InventoryFefo,
    AnalyticalPhase,
    #[serde(rename = "CLINICAL_FEEDBACK_2429")]
    ClinicalFeedback2429,
    BiosafetyOther,
}

impl CapaSource {
    pub const ALL: [CapaSource; 7] = [
        Self::Iqc,
        Self::Eqa,
        Self::Equipment,
        Self::InventoryFefo,
        Self::AnalyticalPhase,
        Self::ClinicalFeedback2429,
        Self::BiosafetyOther,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_alert_sources_seven_capa_sources() {
        assert_eq!(AlertSource::ALL.len(), 6);
        assert_eq!(CapaSource::ALL.len(), 7);
        assert_eq!(
            serde_json::to_string(&CapaSource::ClinicalFeedback2429).unwrap(),
            "\"CLINICAL_FEEDBACK_2429\""
        );
    }
}
