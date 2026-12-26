//! Nhóm route của `vietqora-api`.
//! - `/health` ở gốc (công khai).
//! - `/api/v1/auth/{login,2fa/verify,register-lab,lab-status}` (công khai — `Trang 00`).
//! - `/api/v1/*` bảo vệ bởi `auth_middleware` (`WEB_SPEC.md v3.0-RS §4.3`).

pub mod api_v1;
pub mod assistant;
pub mod auth;
pub mod dashboard;
pub mod documents;
pub mod eqa;
pub mod files;
pub mod health;
pub mod hiv_dossier;
pub mod iqc;
pub mod iso2429;
pub mod knowledge;
pub mod lis_bridge;
pub mod mod003_catalogs;
pub mod mod003_lis_maps;
pub mod mod011_capa;
pub mod mod014_equipment;
pub mod mod014_inventory;
pub mod mod015;
pub mod mod017_admin;
pub mod mod018_audit;
pub mod reports;
pub mod site_settings;
pub mod super_labs;
pub mod validation;
