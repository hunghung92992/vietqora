//! Bearer authentication for registered LIS Edge agents.

use axum::extract::FromRequestParts;
use axum::http::{header, request::Parts};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{
    AgentStatus, ApiError, LabStatus, LisEdgeAgent, RoleCode, ScopedPermissions, TenantContext,
};

use crate::state::AppState;

#[derive(Debug, Clone)]
pub struct EdgeAuth(pub TenantContext, pub LisEdgeAgent);

#[derive(Debug, sqlx::FromRow)]
struct EdgeTokenCandidate {
    agent_id: Uuid,
    tenant_id: Uuid,
    token_hash: String,
    status: String,
}

/// Verify an Edge bearer token without trusting a tenant supplied by the client.
///
/// The first lookup is performed by the narrowly-scoped `SECURITY DEFINER` helper
/// created in M21.  Once the token hash is verified, all subsequent reads/writes
/// use a normal `TenantTx` whose RLS tenant is taken from the database row.
pub async fn verify_edge_token(
    state: &AppState,
    auth_header: &str,
) -> Result<(TenantContext, LisEdgeAgent), ApiError> {
    let token = auth_header
        .strip_prefix("Bearer ")
        .or_else(|| auth_header.strip_prefix("bearer "))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(ApiError::unauthorized)?;
    let prefix = edge_token_prefix(token).ok_or_else(ApiError::unauthorized)?;
    let candidates: Vec<EdgeTokenCandidate> = sqlx::query_as(
        "SELECT agent_id, tenant_id, token_hash, status\n         FROM app.lookup_lis_edge_agents_by_token_prefix($1)",
    )
    .bind(prefix)
    .fetch_all(&state.db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let digest = hex::encode(Sha256::digest(token.as_bytes()));
    let candidate = candidates.into_iter().find(|candidate| {
        digest
            .as_bytes()
            .ct_eq(candidate.token_hash.as_bytes())
            .unwrap_u8()
            == 1
    });
    let candidate = candidate.ok_or_else(ApiError::unauthorized)?;
    if candidate.status != "ACTIVE" {
        return Err(ApiError::unauthorized());
    }

    let ctx = TenantContext {
        tenant_id: candidate.tenant_id,
        user_id: Uuid::nil(),
        role: RoleCode::LabStaff,
        lab_status: LabStatus::Active,
        is_active: true,
        permission_flags: Vec::new(),
        scoped_permissions: ScopedPermissions::default(),
        super_session_id: None,
    };

    // Re-read through NOBYPASSRLS. This prevents a SECURITY DEFINER result from
    // becoming an authorization decision if the row was changed concurrently.
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let agent = vietqora_db::repo::lis_bridge::get_edge_agent(&mut tx, candidate.agent_id)
        .await?
        .filter(|agent| agent.status == AgentStatus::Active)
        .ok_or_else(ApiError::unauthorized)?;
    tx.commit().await?;
    Ok((ctx, agent))
}

fn edge_token_prefix(token: &str) -> Option<&str> {
    if token.len() < 8 || !token.is_ascii() {
        return None;
    }
    token.get(..8)
}

impl FromRequestParts<AppState> for EdgeAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(ApiError::unauthorized)?;
        let (ctx, agent) = verify_edge_token(state, auth_header).await?;
        Ok(Self(ctx, agent))
    }
}

#[cfg(test)]
mod tests {
    use super::edge_token_prefix;

    #[test]
    fn token_prefix_is_exactly_eight_bytes() {
        let token = "ABCDEFGH-rest";
        assert_eq!(edge_token_prefix(token), Some("ABCDEFGH"));
    }

    #[test]
    fn non_ascii_token_is_rejected_without_panicking() {
        assert_eq!(edge_token_prefix("ééééé"), None);
        assert_eq!(edge_token_prefix("ABCDEFGé"), None);
    }
}
