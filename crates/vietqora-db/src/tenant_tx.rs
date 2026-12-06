//! Wrapper transaction [`TenantTx`] gắn ngữ cảnh tenant cho PostgreSQL RLS.
//!
//! Mọi truy vấn nghiệp vụ **bắt buộc** đi qua [`TenantTx`] để:
//! 1. Hạ quyền từ role kết nối pool (`BYPASSRLS`) xuống `SET LOCAL ROLE vietqora_api` (`NOBYPASSRLS`).
//! 2. Gắn `app.current_tenant_id`, `app.current_user_id`, `app.is_super`, `app.is_viewer`,
//!    và `app.permission_flags` ở phạm vi transaction (`is_local = true`).

use std::ops::{Deref, DerefMut};

use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use vietqora_domain::{ApiError, TenantContext};

pub type PgTx<'c> = Transaction<'c, Postgres>;

/// Guard transaction đã hạ quyền sang `vietqora_api` và gắn ngữ cảnh RLS cho 1 Lab.
pub struct TenantTx<'c> {
    tx: PgTx<'c>,
    ctx: TenantContext,
}

impl<'c> TenantTx<'c> {
    /// Mở transaction mới, hạ quyền `vietqora_api` và thiết lập toàn bộ biến RLS.
    pub async fn begin(db: &'c PgPool, ctx: &TenantContext) -> Result<Self, ApiError> {
        let tx = begin_with_tenant(db, ctx).await?;
        Ok(Self {
            tx,
            ctx: ctx.clone(),
        })
    }

    /// Mở transaction `REPEATABLE READ READ ONLY` gắn ngữ cảnh RLS (dùng cho `verify-chain` nhiều lô
    /// để bảo đảm toàn bộ các lô đọc chung một ảnh chụp MVCC nhất quán).
    pub async fn begin_repeatable_read(
        db: &'c PgPool,
        ctx: &TenantContext,
    ) -> Result<Self, ApiError> {
        let mut tx = db
            .begin()
            .await
            .map_err(|_| ApiError::database_unavailable())?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(|_| ApiError::database_unavailable())?;
        set_tenant(&mut tx, ctx).await?;
        Ok(Self {
            tx,
            ctx: ctx.clone(),
        })
    }

    /// Ngữ cảnh tenant của transaction hiện tại.
    pub fn context(&self) -> &TenantContext {
        &self.ctx
    }

    pub fn tenant_id(&self) -> Uuid {
        self.ctx.tenant_id
    }

    pub fn user_id(&self) -> Uuid {
        self.ctx.user_id
    }

    pub fn tx_mut(&mut self) -> &mut PgTx<'c> {
        &mut self.tx
    }

    pub async fn commit(self) -> Result<(), ApiError> {
        self.tx
            .commit()
            .await
            .map_err(|_| ApiError::database_unavailable())
    }

    pub async fn rollback(self) -> Result<(), ApiError> {
        self.tx
            .rollback()
            .await
            .map_err(|_| ApiError::database_unavailable())
    }
}

impl<'c> Deref for TenantTx<'c> {
    type Target = PgTx<'c>;

    fn deref(&self) -> &Self::Target {
        &self.tx
    }
}

impl<'c> DerefMut for TenantTx<'c> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.tx
    }
}

/// Mở transaction và `set_config` ngữ cảnh tenant/user cho RLS (`is_local = true`).
pub async fn begin_with_tenant<'a>(
    db: &'a PgPool,
    ctx: &TenantContext,
) -> Result<PgTx<'a>, ApiError> {
    let mut tx = db
        .begin()
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    set_tenant(&mut tx, ctx).await?;
    Ok(tx)
}

/// Gắn ngữ cảnh RLS vào một transaction đã mở sẵn.
///
/// Hạ quyền sang `vietqora_api` (`NOBYPASSRLS`): role kết nối của pool Supabase có
/// `BYPASSRLS`, nếu không đổi role thì mọi policy RLS bị bỏ qua.
pub async fn set_tenant(tx: &mut PgTx<'_>, ctx: &TenantContext) -> Result<(), ApiError> {
    sqlx::query("SET LOCAL ROLE vietqora_api")
        .execute(&mut **tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    let flags_csv = format_permission_flags_csv(ctx);

    sqlx::query(
        "SELECT set_config('app.current_tenant_id', $1, true),
                set_config('app.current_user_id', $2, true),
                set_config('app.is_super', $3, true),
                set_config('app.is_viewer', $4, true),
                set_config('app.permission_flags', $5, true)",
    )
    .bind(ctx.tenant_id.to_string())
    .bind(ctx.user_id.to_string())
    .bind(if ctx.actor_is_super() { "true" } else { "false" })
    .bind(if ctx.is_viewer() { "true" } else { "false" })
    .bind(flags_csv)
    .execute(&mut **tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    Ok(())
}

/// Chuẩn hóa danh sách cờ quyền thành chuỗi phân tách dấu phẩy cho biến GUC `app.permission_flags`.
pub(crate) fn format_permission_flags_csv(ctx: &TenantContext) -> String {
    ctx.permission_flags
        .iter()
        .map(|f| f.as_str())
        .collect::<Vec<_>>()
        .join(",")
}

/// Đọc lại `app.current_tenant_id()` từ DB để test xác nhận GUC đã ăn vào transaction.
pub async fn current_tenant_id(tx: &mut PgTx<'_>) -> Result<Option<Uuid>, ApiError> {
    let row: (Option<Uuid>,) = sqlx::query_as("SELECT app.current_tenant_id()")
        .fetch_one(&mut **tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    Ok(row.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vietqora_domain::{LabStatus, PermissionFlag, RoleCode, ScopedPermissions};

    #[test]
    fn formats_permission_flags_csv_for_rls_guc() {
        let ctx = TenantContext {
            tenant_id: Uuid::nil(),
            user_id: Uuid::nil(),
            role: RoleCode::Qa,
            lab_status: LabStatus::Active,
            is_active: true,
            permission_flags: vec![
                PermissionFlag::ViewInventoryFinancial,
                PermissionFlag::ViewExportAuditLogs,
            ],
            scoped_permissions: ScopedPermissions::default(),
            super_session_id: None,
        };
        assert_eq!(
            format_permission_flags_csv(&ctx),
            "VIEW_INVENTORY_FINANCIAL,VIEW_EXPORT_AUDIT_LOGS"
        );
    }
}
