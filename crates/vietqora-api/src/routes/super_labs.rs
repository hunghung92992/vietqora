//! Cổng Quản trị Đa Lab & `Super Lab Switcher` (`/api/v1/super/*`) — chỉ dành cho `SUPER_ADMIN`.
//!
//! 100% truy vấn CSDL đi qua [`vietqora_db::TenantTx`] (`SET LOCAL ROLE vietqora_api`,
//! `app.is_super = 'true'`), tuyệt đối không bypass RLS.
//!
//! Endpoints:
//! - `GET  /api/v1/super/labs`             — Danh sách Lab (lọc theo `status`, `q`)
//! - `POST /api/v1/super/labs`             — Khởi tạo trực tiếp Lab + tài khoản `LAB_ADMIN`
//! - `PATCH /api/v1/super/labs/{id}/status` (kèm alias `POST`) — Duyệt/tạm ngưng/từ chối & cấu hình gói
//! - `POST /api/v1/super/switch-lab`       — Bắt đầu phiên kiểm toán `super_lab_sessions`
//! - `POST /api/v1/super/exit-lab`         — Kết thúc phiên `super_lab_sessions`

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch, post};
use axum::{Extension, Json, Router};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{
    ApiError, ApiResponse, AuditRecordInput, LabStatus, PermissionFlag, RoleCode, TenantContext,
};

use crate::auth::require_super_admin;
use crate::routes::auth::{
    RegisteredOwnerSummary, SYSTEM_TENANT_ID, extract_client_ip, normalize_and_validate_email,
    normalize_employee_code, normalize_lab_code, validate_human_name, validate_password_bounds,
};
use crate::state::AppState;

const VALID_PLAN_CODES: &[&str] = &[
    "FREE",
    "TRIAL_6M",
    "PRO_1Y",
    "PRO_2Y",
    "PRO_3Y",
    "PERPETUAL",
];

const VALID_MODULE_CODES: &[&str] = &[
    "MOD-001",
    "MOD-002",
    "MOD-003",
    "MOD-003-CAT",
    "MOD-004",
    "MOD-005",
    "MOD-006",
    "MOD-007",
    "MOD-008",
    "MOD-009",
    "MOD-010",
    "MOD-011",
    "MOD-012",
    "MOD-013",
    "MOD-014",
    "MOD-015",
    "MOD-016",
    "MOD-017",
    "MOD-018",
];

const DEFAULT_ENABLED_MODULES: &[&str] = &[
    "MOD-001", "MOD-002", "MOD-003", "MOD-004", "MOD-005", "MOD-006", "MOD-007", "MOD-008",
    "MOD-009", "MOD-010", "MOD-011", "MOD-012", "MOD-013", "MOD-014", "MOD-015", "MOD-016",
    "MOD-017", "MOD-018",
];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/super/labs", get(list_labs).post(create_lab))
        .route(
            "/api/v1/super/labs/{id}/status",
            patch(update_lab_status).post(update_lab_status),
        )
        .route("/api/v1/super/switch-lab", post(switch_lab))
        .route("/api/v1/super/exit-lab", post(exit_lab))
}

// =============================================================================
// DTOs
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ListLabsQuery {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateSuperLabRequest {
    pub code: String,
    pub name: String,
    pub admin_email: String,
    pub admin_full_name: String,
    pub admin_password: String,
    #[serde(default)]
    pub admin_employee_code: Option<String>,
    #[serde(default)]
    pub status: Option<LabStatus>,
    #[serde(default)]
    pub plan_code: Option<String>,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub max_users: Option<i32>,
    #[serde(default)]
    pub storage_quota_gb: Option<i32>,
    #[serde(default)]
    pub enabled_modules: Option<Vec<String>>,
}

impl std::fmt::Debug for CreateSuperLabRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateSuperLabRequest")
            .field("code", &self.code)
            .field("name", &self.name)
            .field("admin_email", &self.admin_email)
            .field("admin_password", &"<redacted>")
            .field("plan_code", &self.plan_code)
            .finish()
    }
}

#[derive(Debug, Serialize)]
pub struct CreateSuperLabResponse {
    pub lab: SuperLabItem,
    pub owner: RegisteredOwnerSummary,
}

