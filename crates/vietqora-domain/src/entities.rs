//! Thực thể dữ liệu miền chuẩn hóa (`WEB_SPEC.md v3.0-RS §4.1`).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Cấu hình kết nối thiết bị LIS (4 chế độ: TCP/IP, RS-232 COM, File, None).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConnectionType {
    TcpIp {
        ip: String,
        port: u16,
    },
    Serial {
        port_name: String,
        baud_rate: u32,
        data_bits: u8,
        parity: String,
    },
    File {
        path: String,
    },
    None,
}

/// Trạng thái thiết bị (`device_status`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeviceStatus {
    Active,
    Maintenance,
    Broken,
    Retired,
}

/// Thực thể Thiết bị & Dụng cụ (`equipment`).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub code: String,
    pub name: String,
    pub department: String,
    pub model: String,
    pub protocol: String,
    pub connection_config: ConnectionType,
    pub maintenance_interval_days: u32,
    pub last_maintenance_date: Option<NaiveDate>,
    pub status: DeviceStatus,
    pub is_deleted: bool,
    pub version: i64,
}

/// Loại giao dịch thẻ kho FEFO bất biến (`inv_tx_type`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InventoryTransactionType {
    Import,
    Export,
    OpenVial,
    Discard,
    Adjust,
}

/// Thực thể Lô QC (`qc_lots`).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct QcLot {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub lot_number: String,
    pub name: String,
    pub department: String,
    pub level: String,
    pub closed_expiry_date: NaiveDate,
    pub open_date: Option<NaiveDate>,
    pub open_expiry_date: Option<NaiveDate>,
    pub is_active: bool,
    pub is_deleted: bool,
    pub version: i64,
}

/// Trạng thái tải tệp bằng chứng 2 bước (`evidence_files.status`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvidenceFileStatus {
    PendingUpload,
    Committed,
}

/// Đầu vào chuẩn để ghi một bản ghi vào `audit_logs` (`MOD-018` Hash Chain).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct AuditRecordInput {
    pub module_code: String,
    pub action: String,
    pub is_high_risk: bool,
    pub before_json: Option<serde_json::Value>,
    pub after_json: Option<serde_json::Value>,
    pub reason: Option<String>,
    pub ip_addr: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_type_serializes_as_tagged_screaming_snake() {
        let tcp = ConnectionType::TcpIp {
            ip: "192.168.1.50".to_owned(),
            port: 5000,
        };
        let v = serde_json::to_value(&tcp).unwrap();
        assert_eq!(v["type"], "TCP_IP");
        assert_eq!(v["port"], 5000);
    }
}
