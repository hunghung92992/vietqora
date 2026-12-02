//! Phân hệ `MOD-017` (`/api/v1/system-admin/*`) — Quản trị Nhân sự, Phân quyền 2 lớp
//! và Cấu hình Lab (`LAB_ADMIN` trong Lab của mình hoặc `SUPER_ADMIN` đang vào Lab).
//!
//! 100% truy vấn CSDL đi qua [`vietqora_db::TenantTx`] (`SET LOCAL ROLE vietqora_api`),
//! cô lập chặt theo `tenant_id` ở cả tầng SQL lẫn PostgreSQL RLS.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch};
use axum::{Extension, Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{
    AccountTier, ApiError, ApiResponse, AuditRecordInput, ErrorCode, LabStatus, PermissionFlag,
    RoleCode, ScopedPermissions, TenantContext,
};

use crate::auth::require_lab_admin;
use crate::routes::auth::{
    extract_client_ip, normalize_and_validate_email, normalize_employee_code, validate_human_name,
    validate_password_bounds,
};
use crate::state::AppState;

const ALLOWED_KNOWLEDGE_MODS: &[&str] = &[
    "MOD-005", "MOD-006", "MOD-007", "MOD-008", "MOD-009", "MOD-010",
];

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/system-admin/users",
            get(list_users).post(create_user),
        )
        .route("/api/v1/system-admin/users/{id}", patch(update_user))
        .route(
            "/api/v1/system-admin/lab-settings",
            get(get_lab_settings).patch(update_lab_settings),
        )
}

// =============================================================================
// DTOs
// =============================================================================

#[derive(Debug, Serialize)]
pub struct AdminUserDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub employee_code: Option<String>,
    pub full_name: String,
    pub role: RoleCode,
    pub account_tier: AccountTier,
    pub permission_flags: Vec<PermissionFlag>,
    pub scoped_permissions: ScopedPermissions,
    pub is_active: bool,
    pub totp_enabled: bool,
    pub failed_login_attempts: i32,
    pub locked_until: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct UsersListResponse {
    pub tenant_id: Uuid,
    pub users: Vec<AdminUserDto>,
    pub total: usize,
}

#[derive(Deserialize)]
pub struct CreateLabUserRequest {
    pub email: String,
    pub password: String,
    pub full_name: String,
    #[serde(default)]
    pub employee_code: Option<String>,
    pub role: RoleCode,
    #[serde(default)]
    pub permission_flags: Vec<PermissionFlag>,
    #[serde(default)]
    pub scoped_permissions: ScopedPermissions,
}