#[derive(Debug, Serialize)]
pub struct SuperLabItem {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub status: LabStatus,
    pub lab_code: &'static str,
    pub plan_code: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub max_users: i32,
    pub storage_quota_gb: i32,
    pub enabled_modules: Vec<String>,
    pub active_users_count: i64,
    pub owner_user_id: Option<Uuid>,
    pub rejection_reason: Option<String>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct SuperLabsListResponse {
    pub labs: Vec<SuperLabItem>,
    pub total: usize,
}

#[derive(Debug, Deserialize)]
pub struct UpdateLabStatusRequest {
    pub status: LabStatus,
    #[serde(default)]
    pub plan_code: Option<String>,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub max_users: Option<i32>,
    #[serde(default)]
    pub storage_quota_gb: Option<i32>,
    #[serde(default)]
    pub enabled_modules: Option<Vec<String>>,
    #[serde(default)]
    pub rejection_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SwitchLabRequest {
    pub target_tenant_id: Uuid,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct SwitchLabResponse {
    pub session_id: Uuid,
    pub target_tenant_id: Uuid,
    pub tenant_code: String,
    pub tenant_name: String,
    pub tenant_status: LabStatus,
    pub reason: String,
    pub started_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ExitLabRequest {
    #[serde(default)]
    pub session_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct ExitLabResponse {
    pub exited: bool,
    pub closed_sessions: u64,
}

type SuperLabRow = (
    Uuid,
    String,
    String,
    String,
    String,
    Option<DateTime<Utc>>,
    i32,
    i32,
    Vec<String>,
    i64,
    Option<Uuid>,
    Option<String>,
    Option<Uuid>,
    Option<DateTime<Utc>>,
    DateTime<Utc>,
    DateTime<Utc>,
);

fn map_super_lab_row(r: SuperLabRow) -> SuperLabItem {
    let status = LabStatus::from_code(&r.3).unwrap_or(LabStatus::Pending);
    SuperLabItem {
        id: r.0,
        code: r.1,
        name: r.2,
        status,
        lab_code: status.lab_code(),
        plan_code: r.4,
        expires_at: r.5,
        max_users: r.6,
        storage_quota_gb: r.7,
        enabled_modules: r.8,
        active_users_count: r.9,
        owner_user_id: r.10,
        rejection_reason: r.11,
        approved_by: r.12,
        approved_at: r.13,
        created_at: r.14,
        updated_at: r.15,
    }
}

// =============================================================================
// Handlers
// =============================================================================

/// `GET /api/v1/super/labs` — Danh sách toàn bộ Lab trên nền tảng (chỉ `SUPER_ADMIN`).
async fn list_labs(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListLabsQuery>,
) -> Result<ApiResponse<SuperLabsListResponse>, ApiError> {
    require_super_admin(&ctx)?;

    let status_filter = match query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => {
            let parsed = LabStatus::from_code(&raw.to_ascii_uppercase())
                .ok_or_else(|| ApiError::validation("Trạng thái Lab lọc không hợp lệ."))?;
            Some(parsed.as_db_str().to_owned())
        }
        None => None,
    };

    let q_filter = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", escape_like_pattern(&s.to_ascii_lowercase())));

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;

    let rows: Vec<SuperLabRow> = sqlx::query_as(
        r#"
        SELECT
            t.id, t.code, t.name, t.status, t.plan_code, t.expires_at,
            t.max_users, t.storage_quota_gb, t.enabled_modules,
            (SELECT count(*) FROM public.users u WHERE u.tenant_id = t.id AND u.is_active) AS active_users_count,
            t.owner_user_id, t.rejection_reason, t.approved_by, t.approved_at,
            t.created_at, t.updated_at
        FROM public.tenants t
        WHERE t.deleted_at IS NULL
          AND ($1::text IS NULL OR t.status = $1)
          AND (
              $2::text IS NULL
              OR lower(t.code) LIKE $2 ESCAPE '\'
              OR lower(t.name) LIKE $2 ESCAPE '\'
          )
        ORDER BY t.created_at DESC
        "#,
    )
    .bind(status_filter)
    .bind(q_filter)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "list_labs: lỗi truy vấn public.tenants");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let labs: Vec<SuperLabItem> = rows.into_iter().map(map_super_lab_row).collect();
    let total = labs.len();
    Ok(ApiResponse::ok(SuperLabsListResponse { labs, total }))
}

/// Mọi thao tác quản trị nền tảng `/api/v1/super/*` của `SUPER_ADMIN` BẮT BUỘC ghi nhật ký kiểm toán
/// vào phân vùng `SYSTEM_TENANT_ID` (tuyệt đối không ghi vào Lab khách hàng mà Super đang switch vào,
/// chống rò rỉ thông tin thương mại/email/lý do của Lab B/C sang `audit_logs` của Lab A).
fn super_audit_tx_ctx(ctx: &TenantContext) -> TenantContext {
    let mut c = ctx.clone();
    c.tenant_id = SYSTEM_TENANT_ID;
    c.lab_status = LabStatus::Active;
    c
}

/// `POST /api/v1/super/labs` — `SUPER_ADMIN` khởi tạo trực tiếp Lab mới + tài khoản `LAB_ADMIN` chủ sở hữu.
async fn create_lab(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateSuperLabRequest>,
) -> Result<(StatusCode, ApiResponse<CreateSuperLabResponse>), ApiError> {
    require_super_admin(&ctx)?;
    let ip_addr = extract_client_ip(&headers);

    let code = normalize_lab_code(&req.code)?;
    let name = validate_human_name(&req.name, "Tên phòng xét nghiệm", 2, 200)?;
    let admin_email = normalize_and_validate_email(&req.admin_email)?;
    let admin_full_name = validate_human_name(&req.admin_full_name, "Họ tên quản trị Lab", 2, 120)?;
    validate_password_bounds(&req.admin_password)?;

    let status = req.status.unwrap_or(LabStatus::Active);
    if !matches!(
        status,
        LabStatus::Pending | LabStatus::Approved | LabStatus::Active
    ) {
        return Err(ApiError::validation(
            "Trạng thái khởi tạo Lab chỉ hỗ trợ PENDING, APPROVED hoặc ACTIVE.",
        ));
    }

    let plan_code = req
        .plan_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase)
        .unwrap_or_else(|| "TRIAL_6M".to_owned());
    if !VALID_PLAN_CODES.contains(&plan_code.as_str()) {
        return Err(ApiError::validation(
            "Gói thuê bao không hợp lệ (hỗ trợ: FREE, TRIAL_6M, PRO_1Y, PRO_2Y, PRO_3Y, PERPETUAL).",
        ));
    }

    let max_users = req.max_users.unwrap_or(50);
    if max_users <= 0 {
        return Err(ApiError::validation(
            "Số lượng tài khoản tối đa phải lớn hơn 0.",
        ));
    }
    let storage_quota_gb = req.storage_quota_gb.unwrap_or(50);
    if storage_quota_gb <= 0 {
        return Err(ApiError::validation(
            "Hạn mức lưu trữ S3 (GB) phải lớn hơn 0.",
        ));
    }

    let enabled_modules = match req.enabled_modules {
        Some(mods) => validate_enabled_modules(mods)?,
        None => DEFAULT_ENABLED_MODULES
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
    };

    let expires_at = req
        .expires_at
        .or_else(|| default_expiry_for_plan(&plan_code));

    let emp_code = match req.admin_employee_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(normalize_employee_code(raw)?),
        _ => Some(format!("{code}-ADM")),
    };

