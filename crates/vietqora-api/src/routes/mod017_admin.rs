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
    AccountTier, ApiError, ApiResponse, AuditRecordInput, ErrorCode, LabStatus, PageAccessLevel,
    PermissionFlag, RoleCode, ScopedPermissions, TenantContext, is_valid_page_key,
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
    pub organization_name: Option<String>,
    pub logo_s3_key: Option<String>,
    pub logo_url: Option<String>,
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

/// Phân biệt trường JSON bị bỏ qua (`None`) với trường được gửi rõ ràng là `null` (`Some(None)`)
/// hoặc chuỗi (`Some(Some(s))`), giúp xóa `logo_s3_key` an toàn qua cả `null` lẫn `""`.
fn deserialize_optional_nullable_string<'de, D>(
    deserializer: D,
) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

#[derive(Debug, Deserialize)]
pub struct UpdateLabSettingsRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub organization_name: Option<String>,
    #[serde(default)]
    pub hospital_name: Option<String>,
    #[serde(default)]
    pub department_name: Option<String>,
    #[serde(default)]
    pub sop_footer: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_nullable_string")]
    pub logo_s3_key: Option<Option<String>>,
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
    let permission_flags =
        r.6.iter()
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

    let mut normalized_scoped = validate_and_normalize_scoped_permissions(req.scoped_permissions)?;
    if req.role == RoleCode::Viewer {
        normalized_scoped.validation_guide_editor = false;
    }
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
    let mut final_scoped: ScopedPermissions = match normalized_scoped_req {
        Some(sp) => sp,
        None if new_role == RoleCode::Viewer => ScopedPermissions::default(),
        None => serde_json::from_value(existing.7).unwrap_or_default(),
    };
    if new_role == RoleCode::Viewer {
        final_scoped.validation_guide_editor = false;
    }

    validate_viewer_permission_constraints(new_role, &final_flags, &final_scoped)?;

    let mut new_flags: Vec<String> = final_flags.iter().map(|f| f.as_str().to_owned()).collect();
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

    let resp = fetch_lab_settings(&state, &mut tx, tenant_id).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(resp))
}

