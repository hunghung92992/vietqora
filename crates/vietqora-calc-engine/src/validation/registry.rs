//! Kiến trúc Plugin `ProtocolRegistry` mở cho MOD-002 (Nhóm A / B / C & mở rộng #23+).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{CalcError, ENGINE_VERSION};

/// 3 nhóm chuẩn MOD-002 (Nhóm A: 8 chuẩn lõi, Nhóm B: 8 mở rộng, Nhóm C: 6 sinh phẩm/HC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProtocolGroup {
    CoreA,
    ExtendedB,
    ReagentC,
}

impl ProtocolGroup {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CoreA => "CORE_A",
            Self::ExtendedB => "EXTENDED_B",
            Self::ReagentC => "REAGENT_C",
        }
    }
}

/// Kết luận tổng quát khớp ràng buộc `CHECK` trong `M27` (`PASS` / `FAIL` / `CONDITIONAL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProtocolVerdict {
    Pass,
    Fail,
    Conditional,
}

impl ProtocolVerdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Conditional => "CONDITIONAL",
        }
    }
}

/// Siêu dữ liệu mô tả một chuẩn xác nhận trong `ProtocolRegistry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProtocolMetadata {
    pub code: &'static str,
    pub version: &'static str,
    pub group: ProtocolGroup,
    pub name_vi: &'static str,
    pub standard_ref: &'static str,
    pub description_vi: &'static str,
}

/// Hợp đồng Plugin cho mọi chuẩn XNGTSD (sẵn sàng cắm thêm Nhóm B & C ở Gói 3.4A).
pub trait ValidationProtocol: Send + Sync {
    fn metadata(&self) -> ProtocolMetadata;
    fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError>;
    /// Bộ dữ liệu ví dụ tổng hợp 100% không PII phục vụ `[Nạp dữ liệu ví dụ]`.
    fn sample_payload(&self) -> serde_json::Value;
}

/// Đóng gói đầu ra JSON chuẩn hóa chung cho mọi chuẩn trong `ProtocolRegistry`.
pub(crate) fn wrap_protocol_output(
    meta: &ProtocolMetadata,
    verdict: ProtocolVerdict,
    warnings: Vec<String>,
    metrics: serde_json::Value,
) -> serde_json::Value {
    json!({
        "protocol_code": meta.code,
        "protocol_version": meta.version,
        "engine_version": ENGINE_VERSION,
        "verdict": verdict,
        "warnings": warnings,
        "metrics": metrics,
    })
}

/// Sổ đăng ký trung tâm cho toàn bộ Plugin xác nhận phương pháp.
#[derive(Default)]
pub struct ProtocolRegistry {
    protocols: BTreeMap<String, Arc<dyn ValidationProtocol>>,
}

impl ProtocolRegistry {
    /// Khởi tạo sổ đăng ký trống.
    pub fn new() -> Self {
        Self {
            protocols: BTreeMap::new(),
        }
    }

    /// Khởi tạo kèm đủ 8 chuẩn lõi Nhóm A (`CALC-009..022`).
    pub fn with_core_a() -> Self {
        let mut reg = Self::new();
        let defaults: [Arc<dyn ValidationProtocol>; 8] = [
            Arc::new(super::ep15::Ep15Protocol),
            Arc::new(super::mu_iso20914::MuIso20914Protocol),
            Arc::new(super::ep06::Ep06Protocol),
            Arc::new(super::ep28::Ep28Protocol),
            Arc::new(super::ep17::Ep17Protocol),
            Arc::new(super::ep12::Ep12Protocol),
            Arc::new(super::ep09::Ep09Protocol),
            Arc::new(super::ep26::Ep26Protocol),
        ];
        for proto in defaults {
            let key = normalize_code(proto.metadata().code);
            reg.protocols.insert(key, proto);
        }
        reg
    }

    /// Đăng ký thêm một Plugin mới (kiểm định mã & phiên bản khớp ràng buộc DB M27).
    pub fn register(&mut self, protocol: Arc<dyn ValidationProtocol>) -> Result<(), CalcError> {
        let meta = protocol.metadata();
        let code = normalize_code(meta.code);
        let valid_ident = |s: &str| {
            s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        };
        if !(2..=32).contains(&code.len()) || !valid_ident(&code) {
            return Err(CalcError::InvalidParameter("protocol_code"));
        }
        let ver = meta.version.trim();
        if !(1..=16).contains(&ver.len()) || !valid_ident(ver) {
            return Err(CalcError::InvalidParameter("protocol_version"));
        }
        if self.protocols.contains_key(&code) {
            return Err(CalcError::DuplicateProtocol);
        }
        self.protocols.insert(code, protocol);
        Ok(())
    }

    /// Tra cứu Plugin theo `code` (chuẩn hóa khoảng trắng và chữ hoa).
    pub fn get(&self, code: &str) -> Option<&Arc<dyn ValidationProtocol>> {
        self.protocols.get(&normalize_code(code))
    }

    /// Liệt kê toàn bộ siêu dữ liệu Plugin đã đăng ký.
    pub fn list_metadata(&self) -> Vec<ProtocolMetadata> {
        self.protocols.values().map(|p| p.metadata()).collect()
    }

    /// Liệt kê siêu dữ liệu Plugin theo nhóm (`CoreA`, `ExtendedB`, `ReagentC`).
    pub fn list_by_group(&self, group: ProtocolGroup) -> Vec<ProtocolMetadata> {
        self.protocols
            .values()
            .map(|p| p.metadata())
            .filter(|m| m.group == group)
            .collect()
    }

    /// Chạy tính toán đa hình theo `code` và payload JSON.
    pub fn compute_by_code(
        &self,
        code: &str,
        input: &serde_json::Value,
    ) -> Result<serde_json::Value, CalcError> {
        let protocol = self.get(code).ok_or(CalcError::UnknownProtocol)?;
        protocol.compute(input)
    }
}

fn normalize_code(raw: &str) -> String {
    raw.trim().to_ascii_uppercase()
}
