//! Tự động tạo phiếu SKPH/CAPA (idempotent) khi hồ sơ XNGTSD chốt kết luận `FAIL` (`MOD-002`).

use serde_json::json;
use uuid::Uuid;

use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};

use crate::routes::files::module_is_enabled_for_tenant;
use crate::routes::mod011_capa::{ensure_capa_zero_pii_json, next_ticket_code};
use crate::routes::mod014_equipment::vietnam_today;

use super::{MODULE, map_constraint, map_db};

pub(super) struct FailCapaContext<'a> {
    pub dossier_id: Uuid,
    pub dossier_code: &'a str,
    pub target_type: &'a str,
    pub equipment_id: Option<Uuid>,
    pub test_id: Option<Uuid>,
    pub inventory_lot_id: Option<Uuid>,
    pub existing_capa_id: Option<Uuid>,
    pub notes: Option<&'a str>,
}

/// Tạo phiếu SKPH (`capa_tickets`) nguyên tử trong cùng `TenantTx` (idempotent nếu đã gắn `capa_ticket_id`).
pub(super) async fn create_fail_capa_if_needed(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    info: &FailCapaContext<'_>,
) -> Result<(Option<Uuid>, Option<String>), ApiError> {
    if let Some(cid) = info.existing_capa_id {
        return Ok((Some(cid), None));
    }
    let tid = tx.tenant_id();
    let enabled_mods: Vec<String> = sqlx::query_scalar(
        "SELECT enabled_modules FROM public.tenants WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(tid)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "check capa module enabled"))?;
    if !module_is_enabled_for_tenant(&enabled_mods, "MOD-011") {
        return Ok((None, None));
    }

    let ticket_code = next_ticket_code(tx, tid).await?;
    let capa_id = Uuid::new_v4();
    let source_type = if info.inventory_lot_id.is_some() {
        "INVENTORY"
    } else {
        "ANALYTICAL"
    };
    let desc = info
        .notes
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "Hồ sơ XNGTSD {} chốt kết luận KHÔNG ĐẠT (FAIL), cần xử lý SKPH/CAPA.",
                info.dossier_code
            )
        });
    let part_a = json!({
        "source_module": MODULE,
        "title": format!("XNGTSD không đạt: {}", info.dossier_code),
        "description": desc,
        "sub_source": "ANALYTICAL",
        "occurred_at": vietnam_today().format("%Y-%m-%d").to_string(),
        "validation_dossier_id": info.dossier_id,
        "dossier_code": info.dossier_code,
        "target_type": info.target_type,
        "equipment_id": info.equipment_id,
        "test_id": info.test_id,
        "inventory_lot_id": info.inventory_lot_id,
    });
    ensure_capa_zero_pii_json(&part_a)?;

    sqlx::query(
        r#"
        INSERT INTO public.capa_tickets (
            id, tenant_id, ticket_code, source_type, source_ref_id,
            risk_level, status, part_a_json, created_by
        )
        VALUES ($1, $2, $3, $4, $5, 'HIGH', 'NEW', $6, $7)
        "#,
    )
    .bind(capa_id)
    .bind(tid)
    .bind(&ticket_code)
    .bind(source_type)
    .bind(info.dossier_id)
    .bind(&part_a)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "auto create capa from validation fail"))?;

    Ok((Some(capa_id), Some(ticket_code)))
}