impl std::fmt::Debug for CreateLabUserRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateLabUserRequest")
            .field("email", &self.email)
            .field("password", &"<redacted>")
            .field("full_name", &self.full_name)
            .field("role", &self.role)
            .finish()
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateLabUserRequest {
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub employee_code: Option<String>,
    #[serde(default)]
    pub role: Option<RoleCode>,
    #[serde(default)]
    pub permission_flags: Option<Vec<PermissionFlag>>,
    #[serde(default)]
    pub scoped_permissions: Option<ScopedPermissions>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct LabSettingsResponse {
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
    pub settings_json: serde_json::Value,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct QuietHoursConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateLabSettingsRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub hospital_name: Option<String>,
    #[serde(default)]
    pub department_name: Option<String>,
    #[serde(default)]
    pub sop_footer: Option<String>,
    #[serde(default)]
    pub logo_s3_key: Option<String>,
    #[serde(default)]
    pub auto_lock_minutes: Option<u32>,
    #[serde(default)]
    pub require_2fa: Option<bool>,
    #[serde(default)]
    pub quiet_hours: Option<QuietHoursConfig>,
}

type RawUserRow = (
    Uuid,
    Uuid,
    String,
    Option<String>,
    String,
    String,
    Vec<String>,
    serde_json::Value,
    bool,
    bool,
    i32,
    Option<DateTime<Utc>>,
    DateTime<Utc>,
    DateTime<Utc>,
);

fn map_user_row(r: RawUserRow) -> Result<AdminUserDto, ApiError> {
    let role = RoleCode::from_code(&r.5).ok_or_else(ApiError::internal)?;
    let permission_flags = r
        .6
        .iter()
        .filter_map(|s| PermissionFlag::from_code(s))
        .collect();
    let scoped_permissions = serde_json::from_value(r.7).unwrap_or_default();

    Ok(AdminUserDto {
        id: r.0,
        tenant_id: r.1,
        email: r.2,
        employee_code: r.3,
        full_name: r.4,
        role,
        account_tier: role.account_tier(),
        permission_flags,
        scoped_permissions,
        is_active: r.8,
        totp_enabled: r.9,
        failed_login_attempts: r.10,
        locked_until: r.11,
        created_at: r.12,
        updated_at: r.13,
    })
}

// =============================================================================
// Handlers — Nhân sự & Phân quyền 2 lớp
// =============================================================================

/// `GET /api/v1/system-admin/users` — Danh sách thành viên thuộc đúng Lab hiện tại.
async fn list_users(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<UsersListResponse>, ApiError> {
    require_lab_admin(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let rows: Vec<RawUserRow> = sqlx::query_as(
        r#"
        SELECT
            id, tenant_id, email::text, employee_code, full_name, role,
            permission_flags, scoped_permissions, is_active, totp_enabled,
            failed_login_attempts, locked_until, created_at, updated_at
        FROM public.users
        WHERE tenant_id = $1
        ORDER BY created_at ASC
        "#,
    )
    .bind(tenant_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "list_users: lỗi truy vấn public.users");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let users: Vec<AdminUserDto> = rows
        .into_iter()
        .map(map_user_row)
        .collect::<Result<_, _>>()?;
    let total = users.len();

    Ok(ApiResponse::ok(UsersListResponse {
        tenant_id,
        users,
        total,
    }))
}

/// `POST /api/v1/system-admin/users` — Tạo nhân sự mới đồng bộ Supabase Auth Admin API + `public.users`.
async fn create_user(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateLabUserRequest>,
) -> Result<(StatusCode, ApiResponse<AdminUserDto>), ApiError> {
    require_lab_admin(&ctx)?;
    let ip_addr = extract_client_ip(&headers);

    // Không cho phép tạo hoặc nâng quyền thành SUPER_ADMIN qua endpoint quản trị Lab
    if req.role == RoleCode::SuperAdmin {
        return Err(ApiError::new(
            ErrorCode::Forbidden,
            "Không được phép gán vai trò SUPER_ADMIN từ quản trị Lab.",
        ));
    }

    let email = normalize_and_validate_email(&req.email)?;
    validate_password_bounds(&req.password)?;
    let full_name = validate_human_name(&req.full_name, "Họ tên nhân sự", 2, 120)?;
    let employee_code = match req.employee_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(normalize_employee_code(raw)?),
        _ => None,
    };

    let normalized_scoped = validate_and_normalize_scoped_permissions(req.scoped_permissions)?;
    validate_viewer_permission_constraints(req.role, &req.permission_flags, &normalized_scoped)?;

    // Kiểm tra trước hạn mức & trùng lặp (giảm gọi GoTrue thừa)
    {
        let mut check_tx = TenantTx::begin(&state.db, &ctx).await?;
        let tenant_id = check_tx.tenant_id();
        ensure_under_max_users(&mut check_tx, tenant_id, false).await?;

        let dup: (bool,) = sqlx::query_as(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM public.users
                WHERE tenant_id = $1
                  AND (lower(email::text) = $2
                       OR ($3::text IS NOT NULL AND upper(employee_code) = $3))
            )
            "#,
        )
        .bind(tenant_id)
        .bind(&email)
        .bind(&employee_code)
        .fetch_one(check_tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;

        check_tx.commit().await?;
        if dup.0 {
            return Err(ApiError::conflict(
                "Email hoặc Mã nhân viên đã tồn tại trong phòng xét nghiệm.",
            ));
        }
    }

    // 1. Tạo tài khoản đồng bộ trên Supabase Auth (auth.users)
    let auth_user_id = state
        .gotrue
        .admin_create_user(&email, &req.password, &full_name, employee_code.as_deref())
        .await
        .map_err(|e| e.to_api_error())?;

    // 2. Chèn bản ghi `public.users` qua `TenantTx` (bắt buộc RLS + khóa `FOR UPDATE` kiểm `max_users` nguyên tử)
    let mut flags_vec: Vec<&str> = req.permission_flags.iter().map(|f| f.as_str()).collect();
    flags_vec.sort_unstable();
    flags_vec.dedup();
    let scoped_val = serde_json::to_value(&normalized_scoped)
        .map_err(|_| ApiError::validation("Cấu trúc scoped_permissions không hợp lệ."))?;

    let insert_result: Result<RawUserRow, ApiError> = async {
        let mut tx = TenantTx::begin(&state.db, &ctx).await?;
        let tenant_id = tx.tenant_id();

        // Chống race TOCTOU vượt hạn mức `max_users` bằng khóa `FOR UPDATE` trên hàng tenant
        ensure_under_max_users(&mut tx, tenant_id, true).await?;

        let row: RawUserRow = sqlx::query_as(
            r#"
            INSERT INTO public.users (
                id, tenant_id, email, employee_code, full_name, role,
                permission_flags, scoped_permissions, is_active
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, true)
            RETURNING
                id, tenant_id, email::text, employee_code, full_name, role,
                permission_flags, scoped_permissions, is_active, totp_enabled,
                failed_login_attempts, locked_until, created_at, updated_at
            "#,
        )
        .bind(auth_user_id)
        .bind(tenant_id)
        .bind(&email)
        .bind(&employee_code)
        .bind(&full_name)
        .bind(req.role.as_str())
        .bind(&flags_vec)
        .bind(&scoped_val)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(map_db_write_err)?;

        let audit_entry = AuditRecordInput {
            module_code: "MOD-017".to_owned(),
            action: "USER_CREATE".to_owned(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(serde_json::json!({
                "user_id": auth_user_id,
                "email": email,
                "employee_code": employee_code,
                "full_name": full_name,
                "role": req.role,
                "permission_flags": flags_vec,
                "scoped_permissions": scoped_val,
                "is_active": true,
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

    let row = match insert_result {
        Ok(r) => r,
        Err(err) => {
            if let Err(del_err) = state.gotrue.admin_delete_user(auth_user_id).await {
                tracing::error!(
                    user_id = %auth_user_id,
                    error = %del_err,
                    "Không thể rollback tài khoản GoTrue mồ côi sau khi POST /system-admin/users thất bại"
                );
            }
            return Err(err);
        }
    };

    Ok((StatusCode::CREATED, ApiResponse::ok(map_user_row(row)?)))
}

/// `PATCH /api/v1/system-admin/users/{id}` — Cập nhật vai trò, 7 flags, `scoped_permissions` hoặc Soft Lock.
async fn update_user(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(target_user_id): Path<Uuid>,
    Json(req): Json<UpdateLabUserRequest>,
) -> Result<ApiResponse<AdminUserDto>, ApiError> {
    require_lab_admin(&ctx)?;
    let ip_addr = extract_client_ip(&headers);

    // Không cho phép nâng quyền lên SUPER_ADMIN
    if req.role == Some(RoleCode::SuperAdmin) {
        return Err(ApiError::new(
            ErrorCode::Forbidden,
            "Không được phép nâng quyền tài khoản thành SUPER_ADMIN.",
        ));
    }

    if target_user_id == ctx.user_id && req.is_active == Some(false) {
        return Err(ApiError::validation(
            "Không thể tự khóa (Soft Lock) tài khoản đang sử dụng.",
        ));
    }
    if target_user_id == ctx.user_id
        && ctx.role == RoleCode::LabAdmin
        && req.role.is_some_and(|r| r != RoleCode::LabAdmin)
    {
        return Err(ApiError::validation(
            "Quản trị Lab không thể tự hạ vai trò của chính mình.",
        ));
    }

    let normalized_scoped_req = match req.scoped_permissions {
        Some(sp) => Some(validate_and_normalize_scoped_permissions(sp)?),
        None => None,
    };

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let existing: RawUserRow = sqlx::query_as(
        r#"
        SELECT
            id, tenant_id, email::text, employee_code, full_name, role,
            permission_flags, scoped_permissions, is_active, totp_enabled,
            failed_login_attempts, locked_until, created_at, updated_at
        FROM public.users
        WHERE id = $1 AND tenant_id = $2
        FOR UPDATE
        "#,
    )
    .bind(target_user_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy nhân sự trong phòng xét nghiệm."))?;

    let existing_role = RoleCode::from_code(&existing.5).ok_or_else(ApiError::internal)?;
    if existing_role == RoleCode::SuperAdmin && ctx.role != RoleCode::SuperAdmin {
        return Err(ApiError::forbidden());
    }

    let before_snapshot = serde_json::json!({
        "user_id": target_user_id,
        "email": existing.2,
        "employee_code": existing.3,
        "full_name": existing.4,
        "role": existing_role,
        "permission_flags": existing.6,
        "scoped_permissions": existing.7,
        "is_active": existing.8,
        "totp_enabled": existing.9,
    });

    let new_full_name = match req.full_name {
        Some(n) => validate_human_name(&n, "Họ tên nhân sự", 2, 120)?,
        None => existing.4,
    };

    let new_employee_code = match req.employee_code {
        Some(c) if !c.trim().is_empty() => Some(normalize_employee_code(&c)?),
        Some(_) => None,
        None => existing.3,
    };

    let new_role = req.role.unwrap_or(existing_role);
    let new_is_active = req.is_active.unwrap_or(existing.8);

    // Chống vượt `max_users` khi kích hoạt lại tài khoản đang bị vô hiệu hóa (`false -> true`)
    if !existing.8 && new_is_active {
        ensure_under_max_users(&mut tx, tenant_id, true).await?;
    }

    // Chống vô hiệu hóa hoặc hạ vai trò `LAB_ADMIN` hoạt động cuối cùng của Lab
    if existing_role == RoleCode::LabAdmin
        && existing.8
        && (new_role != RoleCode::LabAdmin || !new_is_active)
    {
        let (other_admins,): (i64,) = sqlx::query_as(
            r#"
            SELECT count(*)
            FROM public.users
            WHERE tenant_id = $1 AND role = 'LAB_ADMIN' AND is_active = true AND id <> $2
            "#,
        )
        .bind(tenant_id)
        .bind(target_user_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
        if other_admins == 0 {
            return Err(ApiError::validation(
                "Phòng xét nghiệm phải có ít nhất 1 tài khoản LAB_ADMIN đang hoạt động.",
            ));
        }
    }

    let final_flags: Vec<PermissionFlag> = match req.permission_flags {
        Some(flags) => flags,
        None if new_role == RoleCode::Viewer => Vec::new(),
        None => existing
            .6
            .iter()
            .filter_map(|s| PermissionFlag::from_code(s))
            .collect(),
    };
    let final_scoped: ScopedPermissions = match normalized_scoped_req {
        Some(sp) => sp,
        None if new_role == RoleCode::Viewer => ScopedPermissions::default(),
        None => serde_json::from_value(existing.7).unwrap_or_default(),
    };

    validate_viewer_permission_constraints(new_role, &final_flags, &final_scoped)?;

    let mut new_flags: Vec<String> = final_flags
        .iter()
        .map(|f| f.as_str().to_owned())
        .collect();
    new_flags.sort_unstable();
    new_flags.dedup();
    let new_scoped = serde_json::to_value(&final_scoped)
        .map_err(|_| ApiError::validation("Cấu trúc scoped_permissions không hợp lệ."))?;

    let updated: RawUserRow = sqlx::query_as(
        r#"
        UPDATE public.users
        SET
            full_name = $3,
            employee_code = $4,
            role = $5,
            permission_flags = $6,
            scoped_permissions = $7,
            is_active = $8
        WHERE id = $1 AND tenant_id = $2
        RETURNING
            id, tenant_id, email::text, employee_code, full_name, role,
            permission_flags, scoped_permissions, is_active, totp_enabled,
            failed_login_attempts, locked_until, created_at, updated_at
        "#,
    )
    .bind(target_user_id)
    .bind(tenant_id)
    .bind(&new_full_name)
    .bind(&new_employee_code)
    .bind(new_role.as_str())
    .bind(&new_flags)
    .bind(&new_scoped)
    .bind(new_is_active)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_db_write_err)?;

    let action = if existing.8 && !new_is_active {
        "USER_SOFT_LOCK"
    } else {
        "USER_UPDATE"
    };
    let audit_entry = AuditRecordInput {
        module_code: "MOD-017".to_owned(),
        action: action.to_owned(),
        is_high_risk: true,
        before_json: Some(before_snapshot),
        after_json: Some(serde_json::json!({
            "user_id": target_user_id,
            "email": updated.2,
            "employee_code": new_employee_code,
            "full_name": new_full_name,
            "role": new_role,
            "permission_flags": new_flags,
            "scoped_permissions": new_scoped,
            "is_active": new_is_active,
            "totp_enabled": updated.9,
        })),
        reason: None,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(map_user_row(updated)?))
}

// =============================================================================
// Handlers — Cấu hình Lab & Bảo mật
// =============================================================================

/// `GET /api/v1/system-admin/lab-settings` — Đọc thông tin & cấu hình bảo mật của Lab hiện tại.
async fn get_lab_settings(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<LabSettingsResponse>, ApiError> {
    require_lab_admin(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let resp = fetch_lab_settings(&mut tx, tenant_id).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(resp))
}

/// `PATCH /api/v1/system-admin/lab-settings` — Cập nhật tên Lab, chân trang SOP, bảo mật
/// (`auto_lock_minutes`, `require_2fa`, `quiet_hours`), và `logo_s3_key` (bắt buộc đúng prefix `{tenant_id}/`).
async fn update_lab_settings(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<UpdateLabSettingsRequest>,
) -> Result<ApiResponse<LabSettingsResponse>, ApiError> {
    require_lab_admin(&ctx)?;
    let ip_addr = extract_client_ip(&headers);

    if let Some(mins) = req.auto_lock_minutes
        && !(5..=120).contains(&mins)
    {
        return Err(ApiError::validation(
            "Thời gian tự động khóa màn hình (`auto_lock_minutes`) phải từ 5 đến 120 phút.",
        ));
    }

    if let Some(ref qh) = req.quiet_hours {
        validate_quiet_hours(qh)?;
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();

    if let Some(ref key) = req.logo_s3_key {
        validate_logo_s3_key(tenant_id, key)?;
    }

    let (current_name, current_settings): (String, serde_json::Value) = sqlx::query_as(
        r#"
        SELECT name, settings_json
        FROM public.tenants
        WHERE id = $1 AND deleted_at IS NULL
        FOR UPDATE
        "#,
    )
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy phòng xét nghiệm."))?;

    let before_snapshot = serde_json::json!({
        "tenant_id": tenant_id,
        "name": current_name,
        "settings_json": current_settings,
    });

    let new_name = match req.name {
        Some(n) => validate_human_name(&n, "Tên phòng xét nghiệm", 2, 200)?,
        None => current_name,
    };

    let mut settings_map = match current_settings {
        serde_json::Value::Object(m) => m,
        _ => serde_json::Map::new(),
    };

    if let Some(v) = req.hospital_name {
        let clean = validate_human_name(&v, "Tên bệnh viện", 0, 200)?;
        settings_map.insert("hospital_name".to_owned(), serde_json::Value::String(clean));
    }
    if let Some(v) = req.department_name {
        let clean = validate_human_name(&v, "Tên khoa", 0, 200)?;
        settings_map.insert("department_name".to_owned(), serde_json::Value::String(clean));
    }
    if let Some(v) = req.sop_footer {
        let clean = validate_human_name(&v, "Chân trang biểu mẫu SOP", 0, 300)?;
        settings_map.insert("sop_footer".to_owned(), serde_json::Value::String(clean));
    }
    if let Some(v) = req.logo_s3_key {
        settings_map.insert(
            "logo_s3_key".to_owned(),
            serde_json::Value::String(v.trim().to_owned()),
        );
    }
    if let Some(mins) = req.auto_lock_minutes {
        settings_map.insert("auto_lock_minutes".to_owned(), serde_json::json!(mins));
    }
    if let Some(r2fa) = req.require_2fa {
        settings_map.insert("require_2fa".to_owned(), serde_json::Value::Bool(r2fa));
    }
    if let Some(qh) = req.quiet_hours {
        let val = serde_json::to_value(qh).map_err(|_| ApiError::internal())?;
        settings_map.insert("quiet_hours".to_owned(), val);
    }

    let new_settings = serde_json::Value::Object(settings_map);

    sqlx::query(
        r#"
        UPDATE public.tenants
        SET name = $2, settings_json = $3
        WHERE id = $1
        "#,
    )
    .bind(tenant_id)
    .bind(&new_name)
    .bind(&new_settings)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "update_lab_settings: lỗi cập nhật public.tenants");
        ApiError::database_unavailable()
    })?;

    let audit_entry = AuditRecordInput {
        module_code: "MOD-017".to_owned(),
        action: "LAB_SETTINGS_UPDATE".to_owned(),
        is_high_risk: true,
        before_json: Some(before_snapshot),
        after_json: Some(serde_json::json!({
            "tenant_id": tenant_id,
            "name": new_name,
            "settings_json": new_settings,
        })),
        reason: None,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    let resp = fetch_lab_settings(&mut tx, tenant_id).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(resp))
}

async fn fetch_lab_settings(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
) -> Result<LabSettingsResponse, ApiError> {
    type Row = (
        Uuid,
        String,
        String,
        String,
        String,
        Option<DateTime<Utc>>,
        i32,
        i32,
        Vec<String>,
        serde_json::Value,
        DateTime<Utc>,
    );

    let r: Row = sqlx::query_as(
        r#"
        SELECT id, code, name, status, plan_code, expires_at,
               max_users, storage_quota_gb, enabled_modules, settings_json, updated_at
        FROM public.tenants
        WHERE id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy phòng xét nghiệm."))?;

    let status = LabStatus::from_code(&r.3).unwrap_or(LabStatus::Pending);
    Ok(LabSettingsResponse {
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
        settings_json: r.9,
        updated_at: r.10,
    })
}

async fn ensure_under_max_users(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    for_update: bool,
) -> Result<(), ApiError> {
    let sql = if for_update {
        "SELECT max_users FROM public.tenants WHERE id = $1 FOR UPDATE"
    } else {
        "SELECT max_users FROM public.tenants WHERE id = $1"
    };
    let (max_users,): (i32,) = sqlx::query_as(sql)
        .bind(tenant_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    let (current_count,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM public.users WHERE tenant_id = $1 AND is_active = true",
    )
    .bind(tenant_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    if current_count >= i64::from(max_users) {
        return Err(ApiError::validation(
            "Phòng xét nghiệm đã đạt giới hạn tối đa số tài khoản hoạt động (max_users).",
        ));
    }
    Ok(())
}

fn validate_and_normalize_scoped_permissions(
    mut sp: ScopedPermissions,
) -> Result<ScopedPermissions, ApiError> {
    for &ch in &sp.iso2429_chapters {
        if !(1..=12).contains(&ch) {
            return Err(ApiError::validation(
                "Các ngăn chương 2429-BYT (`iso2429_chapters`) chỉ nằm trong khoảng 1..=12.",
            ));
        }
    }
    sp.iso2429_chapters.sort_unstable();
    sp.iso2429_chapters.dedup();

    for m in &sp.knowledge_mods {
        if !ALLOWED_KNOWLEDGE_MODS.contains(&m.as_str()) {
            return Err(ApiError::validation(format!(
                "Mã phân hệ tri thức `{m}` không hợp lệ (chỉ hỗ trợ MOD-005..MOD-010)."
            )));
        }
    }
    sp.knowledge_mods.sort();
    sp.knowledge_mods.dedup();
    Ok(sp)
}

fn validate_viewer_permission_constraints(
    role: RoleCode,
    flags: &[PermissionFlag],
    scoped: &ScopedPermissions,
) -> Result<(), ApiError> {
    if role == RoleCode::Viewer
        && (!flags.is_empty()
            || !scoped.iso2429_chapters.is_empty()
            || !scoped.knowledge_mods.is_empty()
            || scoped.documents_editor)
    {
        return Err(ApiError::validation(
            "Vai trò chỉ đọc (VIEWER) không được cấp cờ quyền nhạy cảm hoặc quyền soạn thảo phạm vi.",
        ));
    }
    Ok(())
}

fn validate_logo_s3_key(tenant_id: Uuid, raw: &str) -> Result<(), ApiError> {
    let key = raw.trim();
    if key.is_empty() {
        return Ok(());
    }
    if key.len() > 512 || vietqora_storage::validate_tenant_s3_key(tenant_id, key).is_err() {
        return Err(ApiError::validation(
            "Đường dẫn `logo_s3_key` không hợp lệ (bắt buộc thuộc tiền tố `{tenant_id}/...` và không chứa ký tự đi ngược thư mục).",
        ));
    }
    Ok(())
}

fn validate_quiet_hours(qh: &QuietHoursConfig) -> Result<(), ApiError> {
    for val in [qh.start.as_deref(), qh.end.as_deref()].into_iter().flatten() {
        if !is_valid_hhmm(val) {
            return Err(ApiError::validation(
                "Giờ yên tĩnh (`quiet_hours.start` / `end`) phải theo định dạng HH:MM (00:00–23:59).",
            ));
        }
    }
    Ok(())
}

fn is_valid_hhmm(s: &str) -> bool {
    let Some((h_str, m_str)) = s.split_once(':') else {
        return false;
    };
    if h_str.len() != 2 || m_str.len() != 2 {
        return false;
    }
    matches!(
        (h_str.parse::<u8>(), m_str.parse::<u8>()),
        (Ok(h), Ok(m)) if h < 24 && m < 60
    )
}

fn map_db_write_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        if db_err.code().as_deref() == Some("23505") {
            return ApiError::conflict(
                "Email hoặc Mã nhân viên đã tồn tại trong phòng xét nghiệm.",
            );
        }
        if db_err.code().as_deref() == Some("42501") {
            return ApiError::forbidden();
        }
    }
    tracing::error!(error = %err, "mod017_admin: lỗi ghi CSDL");
    ApiError::database_unavailable()
}