    // Kiểm tra trùng mã Lab qua TenantTx trước khi gọi GoTrue Admin API
    {
        let mut check_tx = TenantTx::begin(&state.db, &ctx).await?;
        let exists: (bool,) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM public.tenants WHERE upper(code) = upper($1))",
        )
        .bind(&code)
        .fetch_one(check_tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
        check_tx.commit().await?;
        if exists.0 {
            return Err(ApiError::conflict("Mã phòng xét nghiệm đã tồn tại."));
        }
    }

    // 1. Tạo tài khoản `LAB_ADMIN` trên Supabase Auth (GoTrue)
    let owner_user_id = state
        .gotrue
        .admin_create_user(
            &admin_email,
            &req.admin_password,
            &admin_full_name,
            emp_code.as_deref(),
        )
        .await
        .map_err(|e| e.to_api_error())?;

    // 2. Chèn `tenants` + `users` đồng bộ qua `TenantTx` (RLS)
    let tenant_id = Uuid::new_v4();
    let (approved_by, approved_at) = if matches!(status, LabStatus::Approved | LabStatus::Active) {
        (Some(ctx.user_id), Some(Utc::now()))
    } else {
        (None, None)
    };

    let all_flags: Vec<&str> = PermissionFlag::ALL.iter().map(|f| f.as_str()).collect();
    let full_scoped = serde_json::json!({
        "iso2429_chapters": [1,2,3,4,5,6,7,8,9,10,11,12],
        "knowledge_mods": ["MOD-005","MOD-006","MOD-007","MOD-008","MOD-009","MOD-010"],
        "documents_editor": true
    });

