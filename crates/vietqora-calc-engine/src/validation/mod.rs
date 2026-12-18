//! MOD-002 — Kiến trúc Plugin `ProtocolRegistry` & 8 Chuẩn Lõi Nhóm A (`CALC-009..022`).
//!
//! Thuần Rust (`#![forbid(unsafe_code)]`, `IEEE 754 f64`, 0 I/O, sẵn sàng `wasm32`).

pub mod ep06;
pub mod ep09;
pub mod ep12;
pub mod ep15;
pub mod ep17;
pub mod ep26;
pub mod ep28;
pub mod group_b;
pub mod group_c;
pub mod mu_iso20914;
pub mod registry;
pub mod stats;

pub use registry::{
    ProtocolGroup, ProtocolMetadata, ProtocolRegistry, ProtocolVerdict, ValidationProtocol,
};
