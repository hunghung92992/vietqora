//! CALC-030..034 — Business intelligence calculations for MOD-016.
#![forbid(unsafe_code)]

mod benchmark;
mod correlation;
mod executive;
mod pareto;
mod reliability;
mod types;

pub use benchmark::{MultiLabBenchmarkResult, RankedLabBenchmark, rank_multi_lab_benchmark};
pub use correlation::{CorrelationResult, CorrelationStrength, pearson_correlation};
pub use executive::{
    CapaExecutive, EqaExecutive, EquipmentExecutive, ExecutiveQiRawInput, ExecutiveQis,
    InventoryExecutive, IqcExecutive, compute_executive_qis,
};
pub use pareto::{CapaCause5M, CapaParetoRow, compute_capa_pareto_5m};
pub use reliability::{EquipmentReliability, compute_equipment_reliability};
pub use types::EqaRoundInput;
pub use types::LabBenchmarkInput;
