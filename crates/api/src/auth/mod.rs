//! Tầng bảo mật: JWKS verifier, auth middleware, TenantTx (RLS), RBAC guard.

pub mod jwks;
pub mod middleware;
pub mod rbac;
pub mod tenant_tx;

pub use jwks::{Jwk, Jwks, JwksVerifier, JwtError, VerifiedClaims};
pub use middleware::auth_middleware;
pub use rbac::{check_may_approve, check_module_permission};
pub use tenant_tx::{PgTx, begin_with_tenant, current_tenant_id, set_tenant};
