//! Tầng bảo mật `vietqora-api`: Supabase Auth Hybrid (GoTrue + JWKS),
//! TOTP 2FA AES-256-GCM, `AuthSecurityStore` chống replay/race, Pre-auth lookup cô lập,
//! auth middleware & RBAC 2 lớp.

pub mod edge_auth;
pub mod gotrue;
pub mod jwks;
pub mod middleware;
pub(crate) mod page_access;
pub(crate) mod pre_auth;
pub mod rbac;
pub mod security_store;
pub mod totp;

pub use gotrue::{GoTrueClient, GoTrueError, GoTrueSession};
pub use jwks::{Jwk, Jwks, JwksVerifier, JwtError, VerifiedClaims};
pub use middleware::{RequestAuthMeta, auth_middleware};
pub use rbac::{
    require_documents_edit, require_flag, require_hiv_drawer_edit, require_iso2429_chapter_edit,
    require_knowledge_mod_edit, require_lab_admin, require_super_admin,
    require_validation_guide_edit, require_write,
};
pub use security_store::AuthSecurityStore;
pub use totp::{
    MfaChallengePayload, TotpCrypto, base32_decode, base32_encode, build_otpauth_uri,
    generate_secret, hash_totp_secret_enc, totp_code_at, verify_totp_code,
};
