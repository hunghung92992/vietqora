//! Vòng đời Scoped Bot Token cho Quản trị Lab (`LAB_ADMIN` tạo/xem/thu hồi; `SUPER_ADMIN` vào Lab xem/thu hồi).
//! - `GET/POST /api/v1/assistant/im/tokens`, `POST /api/v1/assistant/im/tokens/{id}/revoke`

use axum::extract::{DefaultBodyLimit, Extension, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

use crate::auth::require_lab_admin;
use crate::routes::auth::extract_client_ip;
use crate::routes::mod014_equipment::ensure_lab_read_access;
use crate::state::AppState;

use super::dto::{
    CreateImBotTokenRequest, CreateImBotTokenResponse, ImBotTokenItem, ImBotTokenRow,
};
use super::im_auth::generate_im_bot_token;
use super::pii_guard::contains_any_pii;
use super::quota::db_unavailable;

const MAX_TOKEN_BODY_BYTES: usize = 4 * 1024;
const MAX_LABEL_CHARS: usize = 120;
const MAX_TOKENS_LIST: i64 = 100;
const MAX_ACTIVE_TOKENS: i64 = 20;
const MAX_EXPIRY_DAYS: i64 = 365;
const ALLOWED_CHANNELS: [&str; 5] = ["IM", "TELEGRAM", "ZALO", "DISCORD", "MCP"];

pub fn router() -> Router<AppState> {
    let lim = DefaultBodyLimit::max(MAX_TOKEN_BODY_BYTES);
    Router::new()
        .route(
            "/api/v1/assistant/im/tokens",
            get(list_tokens).post(create_token).layer(lim),
        )
        .route(
            "/api/v1/assistant/im/tokens/{id}/revoke",
            post(revoke_token).layer(lim),
        )
}

fn no_store<R: IntoResponse>(inner: R) -> Response {
    let mut resp = inner.into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

async fn list_tokens(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<Response, ApiError> {
    ensure_lab_read_access(&ctx)?;
    require_lab_admin(&ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    let rows: Vec<ImBotTokenRow> = sqlx::query_as(
        "SELECT id, label, channel_hint, token_prefix, status, \
                expires_at, last_used_at, revoked_at, created_at \
         FROM public.ai_im_bot_tokens WHERE tenant_id = $1 \
         ORDER BY CASE WHEN status = 'ACTIVE' THEN 0 ELSE 1 END, created_at DESC, id DESC LIMIT $2",
    )
    .bind(ctx.tenant_id)
    .bind(MAX_TOKENS_LIST)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("list_im_bot_tokens", e))?;
    let _ = tx.rollback().await;
    let items: Vec<ImBotTokenItem> = rows.into_iter().map(ImBotTokenItem::from).collect();
    Ok(no_store(ApiResponse::ok(items)))
}

async fn create_token(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateImBotTokenRequest>,
) -> Result<Response, ApiError> {
    ensure_lab_read_access(&ctx)?;
    require_lab_admin(&ctx)?;
    ctx.ensure_lab_active()?;
    let (label, channel_hint, expires_at) = parse_create_input(req)?;
    let generated = generate_im_bot_token()?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let active_cnt: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM public.ai_im_bot_tokens WHERE tenant_id = $1 AND status = 'ACTIVE'",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("count_active_im_bot_tokens", e))?;
    if active_cnt >= MAX_ACTIVE_TOKENS {
        return Err(ApiError::validation(format!(
            "Mỗi Lab tối đa {MAX_ACTIVE_TOKENS} bot token đang hoạt động; hãy thu hồi token cũ trước."
        )));
    }
    let row: ImBotTokenRow = sqlx::query_as(
        "INSERT INTO public.ai_im_bot_tokens \
           (id, tenant_id, label, channel_hint, token_prefix, token_hash, status, expires_at, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, 'ACTIVE', $7, $8) \
         RETURNING id, label, channel_hint, token_prefix, status, \
                   expires_at, last_used_at, revoked_at, created_at",
    )
    .bind(Uuid::new_v4())
    .bind(ctx.tenant_id)
    .bind(&label)
    .bind(&channel_hint)
    .bind(&generated.token_prefix)
    .bind(&generated.token_hash)
    .bind(expires_at)
    .bind(ctx.user_id)
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|e| map_write_error("create_im_bot_token", e))?;

    let item = ImBotTokenItem::from(row);
    let after = json!({
        "bot_key_id": item.id, "label": item.label, "channel_hint": item.channel_hint,
        "prefix": item.token_prefix, "expires_at": item.expires_at,
    });
    write_token_audit(&mut tx, &headers, "CREATE_IM_BOT_TOKEN", None, after).await?;
    tx.commit().await?;
    Ok(no_store((
        StatusCode::CREATED,
        ApiResponse::ok(CreateImBotTokenResponse {
            token: item,
            raw_token: generated.raw_token,
        }),
    )))
}

async fn revoke_token(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(token_id): Path<Uuid>,
) -> Result<Response, ApiError> {
    ensure_lab_read_access(&ctx)?;
    require_lab_admin(&ctx)?;
    ctx.ensure_lab_active()?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let row: Option<(String, String, String, Option<DateTime<Utc>>)> = sqlx::query_as(
        "UPDATE public.ai_im_bot_tokens \
         SET status = 'REVOKED', revoked_by = $3, revoked_at = now() \
         WHERE id = $1 AND tenant_id = $2 AND status = 'ACTIVE' \
         RETURNING label, channel_hint, token_prefix, revoked_at",
    )
    .bind(token_id)
    .bind(ctx.tenant_id)
    .bind(ctx.user_id)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| map_write_error("revoke_im_bot_token", e))?;

    let Some((label, channel, prefix, revoked_at)) = row else {
        return Err(ApiError::not_found(
            "Không tìm thấy bot token đang hoạt động để thu hồi.",
        ));
    };
    let before = Some(json!({ "bot_key_id": token_id, "status": "ACTIVE" }));
    let after = json!({
        "bot_key_id": token_id, "label": label, "channel_hint": channel,
        "prefix": prefix, "status": "REVOKED",
    });
    write_token_audit(&mut tx, &headers, "REVOKE_IM_BOT_TOKEN", before, after).await?;
    tx.commit().await?;
    Ok(no_store(ApiResponse::ok(json!({
        "revoked": true, "id": token_id, "revoked_at": revoked_at.map(|ts| ts.to_rfc3339()),
    }))))
}

fn parse_create_input(
    req: CreateImBotTokenRequest,
) -> Result<(String, String, Option<DateTime<Utc>>), ApiError> {
    let label = req.label.trim();
    if label.is_empty()
        || label.chars().count() > MAX_LABEL_CHARS
        || label.chars().any(char::is_control)
    {
        return Err(ApiError::validation(format!(
            "Nhãn bot token dài 1..={MAX_LABEL_CHARS} ký tự và không chứa ký tự điều khiển."
        )));
    }
    if contains_any_pii(label) {
        return Err(ApiError::pii_rejected(
            "Từ chối nhãn bot token nghi ngờ chứa PII (Zero-PII).",
        ));
    }
    let channel_hint = match req.channel_hint.as_deref().map(str::trim) {
        None | Some("") => "IM".to_owned(),
        Some(raw) => {
            let up = raw.to_ascii_uppercase();
            if !ALLOWED_CHANNELS.contains(&up.as_str()) {
                return Err(ApiError::validation(
                    "channel_hint phải là IM, TELEGRAM, ZALO, DISCORD hoặc MCP.",
                ));
            }
            up
        }
    };
    let expires_at = match req.expires_in_days {
        None => None,
        Some(d) if (1..=MAX_EXPIRY_DAYS).contains(&d) => Some(Utc::now() + Duration::days(d)),
        Some(_) => {
            return Err(ApiError::validation(format!(
                "expires_in_days phải trong 1..={MAX_EXPIRY_DAYS}."
            )));
        }
    };
    Ok((label.to_owned(), channel_hint, expires_at))
}

async fn write_token_audit(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    action: &str,
    before_json: Option<Value>,
    after_json: Value,
) -> Result<(), ApiError> {
    let entry = AuditRecordInput {
        module_code: "MOD-AI".into(),
        action: action.into(),
        is_high_risk: true,
        before_json,
        after_json: Some(after_json),
        reason: None,
        ip_addr: extract_client_ip(headers),
        created_at: Utc::now(),
    };
    append_audit_log(tx, &entry).await?;
    Ok(())
}

fn map_write_error(op: &'static str, err: sqlx::Error) -> ApiError {
    if let Some(db) = err.as_database_error()
        && let Some(code) = db.code()
    {
        if code == "42501" {
            return ApiError::forbidden();
        }
        if code == "23514" {
            return if db.constraint() == Some("ai_im_bot_tokens_zero_pii_check") {
                ApiError::pii_rejected("Nhãn bot token vi phạm quy định Zero-PII.")
            } else {
                ApiError::validation("Dữ liệu bot token không hợp lệ.")
            };
        }
        if code == "23503" {
            return ApiError::validation("Tài khoản tạo token phải thuộc trực tiếp Lab hiện tại.");
        }
    }
    db_unavailable(op, err)
}
