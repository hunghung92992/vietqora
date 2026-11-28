//! Nguồn cảnh báo (6 nguồn — D-06) và nguồn sự cố CAPA (5 nguồn).

use serde::{Deserialize, Serialize};

/// `system_alerts.source_type` — Trung tâm Cảnh báo 6 nguồn (`MOD-015`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AlertSource {
    /// Westgard / Hard-Lock.
    Westgard,
    /// Hạn dùng lô QC & lô hóa chất.
    LotExpiry,
    /// Tồn kho thấp hơn `min_stock_qty`.
    LowStock,
    /// Bảo trì / hiệu chuẩn thiết bị.
    EquipmentMaintenance,
    /// Hạn nộp ngoại kiểm.
    EqaDue,
    /// CAPA / 2429 quá hạn.
    #[serde(rename = "CAPA_2429_OVERDUE")]
    Capa2429Overdue,
}

impl AlertSource {
    pub const ALL: [AlertSource; 6] = [
        Self::Westgard,
        Self::LotExpiry,
        Self::LowStock,
        Self::EquipmentMaintenance,
        Self::EqaDue,
        Self::Capa2429Overdue,
    ];
}

/// `capa_incidents.source_type` — 5 nguồn (thêm `EQUIPMENT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CapaSource {
    Iqc,
    Eqa,
    #[serde(rename = "AUDIT_2429")]
    Audit2429,
    Equipment,
    Manual,
}

impl CapaSource {
    pub const ALL: [CapaSource; 5] = [
        Self::Iqc,
        Self::Eqa,
        Self::Audit2429,
        Self::Equipment,
        Self::Manual,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_alert_sources_five_capa_sources() {
        assert_eq!(AlertSource::ALL.len(), 6);
        assert_eq!(CapaSource::ALL.len(), 5);
        assert_eq!(
            serde_json::to_string(&CapaSource::Audit2429).unwrap(),
            "\"AUDIT_2429\""
        );
        assert_eq!(
            serde_json::to_string(&AlertSource::Capa2429Overdue).unwrap(),
            "\"CAPA_2429_OVERDUE\""
        );
    }
}