    let tx_ctx = super_audit_tx_ctx(&ctx);
    let insert_res: Result<SuperLabRow, ApiError> = async {
        let mut tx = TenantTx::begin(&state.db, &tx_ctx).await?;

        sqlx::query(
            r#"
            INSERT INTO public.tenants (
                id, code, name, status, plan_code, expires_at,
                max_users, storage_quota_gb, enabled_modules, settings_json,
                owner_user_id, approved_by, approved_at
            )
            VALUES (
                $1, $2, $3, $4, $5, $6,
                $7, $8, $9, '{"auto_lock_minutes":30,"require_2fa":false}'::jsonb,
                $10, $11, $12
            )
            "#,
        )
        .bind(tenant_id)
        .bind(&code)
        .bind(&name)
        .bind(status.as_db_str())
        .bind(&plan_code)
        .bind(expires_at)
        .bind(max_users)
        .bind(storage_quota_gb)
        .bind(&enabled_modules)
        .bind(owner_user_id)
        .bind(approved_by)
        .bind(approved_at)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(map_super_write_err)?;

        sqlx::query(
            r#"
            INSERT INTO public.users (
                id, tenant_id, email, employee_code, full_name, role,
                permission_flags, scoped_permissions, is_active
            )
            VALUES ($1, $2, $3, $4, $5, 'LAB_ADMIN', $6, $7, true)
            "#,
        )
        .bind(owner_user_id)
        .bind(tenant_id)
        .bind(&admin_email)
        .bind(&emp_code)
        .bind(&admin_full_name)
        .bind(&all_flags)
        .bind(&full_scoped)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(map_super_write_err)?;

        let row: SuperLabRow = sqlx::query_as(
            r#"
            SELECT
                t.id, t.code, t.name, t.status, t.plan_code, t.expires_at,
                t.max_users, t.storage_quota_gb, t.enabled_modules,
                (SELECT count(*) FROM public.users u WHERE u.tenant_id = t.id AND u.is_active),
                t.owner_user_id, t.rejection_reason, t.approved_by, t.approved_at,
                t.created_at, t.updated_at
            FROM public.tenants t
            WHERE t.id = $1
            "#,
        )
        .bind(tenant_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;

        let audit_entry = AuditRecordInput {
            module_code: "MOD-017".to_owned(),
            action: "SUPER_LAB_CREATE".to_owned(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(serde_json::json!({
                "lab_id": tenant_id,
                "code": code,
                "name": name,
                "status": status,
                "plan_code": plan_code,
                "max_users": max_users,
                "storage_quota_gb": storage_quota_gb,
                "enabled_modules": enabled_modules,
                "owner_user_id": owner_user_id,
                "owner_email": admin_email,
            })),
            reason: None,
            ip_addr: ip_addr.clone(),
            created_at: Utc::now(),
        };
        append_audit_log(&mut tx, &audit_entry).await?;

        tx.commit().await?;
        Ok(row)
    }
    .await;

    let row = match insert_res {
        Ok(r) => r,
        Err(err) => {
            if let Err(del_err) = state.gotrue.admin_delete_user(owner_user_id).await {
                tracing::error!(
                    user_id = %owner_user_id,
                    error = %del_err,
                    "Không thể rollback tài khoản GoTrue mồ côi sau khi POST /super/labs thất bại"
                );
            }
            return Err(err);
        }
    };

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(CreateSuperLabResponse {
            lab: map_super_lab_row(row),
            owner: RegisteredOwnerSummary {
                id: owner_user_id,
                email: admin_email,
                full_name: admin_full_name,
                employee_code: emp_code,
                role: RoleCode::LabAdmin,
            },
        }),
    ))
}

