use super::support::{
    audit, clean_text, constraint_error, db_error, is_level1_manager, module_gate,
};
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, patch},
};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Deserialize)]
struct ListQuery {
    active_only: Option<bool>,
}
#[derive(Deserialize)]
struct PersonnelCreate {
    user_id: Option<Uuid>,
    full_name_display: String,
    joined_date: NaiveDate,
    left_date: Option<NaiveDate>,
    position_title: String,
    department: String,
    is_active: Option<bool>,
}
#[derive(Deserialize)]
struct PersonnelPatch {
    full_name_display: Option<String>,
    left_date: Option<NaiveDate>,
    position_title: Option<String>,
    department: Option<String>,
    is_active: Option<bool>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/iso2429/personnel", get(list).post(create))
        .route("/api/v1/iso2429/personnel/{id}", patch(patch_personnel))
}

pub(crate) fn access(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_lab_active()?;
    if ctx.is_viewer() {
        Err(ApiError::forbidden())
    } else {
        Ok(())
    }
}

fn manager(ctx: &TenantContext) -> Result<(), ApiError> {
    access(ctx)?;
    if is_level1_manager(ctx) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

pub(crate) async fn own_profile(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    id: Uuid,
) -> Result<(), ApiError> {
    let ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM public.personnel_profiles WHERE tenant_id=$1 AND id=$2 AND ($3 OR user_id=$4))",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(is_level1_manager(ctx))
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "personnel access"))?;
    if ok {
        Ok(())
    } else {
        Err(ApiError::not_found(
            "Không tìm thấy hồ sơ nhân sự trong phòng xét nghiệm.",
        ))
    }
}

async fn list(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<ListQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    access(&c)?;
    let mut tx = TenantTx::begin(&s.db, &c).await?;
    module_gate(&mut tx, &c).await?;
    let rows = sqlx::query(
        "SELECT to_jsonb(p) - 'tenant_id' AS item FROM public.personnel_profiles p WHERE p.tenant_id=$1 AND ($2::bool IS NOT TRUE OR p.is_active) ORDER BY p.full_name_display,p.id",
    )
    .bind(tx.tenant_id())
    .bind(q.active_only)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "list personnel"))?;
    let out = rows
        .into_iter()
        .map(|r| r.try_get("item").map_err(|e| db_error(e, "personnel row")))
        .collect::<Result<Vec<Value>, _>>()?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn create(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<PersonnelCreate>,
) -> Result<ApiResponse<Value>, ApiError> {
    manager(&c)?;
    if r.left_date.is_some_and(|d| d < r.joined_date) {
        return Err(ApiError::validation(
            "Ngày nghỉ không được trước ngày vào làm.",
        ));
    }
    let name = clean_text(&r.full_name_display, "Tên hiển thị", 1, 256)?;
    let pos = clean_text(&r.position_title, "Chức danh", 1, 256)?;
    let dep = clean_text(&r.department, "Khoa/phòng", 1, 256)?;
    let mut tx = TenantTx::begin(&s.db, &c).await?;
    module_gate(&mut tx, &c).await?;
    if let Some(uid) = r.user_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM public.users WHERE tenant_id=$1 AND id=$2)",
        )
        .bind(tx.tenant_id())
        .bind(uid)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "personnel user"))?;
        if !ok {
            return Err(ApiError::not_found(
                "Không tìm thấy tài khoản nhân sự trong Lab.",
            ));
        }
    }
    let id = Uuid::new_v4();
    let active = r.is_active.unwrap_or(true);
    sqlx::query(
        "INSERT INTO public.personnel_profiles(id,tenant_id,user_id,full_name_display,joined_date,left_date,position_title,department,is_active) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(id)
    .bind(tx.tenant_id())
    .bind(r.user_id)
    .bind(&name)
    .bind(r.joined_date)
    .bind(r.left_date)
    .bind(&pos)
    .bind(&dep)
    .bind(active)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(constraint_error)?;
    audit(
        &mut tx,
        &h,
        "CREATE_PERSONNEL_PROFILE",
        id,
        None,
        json!({"position_title": &pos, "department": &dep}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({
        "id": id,
        "user_id": r.user_id,
        "full_name_display": name,
        "joined_date": r.joined_date,
        "left_date": r.left_date,
        "position_title": pos,
        "department": dep,
        "is_active": active
    })))
}

async fn patch_personnel(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(r): Json<PersonnelPatch>,
) -> Result<ApiResponse<Value>, ApiError> {
    manager(&c)?;
    let name = r
        .full_name_display
        .as_deref()
        .map(|v| clean_text(v, "Tên hiển thị", 1, 256))
        .transpose()?;
    let pos = r
        .position_title
        .as_deref()
        .map(|v| clean_text(v, "Chức danh", 1, 256))
        .transpose()?;
    let dep = r
        .department
        .as_deref()
        .map(|v| clean_text(v, "Khoa/phòng", 1, 256))
        .transpose()?;
    let mut tx = TenantTx::begin(&s.db, &c).await?;
    module_gate(&mut tx, &c).await?;
    own_profile(&mut tx, &c, id).await?;
    sqlx::query(
        "UPDATE public.personnel_profiles SET full_name_display=COALESCE($3,full_name_display),left_date=COALESCE($4,left_date),position_title=COALESCE($5,position_title),department=COALESCE($6,department),is_active=COALESCE($7,is_active),updated_at=now() WHERE tenant_id=$1 AND id=$2",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(name.as_deref())
    .bind(r.left_date)
    .bind(pos.as_deref())
    .bind(dep.as_deref())
    .bind(r.is_active)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(constraint_error)?;
    audit(
        &mut tx,
        &h,
        "PATCH_PERSONNEL_PROFILE",
        id,
        None,
        json!({"updated": true}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({"id": id, "updated": true})))
}