/// `PATCH /api/v1/system-admin/lab-settings` — Cập nhật tên cơ quan, tên Lab, chân trang SOP, bảo mật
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

    // Chuẩn hóa và kiểm định `logo_s3_key` (chặn chéo Lab, staging, path traversal, SVG/non-image)
    let normalized_logo_update: Option<Option<String>> = match req.logo_s3_key {
        None => None,
        Some(None) => Some(None),
        Some(Some(raw)) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Some(None)
            } else {
                validate_logo_s3_key(tenant_id, trimmed)?;
                // Bắt buộc logo đã đi qua quy trình 2 bước `presign -> commit` của đúng Lab (`MOD-017`, `LAB_LOGO`),
                // chặn gắn đường dẫn tùy ý chưa xác minh SHA-256 hoặc kéo tệp bằng chứng từ phân hệ khác.
                let ev_row: Option<(String, String, String, Option<String>, i64)> = sqlx::query_as(
                    r#"
                    SELECT status, mime_type, owner_module, slot_code, file_size_bytes
                    FROM public.evidence_files
                    WHERE tenant_id = $1 AND s3_key = $2
                    "#,
                )
                .bind(tenant_id)
                .bind(trimmed)
                .fetch_optional(tx.tx_mut().as_mut())
                .await
                .map_err(|_| ApiError::database_unavailable())?;

                let Some((ev_status, ev_mime, ev_module, ev_slot, ev_size_bytes)) = ev_row else {
                    return Err(ApiError::validation(
                        "Tệp logo chưa tồn tại trong Kho bằng chứng đã xác nhận của Lab. Vui lòng tải lên qua quy trình presign/commit.",
                    ));
                };
                if ev_status != "COMMITTED" {
                    return Err(ApiError::validation(
                        "Tệp logo chưa hoàn tất xác nhận toàn vẹn SHA-256 (COMMITTED).",
                    ));
                }
                if ev_module != "MOD-017"
                    || !ev_slot
                        .as_deref()
                        .is_some_and(|s| s.eq_ignore_ascii_case("LAB_LOGO"))
                {
                    return Err(ApiError::validation(
                        "Tệp được chọn không phải là ảnh Logo cơ quan thuộc phân hệ MOD-017 (slot_code = LAB_LOGO).",
                    ));
                }
                if !vietqora_storage::is_allowed_logo_mime(&ev_mime) {
                    return Err(ApiError::validation(
                        "Logo cơ quan chỉ hỗ trợ ảnh PNG, JPEG hoặc WebP.",
                    ));
                }
                if ev_size_bytes <= 0
                    || (ev_size_bytes as u64) > vietqora_storage::MAX_LOGO_FILE_SIZE_BYTES
                {
                    return Err(ApiError::validation(
                        "Dung lượng logo cơ quan vượt quá giới hạn tối đa 2 MB.",
                    ));
                }
                Some(Some(trimmed.to_owned()))
            }
        }
    };

    type CurrentSettingsRow = (String, Option<String>, Option<String>, serde_json::Value);
    let (current_name, current_org_name, current_logo_key, current_settings): CurrentSettingsRow =
        sqlx::query_as(
            r#"
            SELECT name, organization_name, logo_s3_key, settings_json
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
        "organization_name": current_org_name,
        "logo_s3_key": current_logo_key,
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

    // Đồng bộ `organization_name` (cột chuẩn hóa) với `settings_json.hospital_name` (tương thích ngược)
    let incoming_org = req.organization_name.or(req.hospital_name);
    let new_org_name = match incoming_org {
        Some(v) => {
            let clean = validate_human_name(&v, "Tên cơ quan / Bệnh viện", 0, 200)?;
            if clean.is_empty() {
                settings_map.remove("hospital_name");
                None
            } else {
                settings_map.insert(
                    "hospital_name".to_owned(),
                    serde_json::Value::String(clean.clone()),
                );
                Some(clean)
            }
        }
        None => current_org_name,
    };

    if let Some(v) = req.department_name {
        let clean = validate_human_name(&v, "Tên khoa", 0, 200)?;
        settings_map.insert(
            "department_name".to_owned(),
            serde_json::Value::String(clean),
        );
    }
    if let Some(v) = req.sop_footer {
        let clean = validate_human_name(&v, "Chân trang biểu mẫu SOP", 0, 300)?;
        settings_map.insert("sop_footer".to_owned(), serde_json::Value::String(clean));
    }

    let new_logo_key = match normalized_logo_update {
        Some(Some(key)) => {
            settings_map.insert(
                "logo_s3_key".to_owned(),
                serde_json::Value::String(key.clone()),
            );
            Some(key)
        }
        Some(None) => {
            settings_map.remove("logo_s3_key");
            None
        }
        None => current_logo_key,
    };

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
        SET name = $2, organization_name = $3, logo_s3_key = $4, settings_json = $5
        WHERE id = $1
        "#,
    )
    .bind(tenant_id)
    .bind(&new_name)
    .bind(&new_org_name)
    .bind(&new_logo_key)
    .bind(&new_settings)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(db_err) = &e
            && matches!(db_err.code().as_deref(), Some("23514" | "22021"))
        {
            return ApiError::validation(
                "Dữ liệu cấu hình Lab không hợp lệ theo ràng buộc toàn vẹn cơ sở dữ liệu.",
            );
        }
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
            "organization_name": new_org_name,
            "logo_s3_key": new_logo_key,
            "settings_json": new_settings,
        })),
        reason: None,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    let resp = fetch_lab_settings(&state, &mut tx, tenant_id).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(resp))
}

async fn fetch_lab_settings(
    state: &AppState,
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
) -> Result<LabSettingsResponse, ApiError> {
    type Row = (
        Uuid,
        String,
        String,
        Option<String>,
        Option<String>,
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
        SELECT id, code, name, organization_name, logo_s3_key, status, plan_code, expires_at,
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

    let status = LabStatus::from_code(&r.5).unwrap_or(LabStatus::Pending);
    let organization_name = resolve_organization_name(r.3, &r.11);
    let logo_s3_key = resolve_logo_s3_key(r.4, &r.11);
    let logo_url = build_safe_logo_url(state, r.0, logo_s3_key.as_deref());

    Ok(LabSettingsResponse {
        id: r.0,
        code: r.1,
        name: r.2,
        organization_name,
        logo_s3_key,
        logo_url,
        status,
        lab_code: status.lab_code(),
        plan_code: r.6,
        expires_at: r.7,
        max_users: r.8,
        storage_quota_gb: r.9,
        enabled_modules: r.10,
        settings_json: r.11,
        updated_at: r.12,
    })
}

pub(crate) fn resolve_organization_name(
    column_val: Option<String>,
    settings_json: &serde_json::Value,
) -> Option<String> {
    if let Some(val) = column_val {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_owned());
        }
    }
    settings_json
        .get("hospital_name")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub(crate) fn resolve_logo_s3_key(
    column_val: Option<String>,
    settings_json: &serde_json::Value,
) -> Option<String> {
    if let Some(val) = column_val {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_owned());
        }
    }
    settings_json
        .get("logo_s3_key")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Sinh Presigned GET URL ngắn hạn cho ảnh logo cơ quan của Lab.