/// `PATCH /api/v1/super/labs/{id}/status` (và alias `POST`) — Duyệt `PENDING → APPROVED/ACTIVE`,
/// tạm ngưng `SUSPENDED`, từ chối `REJECTED`, cấu hình gói cước, `enabled_modules`, `storage_quota_gb`.
async fn update_lab_status(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(lab_id): Path<Uuid>,
    Json(req): Json<UpdateLabStatusRequest>,
) -> Result<ApiResponse<SuperLabItem>, ApiError> {
    require_super_admin(&ctx)?;
    let ip_addr = extract_client_ip(&headers);

    let plan_code_req = match req.plan_code.as_deref() {
        Some(raw) => {
            let p = raw.trim().to_ascii_uppercase();
            if !VALID_PLAN_CODES.contains(&p.as_str()) {
                return Err(ApiError::validation(
                    "Gói thuê bao không hợp lệ (hỗ trợ: FREE, TRIAL_6M, PRO_1Y, PRO_2Y, PRO_3Y, PERPETUAL).",
                ));
            }
            Some(p)
        }
        None => None,
    };
    if let Some(mu) = req.max_users
        && mu <= 0
    {
        return Err(ApiError::validation(
            "Số lượng tài khoản tối đa phải lớn hơn 0.",
        ));
    }
    if let Some(sq) = req.storage_quota_gb
        && sq <= 0
    {
        return Err(ApiError::validation(
            "Hạn mức lưu trữ S3 (GB) phải lớn hơn 0.",
        ));
    }
    let validated_modules = match req.enabled_modules {
        Some(mods) => Some(validate_enabled_modules(mods)?),
        None => None,
    };

    let tx_ctx = super_audit_tx_ctx(&ctx);
    let mut tx = TenantTx::begin(&state.db, &tx_ctx).await?;

    type ExistingRow = (
        String,
        String,
        Option<DateTime<Utc>>,
        i32,
        i32,
        Vec<String>,
        Option<String>,
        Option<Uuid>,
        Option<DateTime<Utc>>,
    );

    let existing: ExistingRow = sqlx::query_as(
        r#"
        SELECT status, plan_code, expires_at, max_users, storage_quota_gb,
               enabled_modules, rejection_reason, approved_by, approved_at
        FROM public.tenants
        WHERE id = $1 AND deleted_at IS NULL
        FOR UPDATE
        "#,
    )
    .bind(lab_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy phòng xét nghiệm."))?;

    let current_status = LabStatus::from_code(&existing.0).unwrap_or(LabStatus::Pending);
    let target_status = req.status;

    let allowed = current_status == target_status
        || current_status.can_transition_to(target_status)
        // Super duyệt trực tiếp PENDING -> ACTIVE (approve + activate một bước)
        || (current_status == LabStatus::Pending && target_status == LabStatus::Active);

    if !allowed {
        return Err(ApiError::validation(format!(
            "Không thể chuyển trạng thái Lab từ {} sang {}.",
            current_status.as_db_str(),
            target_status.as_db_str()
        )));
    }

    let before_snapshot = serde_json::json!({
        "lab_id": lab_id,
        "status": current_status,
        "plan_code": existing.1,
        "expires_at": existing.2,
        "max_users": existing.3,
        "storage_quota_gb": existing.4,
        "enabled_modules": existing.5,
        "rejection_reason": existing.6,
    });

    let plan_changed = plan_code_req
        .as_deref()
        .is_some_and(|p| p != existing.1.as_str());
    let new_plan_code = plan_code_req.unwrap_or(existing.1);

    let new_expires_at = match req.expires_at {
        Some(exp) => Some(exp),
        None if plan_changed => default_expiry_for_plan(&new_plan_code),
        None if target_status == LabStatus::Active && existing.2.is_none() => {
            default_expiry_for_plan(&new_plan_code)
        }
        None => existing.2,
    };
    let new_max_users = req.max_users.unwrap_or(existing.3);
    let new_storage_quota_gb = req.storage_quota_gb.unwrap_or(existing.4);
    let new_enabled_modules = validated_modules.unwrap_or(existing.5);

    let new_rejection_reason = match target_status {
        LabStatus::Rejected => {
            let reason = req
                .rejection_reason
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or(existing.6);
            if reason.is_none() {
                return Err(ApiError::validation(
                    "Vui lòng nhập lý do từ chối khi chuyển Lab sang REJECTED.",
                ));
            }
            reason
        }
        LabStatus::Approved | LabStatus::Active => None,
        _ => req.rejection_reason.or(existing.6),
    };

    let (new_approved_by, new_approved_at) = if matches!(
        (current_status, target_status),
        (LabStatus::Pending, LabStatus::Approved | LabStatus::Active)
            | (LabStatus::Approved, LabStatus::Active)
    ) {
        (Some(ctx.user_id), Some(Utc::now()))
    } else {
        (existing.7, existing.8)
    };

    let updated: SuperLabRow = sqlx::query_as(
        r#"
        UPDATE public.tenants t
        SET
            status = $2,
            plan_code = $3,
            expires_at = $4,
            max_users = $5,
            storage_quota_gb = $6,
            enabled_modules = $7,
            rejection_reason = $8,
            approved_by = $9,
            approved_at = $10
        WHERE t.id = $1
        RETURNING
            t.id, t.code, t.name, t.status, t.plan_code, t.expires_at,
            t.max_users, t.storage_quota_gb, t.enabled_modules,
            (SELECT count(*) FROM public.users u WHERE u.tenant_id = t.id AND u.is_active),
            t.owner_user_id, t.rejection_reason, t.approved_by, t.approved_at,
            t.created_at, t.updated_at
        "#,
    )
    .bind(lab_id)
    .bind(target_status.as_db_str())
    .bind(&new_plan_code)
    .bind(new_expires_at)
    .bind(new_max_users)
    .bind(new_storage_quota_gb)
    .bind(&new_enabled_modules)
    .bind(&new_rejection_reason)
    .bind(new_approved_by)
    .bind(new_approved_at)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "update_lab_status: lỗi cập nhật public.tenants");
        ApiError::database_unavailable()
    })?;

    let audit_entry = AuditRecordInput {
        module_code: "MOD-017".to_owned(),
        action: "SUPER_LAB_UPDATE_STATUS".to_owned(),
        is_high_risk: true,
        before_json: Some(before_snapshot),
        after_json: Some(serde_json::json!({
            "lab_id": lab_id,
            "status": target_status,
            "plan_code": new_plan_code,
            "expires_at": new_expires_at,
            "max_users": new_max_users,
            "storage_quota_gb": new_storage_quota_gb,
            "enabled_modules": new_enabled_modules,
            "rejection_reason": new_rejection_reason,
        })),
        reason: new_rejection_reason.clone(),
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(map_super_lab_row(updated)))
}

