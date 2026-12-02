//! Tầng bảo mật `vietqora-api`: Supabase JWKS verifier, auth middleware & RBAC 2 lớp.

pub mod jwks;
pub mod middleware;
pub mod rbac;

pub use jwks::{Jwk, Jwks, JwksVerifier, JwtError, VerifiedClaims};
pub use middleware::auth_middleware;
pub use rbac::{
    require_documents_edit, require_flag, require_iso2429_chapter_edit, require_knowledge_mod_edit,
    require_super_admin, require_write,
};
