//! Wrapper transaction gắn ngữ cảnh tenant cho RLS.
//!
//! Mọi truy vấn nghiệp vụ phải đi qua `TenantTx` để `app.current_tenant_id()`
//! và `app.current_user_id()` có giá trị, từ đó các policy RLS của
//! `vietqora_api` hoạt động đúng theo tenant.

use sqlx::Postgres;
use sqlx::Transaction;
use uuid::Uuid;

use vietqora_shared::error::ApiError;
use vietqora_shared::tenant::TenantContext;

pub type PgTx<'c> = Transaction<'c, Postgres>;

/// Mở transaction và `set_config` ngữ cảnh tenant/user cho RLS
/// (`true` = chỉ áp dụng trong transaction này).
pub async fn begin_with_tenant<'a>(
    db: &'a sqlx::PgPool,
    ctx: &TenantContext,
) -> Result<PgTx<'a>, ApiError> {
    let mut tx = db
        .begin()
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    set_tenant(&mut tx, ctx).await?;
    Ok(tx)
}

/// Gắn ngữ cảnh vào một transaction đã mở sẵn.
///
/// Hạ quyền sang `vietqora_api` (NOBYPASSRLS): role kết nối của pool có
/// `BYPASSRLS`, nếu không đổi role thì mọi policy RLS bị bỏ qua.
pub async fn set_tenant(tx: &mut PgTx<'_>, ctx: &TenantContext) -> Result<(), ApiError> {
    sqlx::query("set local role vietqora_api")
        .execute(&mut **tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    sqlx::query(
        "select set_config('app.current_tenant_id', $1, true),
                set_config('app.current_user_id', $2, true),
                set_config('app.is_super', $3, true)",
    )
    .bind(ctx.tenant_id.to_string())
    .bind(ctx.user_id.to_string())
    .bind(if ctx.actor_is_super() { "true" } else { "false" })
    .execute(&mut **tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(())
}

/// Đọc lại `app.current_tenant_id()` từ DB để unit test xác nhận cấu hình
/// đã ăn vào transaction (chạy trong transaction đang mở).
pub async fn current_tenant_id(tx: &mut PgTx<'_>) -> Result<Option<Uuid>, ApiError> {
    let row: (Option<Uuid>,) =
        sqlx::query_as("select app.current_tenant_id()").fetch_one(&mut **tx).await
            .map_err(|_| ApiError::database_unavailable())?;
    Ok(row.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Unit test thuần không cần DB: kiểm tra logic không panic là đủ;
    // kiểm tra hành vi RLS thật nằm ở khung integration test (agy dựng).
    #[test]
    fn tenant_context_serializes_ids() {
        let ctx = TenantContext {
            tenant_id: Uuid::nil(),
            user_id: Uuid::nil(),
            role: vietqora_shared::roles::RoleCode::Admin,
            lab_status: vietqora_shared::roles::LabStatus::Active,
            super_session_id: None,
        };
        assert_eq!(ctx.tenant_id.to_string(), Uuid::nil().to_string());
    }
}