/// `POST /api/v1/super/switch-lab` — Khởi tạo phiên kiểm toán `super_lab_sessions` vào 1 Lab mục tiêu.
async fn switch_lab(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<SwitchLabRequest>,
) -> Result<ApiResponse<SwitchLabResponse>, ApiError> {
    require_super_admin(&ctx)?;

    let reason = validate_human_name(&req.reason, "Lý do chuyển Lab", 3, 500)?;

    let source_ip = extract_client_ip(&headers)
        .filter(|s| s.parse::<std::net::IpAddr>().is_ok());

    let tx_ctx = super_audit_tx_ctx(&ctx);
    let mut tx = TenantTx::begin(&state.db, &tx_ctx).await?;

    // Khóa hàng super_user để tránh race condition mở 2 phiên `super_lab_sessions` song song
    sqlx::query("SELECT 1 FROM public.users WHERE id = $1 FOR UPDATE")
        .bind(ctx.user_id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    let target: (Uuid, String, String, String) = sqlx::query_as(
        r#"
        SELECT id, code, name, status
        FROM public.tenants
        WHERE id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(req.target_tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy Lab mục tiêu."))?;

    sqlx::query(
        r#"
        UPDATE public.super_lab_sessions
        SET ended_at = now()
        WHERE super_user_id = $1 AND ended_at IS NULL
        "#,
    )
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let (session_id, started_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO public.super_lab_sessions (super_user_id, target_tenant_id, reason, source_ip)
        VALUES ($1, $2, $3, $4::inet)
        RETURNING id, started_at
        "#,
    )
    .bind(ctx.user_id)
    .bind(req.target_tenant_id)
    .bind(&reason)
    .bind(&source_ip)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let audit_entry = AuditRecordInput {
        module_code: "MOD-017".to_owned(),
        action: "SUPER_SWITCH_LAB".to_owned(),
        is_high_risk: true,
        before_json: None,
        after_json: Some(serde_json::json!({
            "session_id": session_id,
            "target_tenant_id": target.0,
            "target_tenant_code": target.1,
            "target_tenant_name": target.2,
        })),
        reason: Some(reason.clone()),
        ip_addr: source_ip,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    tx.commit().await?;

    let tenant_status = LabStatus::from_code(&target.3).unwrap_or(LabStatus::Pending);
    Ok(ApiResponse::ok(SwitchLabResponse {
        session_id,
        target_tenant_id: target.0,
        tenant_code: target.1,
        tenant_name: target.2,
        tenant_status,
        reason,
        started_at,
    }))
}

/// `POST /api/v1/super/exit-lab` — Kết thúc phiên `super_lab_sessions` (cập nhật `ended_at = now()`).
async fn exit_lab(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    body: Option<Json<ExitLabRequest>>,
) -> Result<ApiResponse<ExitLabResponse>, ApiError> {
    require_super_admin(&ctx)?;
    let ip_addr = extract_client_ip(&headers);

    let target_session_id = body
        .and_then(|Json(b)| b.session_id)
        .or(ctx.super_session_id);

    let tx_ctx = super_audit_tx_ctx(&ctx);
    let mut tx = TenantTx::begin(&state.db, &tx_ctx).await?;

    let res = sqlx::query(
        r#"
        UPDATE public.super_lab_sessions
        SET ended_at = now()
        WHERE super_user_id = $1
          AND ended_at IS NULL
          AND ($2::uuid IS NULL OR id = $2)
        "#,
    )
    .bind(ctx.user_id)
    .bind(target_session_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let closed_sessions = res.rows_affected();
    let audit_entry = AuditRecordInput {
        module_code: "MOD-017".to_owned(),
        action: "SUPER_EXIT_LAB".to_owned(),
        is_high_risk: true,
        before_json: Some(serde_json::json!({
            "active_tenant_id": ctx.tenant_id,
            "target_session_id": target_session_id,
        })),
        after_json: Some(serde_json::json!({
            "exited": true,
            "closed_sessions": closed_sessions,
        })),
        reason: None,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(ExitLabResponse {
        exited: true,
        closed_sessions,
    }))
}

fn default_expiry_for_plan(plan_code: &str) -> Option<DateTime<Utc>> {
    match plan_code {
        "TRIAL_6M" => Some(Utc::now() + Duration::days(180)),
        "PRO_1Y" => Some(Utc::now() + Duration::days(365)),
        "PRO_2Y" => Some(Utc::now() + Duration::days(730)),
        "PRO_3Y" => Some(Utc::now() + Duration::days(1095)),
        _ => None, // FREE / PERPETUAL
    }
}

fn validate_enabled_modules(raw: Vec<String>) -> Result<Vec<String>, ApiError> {
    if raw.is_empty() {
        return Err(ApiError::validation(
            "Danh sách phân hệ bật (`enabled_modules`) không được rỗng.",
        ));
    }
    let mut out = Vec::with_capacity(raw.len());
    for m in raw {
        let norm = m.trim().to_ascii_uppercase();
        if !VALID_MODULE_CODES.contains(&norm.as_str()) {
            return Err(ApiError::validation(format!(
                "Mã phân hệ `{norm}` không nằm trong danh mục chuẩn VIETQORA."
            )));
        }
        if !out.contains(&norm) {
            out.push(norm);
        }
    }
    Ok(out)
}

fn escape_like_pattern(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

fn map_super_write_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err
        && db_err.code().as_deref() == Some("23505")
    {
        return ApiError::conflict("Mã Lab, email hoặc mã nhân viên đã tồn tại.");
    }
    tracing::error!(error = %err, "super_labs: lỗi ghi CSDL");
    ApiError::database_unavailable()
}