/// - Cưỡng chế kiểm định prefix `{tenant_id}/`, chặn staging/traversal/SVG trước khi ký.
/// - Nếu Storage chưa cấu hình hoặc tạm không khả dụng, chỉ ghi `warn` và trả `None` để không bao giờ làm hỏng `/api/v1/me`.
pub(crate) fn build_safe_logo_url(
    state: &AppState,
    tenant_id: Uuid,
    logo_s3_key: Option<&str>,
) -> Option<String> {
    let key = logo_s3_key.map(str::trim).filter(|s| !s.is_empty())?;
    if let Err(err) = vietqora_storage::validate_tenant_logo_s3_key(tenant_id, key) {
        tracing::warn!(
            %tenant_id,
            error = %err,
            "Bỏ qua ký logo_url do logo_s3_key không vượt qua kiểm định an toàn"
        );
        return None;
    }
    let storage = state.storage.as_ref()?;
    match storage.presign_inline_get(key, vietqora_storage::DEFAULT_LOGO_GET_TTL_SECS) {
        Ok((url, _)) => Some(url),
        Err(err) => {
            tracing::warn!(
                %tenant_id,
                error = %err,
                "Không thể ký Presigned GET URL cho logo cơ quan; trả logo_url = null để giữ ổn định /me"
            );
            None
        }
    }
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

    for &dr in &sp.hiv_drawers {
        if !(1..=8).contains(&dr) {
            return Err(ApiError::validation(
                "Các ngăn Tủ hồ sơ HIV (`hiv_drawers`) chỉ nằm trong khoảng 1..=8.",
            ));
        }
    }
    sp.hiv_drawers.sort_unstable();
    sp.hiv_drawers.dedup();

    for m in &sp.knowledge_mods {
        if !ALLOWED_KNOWLEDGE_MODS.contains(&m.as_str()) {
            return Err(ApiError::validation(format!(
                "Mã phân hệ tri thức `{m}` không hợp lệ (chỉ hỗ trợ MOD-005..MOD-010)."
            )));
        }
    }
    sp.knowledge_mods.sort();
    sp.knowledge_mods.dedup();

    for page_key in sp.page_permissions.keys() {
        if !is_valid_page_key(page_key) {
            return Err(ApiError::validation(format!(
                "Mã trang phân quyền `{page_key}` không hợp lệ."
            )));
        }
    }
    Ok(sp)
}

fn validate_viewer_permission_constraints(
    role: RoleCode,
    flags: &[PermissionFlag],
    scoped: &ScopedPermissions,
) -> Result<(), ApiError> {
    if role == RoleCode::Viewer {
        if !flags.is_empty()
            || !scoped.iso2429_chapters.is_empty()
            || !scoped.hiv_drawers.is_empty()
            || !scoped.knowledge_mods.is_empty()
            || scoped.documents_editor
            || scoped.validation_guide_editor
        {
            return Err(ApiError::validation(
                "Vai trò chỉ đọc (VIEWER) không được cấp cờ quyền nhạy cảm hoặc quyền soạn thảo phạm vi.",
            ));
        }
        if scoped
            .page_permissions
            .values()
            .any(|&level| level == PageAccessLevel::Edit)
        {
            return Err(ApiError::validation(
                "Vai trò chỉ đọc (VIEWER) chỉ được cấu hình mức Ẩn (NONE) hoặc Chỉ xem (VIEW), không được cấp Xem & Sửa (EDIT).",
            ));
        }
    }
    Ok(())
}

fn validate_logo_s3_key(tenant_id: Uuid, raw: &str) -> Result<(), ApiError> {
    let key = raw.trim();
    if key.is_empty() {
        return Ok(());
    }
    if vietqora_storage::validate_tenant_logo_s3_key(tenant_id, key).is_err() {
        return Err(ApiError::validation(
            "Đường dẫn `logo_s3_key` không hợp lệ (bắt buộc thuộc `{tenant_id}/...`, không trỏ tới `_staging/` và chỉ chấp nhận ảnh PNG/JPEG/WebP).",
        ));
    }
    Ok(())
}

fn validate_quiet_hours(qh: &QuietHoursConfig) -> Result<(), ApiError> {
    for val in [qh.start.as_deref(), qh.end.as_deref()]
        .into_iter()
        .flatten()
    {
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
