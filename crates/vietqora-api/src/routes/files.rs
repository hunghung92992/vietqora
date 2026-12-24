//! API Tệp bằng chứng 2 bước (`POST /files/presign` → PUT S3 staging → `POST /files/commit`
//! thăng hạng sang key đích bất biến) và cấp liên kết tải xuống riêng tư (`GET /files/{id}/download-url`).
//!
//! Quy tắc bảo mật bắt buộc (`WEB_SPEC.md v3.0-RS §4.3`, `IMPLEMENTATION_PLAN.md §3.2`):
//! - Khóa 2 lớp `VIEWER` (`403 Forbidden`) + kiểm tra `scoped_permissions` cho `DOCUMENTS`, `MOD-004`, `MOD-005..010`,
//!   `MOD-013`, `MOD-017` và danh sách `tenants.enabled_modules`.
//! - Client CHỈ nhận Presigned PUT URL (khóa `Content-Type`, TTL 120s) vào staging key
//!   `{tenant_id}/_staging/{file_id}_{safe_name}`. Sau khi server stream xác minh kích thước, `Content-Type`,
//!   magic bytes và `SHA-256`, server tự `CopyObject` sang key đích bất biến
//!   `{tenant_id}/{owner_module}/{owner_id}/{file_id}_{safe_name}` rồi xóa staging key.
//!   Nhờ đó `upload_url` cũ không bao giờ ghi đè được tệp đã `COMMITTED`.
//! - Chống race condition double-commit (`FOR UPDATE` kiểm `PENDING_UPLOAD` trước khi kiểm quota),
//!   chỉ xóa tệp staging khi xóa nguyên tử được bản ghi `PENDING_UPLOAD` (không bao giờ xóa tệp đã `COMMITTED`).

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{
    ApiError, ApiResponse, AuditRecordInput, ErrorCode, EvidenceFileStatus, PermissionFlag,
    RoleCode, TenantContext,
};
use vietqora_storage::{
    CommitUploadRequest, CommitUploadResponse, DownloadUrlResponse, MAX_FILE_SIZE_BYTES,
    MAX_LOGO_FILE_SIZE_BYTES, ObjectHead, PresignUploadRequest, PresignUploadResponse,
    StorageClient, build_staging_s3_key, build_tenant_s3_key, build_verifying_s3_key,
    is_allowed_logo_mime, is_allowed_validation_video_mime, validate_file_extension_for_mime,
    validate_file_size, validate_mime_type, validate_owner_module, validate_sha256_hex,
    validate_tenant_s3_key,
};

use crate::auth::{
    require_documents_edit, require_flag, require_hiv_drawer_edit, require_iso2429_chapter_edit,
    require_knowledge_mod_edit, require_lab_admin, require_validation_guide_edit, require_write,
};
use crate::routes::auth::extract_client_ip;
use crate::routes::mod011_capa::ensure_capa_zero_pii_text;
use crate::state::AppState;

const BYTES_PER_GIB: u128 = 1024 * 1024 * 1024;
const MAX_SLOT_CODE_LEN: usize = 64;
const PENDING_UPLOAD_MAX_AGE_MINS: i64 = 15;
const LAB_LOGO_SLOT_CODE: &str = "LAB_LOGO";
const EQA_EVIDENCE_SLOTS: [&str; 4] = [
    "NOTICE_GUIDANCE",
    "PHASE_A_SUBMISSION",
    "PHASE_B_PEER_REPORT",
    "REVIEW_FORM_CORRECTION_EVIDENCE",
];

fn validate_lab_logo_upload_constraints(
    owner_module: &str,
    slot_code: Option<&str>,
    mime_type: &str,
    file_size_bytes: u64,
) -> Result<(), ApiError> {
    if owner_module == "MOD-017"
        && slot_code.is_some_and(|s| s.eq_ignore_ascii_case(LAB_LOGO_SLOT_CODE))
    {
        if !is_allowed_logo_mime(mime_type) {
            return Err(ApiError::validation(
                "Logo cơ quan chỉ hỗ trợ ảnh PNG, JPEG hoặc WebP (tuyệt đối không chấp nhận SVG/HTML).",
            ));
        }
        if file_size_bytes > MAX_LOGO_FILE_SIZE_BYTES {
            return Err(ApiError::validation(
                "Dung lượng logo cơ quan không được vượt quá 2 MB.",
            ));
        }
    }
    Ok(())
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/files", get(list_committed_files))
        .route("/api/v1/files/presign", post(presign_upload))
        .route("/api/v1/files/commit", post(commit_upload))
        .route("/api/v1/files/{id}/download-url", get(get_download_url))
}

#[derive(Debug, Deserialize)]
pub struct ListEvidenceFilesQuery {
    pub owner_module: String,
    pub owner_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct EvidenceFileSummary {
    pub id: Uuid,
    pub owner_module: String,
    pub owner_id: Uuid,
    pub slot_code: Option<String>,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub sha256: String,
    pub uploaded_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct EvidenceFilesListResponse {
    pub items: Vec<EvidenceFileSummary>,
    pub total: usize,
}

/// `GET /api/v1/files?owner_module=MOD-014&owner_id=<uuid>` — Danh sách tệp bằng chứng đã `COMMITTED`
/// thuộc đúng Lab hiện tại (`TenantTx` RLS), kiểm `enabled_modules` và khóa đọc `DOCUMENTS` chỉ cho bản `ACTIVE`
/// với người dùng không có quyền biên tập tài liệu (`VIEWER`/Cấp 2).
async fn list_committed_files(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListEvidenceFilesQuery>,
) -> Result<ApiResponse<EvidenceFilesListResponse>, ApiError> {
    ctx.ensure_user_active()?;
    if ctx.role != RoleCode::SuperAdmin {
        ctx.ensure_lab_active()?;
    }

    let owner_module = validate_owner_module(&query.owner_module)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();

    ensure_module_enabled_for_read(&mut tx, tenant_id, &owner_module).await?;
    ensure_document_read_access(
        &mut tx,
        &ctx,
        tenant_id,
        &owner_module,
        query.owner_id,
        None,
    )
    .await?;

    type FileRow = (
        Uuid,
        String,
        Uuid,
        Option<String>,
        String,
        String,
        i64,
        String,
        DateTime<Utc>,
    );
    let rows: Vec<FileRow> = sqlx::query_as(
        r#"
        SELECT id, owner_module, owner_id, slot_code, file_name, mime_type,
               file_size_bytes, sha256, uploaded_at
        FROM public.evidence_files
        WHERE tenant_id = $1
          AND owner_module = $2
          AND owner_id = $3
          AND status = 'COMMITTED'
        ORDER BY uploaded_at DESC
        LIMIT 200
        "#,
    )
    .bind(tenant_id)
    .bind(&owner_module)
    .bind(query.owner_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "list_committed_files: lỗi đọc evidence_files");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let items: Vec<EvidenceFileSummary> = rows
        .into_iter()
        .map(|r| EvidenceFileSummary {
            id: r.0,
            owner_module: r.1,
            owner_id: r.2,
            slot_code: r.3,
            file_name: r.4,
            mime_type: r.5,
            file_size_bytes: r.6,
            sha256: r.7,
            uploaded_at: r.8,
        })
        .collect();
    let total = items.len();

    Ok(ApiResponse::ok(EvidenceFilesListResponse { items, total }))
}

async fn ensure_module_enabled_for_read(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    owner_module: &str,
) -> Result<(), ApiError> {
    let enabled_modules: Option<Vec<String>> = sqlx::query_scalar(
        "SELECT enabled_modules FROM public.tenants WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "ensure_module_enabled_for_read: lỗi đọc tenants");
        ApiError::database_unavailable()
    })?;

    let Some(mods) = enabled_modules else {
        return Err(ApiError::not_found("Không tìm thấy phòng xét nghiệm."));
    };
    if !module_is_enabled_for_tenant(&mods, owner_module) {
        return Err(ApiError::forbidden());
    }
    Ok(())
}

async fn ensure_document_read_access(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    tenant_id: Uuid,
    owner_module: &str,
    owner_id: Uuid,
    s3_key: Option<&str>,
) -> Result<(), ApiError> {
    if owner_module == "DOCUMENTS" && !ctx.can_edit_documents() {
        let is_active_doc: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM public.sop_documents d
                WHERE d.tenant_id = $1
                  AND d.status = 'ACTIVE'
                  AND (
                      d.id = $2
                      OR d.s3_key = COALESCE(
                          $3,
                          (
                              SELECT ef.s3_key
                              FROM public.evidence_files ef
                              WHERE ef.tenant_id = $1
                                AND ef.owner_module = 'DOCUMENTS'
                                AND ef.owner_id = $2
                                AND ef.status = 'COMMITTED'
                              ORDER BY ef.uploaded_at DESC
                              LIMIT 1
                          )
                      )
                  )
            )
            "#,
        )
        .bind(tenant_id)
        .bind(owner_id)
        .bind(s3_key)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %tenant_id, %owner_id, "ensure_document_read_access: lỗi kiểm sop_documents");
            ApiError::database_unavailable()
        })?;
        if !is_active_doc {
            return Err(ApiError::forbidden());
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn ensure_owner_exists_for_upload(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    ctx: &TenantContext,
    owner_module: &str,
    owner_id: Uuid,
    evidence_s3_key: Option<&str>,
    slot_code: Option<&str>,
    mime_type: &str,
) -> Result<(), ApiError> {
    match owner_module {
        "MOD-001" | "MOD-016" | "MOD-015" | "MOD-013" | "MOD-003" | "MOD-003-CAT" => {
            return Err(ApiError::validation(
                "Phân hệ này không hỗ trợ tải bằng chứng trực tiếp.",
            ));
        }
        "MOD-017" if owner_id != tenant_id => {
            return Err(ApiError::not_found(
                "Không tìm thấy phòng xét nghiệm tương ứng với tệp bằng chứng.",
            ));
        }
        "DOCUMENTS" => {
            let status: Option<String> = sqlx::query_scalar(
                "SELECT status FROM public.sop_documents WHERE tenant_id = $1 AND (id = $2 OR s3_key = $3) FOR SHARE",
            )
            .bind(tenant_id)
            .bind(owner_id)
            .bind(evidence_s3_key)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(|e| {
                tracing::error!(error = %e, %tenant_id, %owner_id, "ensure_owner_exists_for_upload: lỗi kiểm DOCUMENTS owner");
                ApiError::database_unavailable()
            })?;
            match status.as_deref() {
                None if owner_id != tenant_id => {
                    return Err(ApiError::not_found(
                        "Không tìm thấy tài liệu SOP tương ứng trong phòng xét nghiệm.",
                    ));
                }
                Some("ACTIVE" | "OBSOLETE") => {
                    return Err(ApiError::record_locked(
                        "Tài liệu SOP đã ban hành, không thể tải thêm tệp.",
                    ));
                }
                _ => {}
            }
        }
        "MOD-004" if owner_id != tenant_id => {
            let status: Option<String> = sqlx::query_scalar(
                "SELECT status FROM public.iso2429_cabinets WHERE tenant_id = $1 AND id = $2 FOR SHARE",
            )
            .bind(tenant_id)
            .bind(owner_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(|e| {
                tracing::error!(error = %e, %tenant_id, %owner_id, "ensure_owner_exists_for_upload: lỗi kiểm MOD-004 owner");
                ApiError::database_unavailable()
            })?;
            match status.as_deref() {
                None => {
                    return Err(ApiError::not_found(
                        "Không tìm thấy tủ hồ sơ 2429-BYT tương ứng trong phòng xét nghiệm.",
                    ));
                }
                Some("LOCKED") => {
                    return Err(ApiError::record_locked(
                        "Tủ hồ sơ 2429-BYT đã khóa bất biến (LOCKED), không thể tải thêm bằng chứng.",
                    ));
                }
                _ => {}
            }
        }
        _ => {}
    }

    if owner_module == "MOD-014" {
        let exists: bool = sqlx::query_scalar(
            r#"
            SELECT (
                EXISTS (SELECT 1 FROM public.equipment WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)
                OR EXISTS (SELECT 1 FROM public.equipment_maintenance_logs WHERE tenant_id = $1 AND id = $2)
                OR EXISTS (SELECT 1 FROM public.inventory_lots WHERE tenant_id = $1 AND id = $2)
            )
            "#,
        )
        .bind(tenant_id)
        .bind(owner_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %tenant_id, %owner_id, "ensure_owner_exists_for_upload: lỗi kiểm MOD-014 owner");
            ApiError::database_unavailable()
        })?;
        if !exists {
            return Err(ApiError::not_found(
                "Không tìm thấy thiết bị, nhật ký bảo trì hoặc lô kho tương ứng trong phòng xét nghiệm.",
            ));
        }
    } else if owner_module == "MOD-011" {
        if slot_code.is_some_and(|slot| EQA_EVIDENCE_SLOTS.contains(&slot)) {
            ensure_eqa_round_accepts_evidence(tx, tenant_id, ctx, owner_id).await?;
        } else {
            ensure_capa_accepts_evidence(tx, tenant_id, ctx, owner_id, slot_code).await?;
        }
    } else if owner_module == "MOD-002" {
        if slot_code == Some("VALIDATION_GUIDE_VIDEO") {
            require_validation_guide_edit(ctx)?;
            if !is_allowed_validation_video_mime(mime_type) {
                return Err(ApiError::validation("Chỉ chấp nhận video MP4 hoặc WebM."));
            }
            let exists: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM public.validation_protocol_guides WHERE tenant_id=$1 AND id=$2 FOR SHARE",
            )
            .bind(tenant_id)
            .bind(owner_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(|e| {
                tracing::error!(error=%e,%tenant_id,%owner_id,"guide video owner check failed");
                ApiError::database_unavailable()
            })?;
            if exists.is_none() {
                return Err(ApiError::not_found(
                    "Không tìm thấy hướng dẫn protocol trong Lab.",
                ));
            }
        } else {
            if is_allowed_validation_video_mime(mime_type) {
                return Err(ApiError::validation(
                    "Hồ sơ XNGTSD thông thường không nhận video.",
                ));
            }
            ensure_validation_dossier_accepts_evidence(tx, tenant_id, ctx, owner_id).await?;
        }
    } else if matches!(
        owner_module,
        "MOD-005" | "MOD-006" | "MOD-007" | "MOD-008" | "MOD-009" | "MOD-010"
    ) {
        if ctx.role == RoleCode::Viewer
            || !(ctx.role.is_lab_admin_or_super() || ctx.can_edit_knowledge_mod(owner_module))
        {
            return Err(ApiError::forbidden());
        }
        let exists: bool = sqlx::query(
            "SELECT id FROM public.knowledge_items WHERE tenant_id = $1 AND id = $2 AND module_code = $3 FOR SHARE",
        )
        .bind(tenant_id)
        .bind(owner_id)
        .bind(owner_module)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, %owner_id, owner_module, "ensure_owner_exists_for_upload: lỗi kiểm knowledge_items");
            ApiError::database_unavailable()
        })?
        .is_some();
        if !exists {
            return Err(ApiError::not_found(
                "Không tìm thấy nội dung tri thức trong phòng xét nghiệm.",
            ));
        }
    }
    Ok(())
}

/// `MOD-002` — Kiểm tra hồ sơ XNGTSD (`validation_dossiers.id`) cùng Lab và chưa bị đóng băng
/// (`LOCKED` / `APPROVED` / `REJECTED`) trước khi cho phép tải minh chứng.
async fn ensure_validation_dossier_accepts_evidence(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    ctx: &TenantContext,
    dossier_id: Uuid,
) -> Result<(), ApiError> {
    if ctx.role == RoleCode::Viewer {
        return Err(ApiError::forbidden());
    }
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM public.validation_dossiers WHERE tenant_id = $1 AND id = $2 FOR SHARE",
    )
    .bind(tenant_id)
    .bind(dossier_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %dossier_id, "ensure_validation_dossier_accepts_evidence: lỗi kiểm validation_dossiers");
        ApiError::database_unavailable()
    })?;
    let Some(status) = status else {
        return Err(ApiError::not_found(
            "Không tìm thấy hồ sơ XNGTSD tương ứng trong phòng xét nghiệm.",
        ));
    };
    if matches!(status.as_str(), "LOCKED" | "APPROVED" | "REJECTED") {
        return Err(ApiError::record_locked(
            "Hồ sơ XNGTSD đã được phê duyệt, từ chối hoặc khóa bất biến; không thể tải thêm minh chứng.",
        ));
    }
    Ok(())
}

/// `MOD-011` — 4 vị trí bằng chứng EQA (`NOTICE_GUIDANCE`, `PHASE_A_SUBMISSION`,
/// `PHASE_B_PEER_REPORT`, `REVIEW_FORM_CORRECTION_EVIDENCE`) gắn vào `eqa_rounds.id`.
/// Đợt `LOCKED` / `VOID` là bất biến nên chặn tải thêm minh chứng.
async fn ensure_eqa_round_accepts_evidence(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    ctx: &TenantContext,
    round_id: Uuid,
) -> Result<(), ApiError> {
    if ctx.role == RoleCode::Viewer {
        return Err(ApiError::forbidden());
    }
    let phase: Option<String> = sqlx::query_scalar(
        "SELECT phase FROM public.eqa_rounds WHERE tenant_id = $1 AND id = $2 FOR SHARE",
    )
    .bind(tenant_id)
    .bind(round_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %round_id, "ensure_eqa_round_accepts_evidence: lỗi kiểm eqa_rounds");
        ApiError::database_unavailable()
    })?;
    let Some(phase) = phase else {
        return Err(ApiError::not_found(
            "Không tìm thấy đợt ngoại kiểm EQA tương ứng trong phòng xét nghiệm.",
        ));
    };
    if phase == "LOCKED" || phase == "VOID" {
        return Err(ApiError::record_locked(
            "Đợt ngoại kiểm EQA đã khóa hoặc đã hủy bất biến, không thể tải thêm minh chứng.",
        ));
    }
    Ok(())
}

/// `MOD-011` — nhánh CAPA cũ (giữ nguyên 100% hành vi trước Gói 3.1B-2):
/// `owner_id` trỏ tới `capa_tickets.id`; khe bằng chứng của KTV bị giới hạn.
async fn ensure_capa_accepts_evidence(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    ctx: &TenantContext,
    owner_id: Uuid,
    slot_code: Option<&str>,
) -> Result<(), ApiError> {
    type CapaOwnerRow = (String, Option<DateTime<Utc>>, Option<Uuid>, Option<Uuid>);
    let row: Option<CapaOwnerRow> =
        sqlx::query_as(
            r#"
            SELECT status, closed_at, created_by, NULLIF(part_a_json->>'assignee_id', '')::uuid
            FROM public.capa_tickets
            WHERE tenant_id = $1 AND id = $2
            FOR SHARE
            "#,
        )
        .bind(tenant_id)
        .bind(owner_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %tenant_id, %owner_id, "ensure_capa_accepts_evidence: lỗi kiểm MOD-011 owner");
            ApiError::database_unavailable()
        })?;
    let Some((status, closed_at, created_by, assignee_id)) = row else {
        return Err(ApiError::not_found(
            "Không tìm thấy phiếu Sự cố / SKPH tương ứng trong phòng xét nghiệm.",
        ));
    };
    if closed_at.is_some() || status == "CLOSED" {
        return Err(ApiError::record_locked(
            "Phiếu Sự cố / SKPH đã đóng bất biến, không thể tải thêm minh chứng.",
        ));
    }

    let is_capa_approver = matches!(
        ctx.role,
        RoleCode::SuperAdmin | RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::Qa
    );
    if !is_capa_approver {
        // KTV chỉ được tải minh chứng vào khe sự cố ban đầu / hành động thực hiện (cấm khe QA/phê duyệt)
        if let Some(slot) = slot_code
            && !matches!(slot, "PART_A_INCIDENT" | "ACTION_EVIDENCE")
        {
            return Err(ApiError::forbidden());
        }
        // KTV không được tự gắn thêm tệp khi phiếu đã ở bước Chờ đánh giá (VERIFYING)
        if status == "VERIFYING" {
            return Err(ApiError::forbidden());
        }
        let is_creator_or_assignee =
            created_by == Some(ctx.user_id) || assignee_id == Some(ctx.user_id);
        if !is_creator_or_assignee {
            let is_action_assignee: bool = sqlx::query_scalar(
                r#"
                SELECT EXISTS (
                    SELECT 1 FROM public.capa_actions
                    WHERE tenant_id = $1 AND capa_id = $2 AND assignee_id = $3
                )
                "#,
            )
            .bind(tenant_id)
            .bind(owner_id)
            .bind(ctx.user_id)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(|e| {
                tracing::error!(error = %e, %tenant_id, %owner_id, "ensure_capa_accepts_evidence: lỗi kiểm action assignee MOD-011");
                ApiError::database_unavailable()
            })?;
            if !is_action_assignee {
                return Err(ApiError::forbidden());
            }
        }
    }
    Ok(())
}

struct PendingFileRecord {
    file_id: Uuid,
    owner_module: String,
    owner_id: Uuid,
    slot_code: Option<String>,
    file_name: String,
    mime_type: String,
    file_size_bytes: u64,
    s3_key: String,
    staging_key: String,
    expected_sha256: String,
    status: String,
    uploaded_by: Uuid,
    uploaded_at: DateTime<Utc>,
}

fn require_storage(state: &AppState) -> Result<&StorageClient, ApiError> {
    state.storage.as_ref().ok_or_else(|| {
        tracing::error!("Supabase Storage S3 chưa được cấu hình trong AppState");
        ApiError::internal()
    })
}

/// Tách số chương 2429-BYT (`1..=12`) nếu `slot_code` có tiền tố dạng `CH01`..`CH12` hoặc `CHAPTER_1`.
fn parse_iso2429_chapter_from_slot(slot_code: Option<&str>) -> Option<u8> {
    let raw = slot_code?.trim().to_ascii_uppercase();
    let digits = raw
        .strip_prefix("CHAPTER_")
        .or_else(|| raw.strip_prefix("CH_"))
        .or_else(|| raw.strip_prefix("CH"))?;
    let num_str: String = digits.chars().take_while(|c| c.is_ascii_digit()).collect();
    let ch: u8 = num_str.parse().ok()?;
    (1..=12).contains(&ch).then_some(ch)
}

/// Tách số ngăn Tủ hồ sơ HIV (`1..=8`) nếu `slot_code` có tiền tố `HIV01`..`HIV08` hoặc `HIV_1`.
fn parse_hiv_drawer_from_slot(slot_code: Option<&str>) -> Option<u8> {
    let raw = slot_code?.trim().to_ascii_uppercase();
    let digits = raw
        .strip_prefix("HIV_")
        .or_else(|| raw.strip_prefix("HIV"))?;
    let num_str: String = digits.chars().take_while(|c| c.is_ascii_digit()).collect();
    let dr: u8 = num_str.parse().ok()?;
    (1..=8).contains(&dr).then_some(dr)
}

fn require_module_upload_permission(
    ctx: &TenantContext,
    owner_module: &str,
    slot_code: Option<&str>,
) -> Result<(), ApiError> {
    require_write(ctx)?;
    match owner_module {
        "DOCUMENTS" => require_documents_edit(ctx),
        "MOD-004" => {
            if let Some(dr) = parse_hiv_drawer_from_slot(slot_code) {
                require_hiv_drawer_edit(ctx, dr)
            } else if let Some(ch) = parse_iso2429_chapter_from_slot(slot_code) {
                require_iso2429_chapter_edit(ctx, ch)
            } else if ctx.role.is_lab_admin_or_super()
                || !ctx.scoped_permissions.iso2429_chapters.is_empty()
                || !ctx.scoped_permissions.hiv_drawers.is_empty()
            {
                Ok(())
            } else {
                Err(ApiError::forbidden())
            }
        }
        "MOD-005" | "MOD-006" | "MOD-007" | "MOD-008" | "MOD-009" | "MOD-010" => {
            require_knowledge_mod_edit(ctx, owner_module)
        }
        "MOD-013" => require_flag(ctx, PermissionFlag::ManageLisBridgeSandbox),
        "MOD-017" => require_lab_admin(ctx),
        _ => Ok(()),
    }
}

fn validate_slot_code(raw: Option<&str>) -> Result<Option<String>, ApiError> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if s.len() > MAX_SLOT_CODE_LEN
        || !s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(ApiError::validation(
            "Mã vị trí tệp (`slot_code`) tối đa 64 ký tự và chỉ gồm chữ, số, `.`, `-`, `_`.",
        ));
    }
    Ok(Some(s.to_owned()))
}

pub(crate) fn module_is_enabled_for_tenant(enabled_modules: &[String], owner_module: &str) -> bool {
    if enabled_modules
        .iter()
        .any(|m| m.eq_ignore_ascii_case(owner_module))
    {
        return true;
    }
    match owner_module {
        "MOD-003-CAT" => enabled_modules
            .iter()
            .any(|m| m.eq_ignore_ascii_case("MOD-003")),
        "MOD-011" | "MOD-012" => enabled_modules
            .iter()
            .any(|m| m.eq_ignore_ascii_case("MOD-011") || m.eq_ignore_ascii_case("MOD-012")),
        "DOCUMENTS" => enabled_modules
            .iter()
            .any(|m| m.eq_ignore_ascii_case("MOD-004") || m.eq_ignore_ascii_case("DOCUMENTS")),
        _ => false,
    }
}

/// Khóa giao dịch nguyên tử theo `tenant_id` (`pg_advisory_xact_lock`) để kiểm tra hạn mức
/// lưu trữ S3 (`storage_quota_gb`) và `enabled_modules` cho mọi vai trò được phép tải tệp
/// (`LAB_STAFF`, `QA`, `TRUONG_KHOA`, `LAB_ADMIN`, `SUPER_ADMIN`) mà không đòi quyền `UPDATE` RLS trên `tenants`.
async fn ensure_tenant_quota_and_module(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    incoming_size_bytes: u64,
    include_recent_pending: bool,
    check_module: Option<&str>,
) -> Result<(), ApiError> {
    let lock_key = format!("tenant_storage_quota:{tenant_id}");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(&lock_key)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %tenant_id, "ensure_tenant_quota_and_module: lỗi khóa advisory quota");
            ApiError::database_unavailable()
        })?;

    let (quota_gb, enabled_modules): (i32, Vec<String>) = sqlx::query_as(
        r#"
        SELECT storage_quota_gb, enabled_modules
        FROM public.tenants
        WHERE id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "ensure_tenant_quota_and_module: lỗi đọc tenants");
        ApiError::database_unavailable()
    })?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy phòng xét nghiệm."))?;

    if let Some(module_code) = check_module
        && !module_is_enabled_for_tenant(&enabled_modules, module_code)
    {
        return Err(ApiError::forbidden());
    }

    let used_sql = if include_recent_pending {
        r#"
        SELECT COALESCE(SUM(file_size_bytes), 0)::bigint
        FROM public.evidence_files
        WHERE tenant_id = $1
          AND (
            status = 'COMMITTED'
            OR (status = 'PENDING_UPLOAD' AND uploaded_at > now() - interval '15 minutes')
          )
        "#
    } else {
        r#"
        SELECT COALESCE(SUM(file_size_bytes), 0)::bigint
        FROM public.evidence_files
        WHERE tenant_id = $1 AND status = 'COMMITTED'
        "#
    };

    let (used_bytes,): (i64,) = sqlx::query_as(used_sql)
        .bind(tenant_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %tenant_id, "ensure_tenant_quota_and_module: lỗi tính dung lượng đã dùng");
            ApiError::database_unavailable()
        })?;

    let quota_bytes = u128::try_from(quota_gb.max(0)).unwrap_or(0) * BYTES_PER_GIB;
    let total_after =
        u128::try_from(used_bytes.max(0)).unwrap_or(0) + u128::from(incoming_size_bytes);

    if total_after > quota_bytes {
        return Err(ApiError::validation(
            "Vượt quá hạn mức lưu trữ S3 (`storage_quota_gb`) của phòng xét nghiệm.",
        ));
    }
    Ok(())
}

/// `POST /api/v1/files/presign` — Bước 1: Kiểm quyền 2 lớp, hạn mức, MIME/đuôi tệp,
/// đăng ký `PENDING_UPLOAD` với key đích bất biến và cấp Presigned PUT URL vào staging key.
async fn presign_upload(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<PresignUploadRequest>,
) -> Result<ApiResponse<PresignUploadResponse>, ApiError> {
    let owner_module = validate_owner_module(&req.owner_module)?;
    let slot_code = validate_slot_code(req.slot_code.as_deref())?;
    if owner_module == "MOD-002"
        && slot_code
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("VALIDATION_GUIDE_VIDEO"))
    {
        require_validation_guide_edit(&ctx)?;
        if !is_allowed_validation_video_mime(&req.mime_type) {
            return Err(ApiError::validation(
                "Slot video hướng dẫn chỉ chấp nhận video/mp4 hoặc video/webm.",
            ));
        }
    }
    require_module_upload_permission(&ctx, &owner_module, slot_code.as_deref())?;
    let storage = require_storage(&state)?;

    validate_file_size(req.file_size_bytes)?;
    validate_mime_type(&req.mime_type, &owner_module)?;
    let normalized_mime = req.mime_type.trim().to_ascii_lowercase();
    validate_lab_logo_upload_constraints(
        &owner_module,
        slot_code.as_deref(),
        &normalized_mime,
        req.file_size_bytes,
    )?;
    validate_file_extension_for_mime(&req.file_name, &normalized_mime)?;
    let normalized_sha256 = validate_sha256_hex(&req.client_sha256)?;

    let file_id = Uuid::new_v4();
    let final_s3_key = build_tenant_s3_key(
        ctx.tenant_id,
        &owner_module,
        req.owner_id,
        file_id,
        &req.file_name,
    )?;
    let staging_key = build_staging_s3_key(ctx.tenant_id, file_id, &req.file_name)?;

    let file_size_i64 = i64::try_from(req.file_size_bytes)
        .map_err(|_| ApiError::validation("Kích thước tệp vượt quá giới hạn hỗ trợ."))?;
    let clean_file_name = req.file_name.trim().to_owned();
    ensure_capa_zero_pii_text(&clean_file_name)?;
    if let Some(ref sc) = slot_code {
        ensure_capa_zero_pii_text(sc)?;
    }
    if owner_module == "MOD-002" {
        crate::routes::validation::ensure_validation_zero_pii_text(&clean_file_name)?;
        if let Some(ref sc) = slot_code {
            crate::routes::validation::ensure_validation_zero_pii_text(sc)?;
        }
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();

    validate_tenant_s3_key(tenant_id, &final_s3_key)?;
    validate_tenant_s3_key(tenant_id, &staging_key)?;
    ensure_tenant_quota_and_module(
        &mut tx,
        tenant_id,
        req.file_size_bytes,
        true,
        Some(&owner_module),
    )
    .await?;
    ensure_owner_exists_for_upload(
        &mut tx,
        tenant_id,
        &ctx,
        &owner_module,
        req.owner_id,
        Some(&final_s3_key),
        slot_code.as_deref(),
        &normalized_mime,
    )
    .await?;

    sqlx::query(
        r#"
        INSERT INTO public.evidence_files (
            id, tenant_id, owner_module, owner_id, slot_code,
            file_name, mime_type, file_size_bytes, s3_key, sha256,
            status, uploaded_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'PENDING_UPLOAD', $11)
        "#,
    )
    .bind(file_id)
    .bind(tenant_id)
    .bind(&owner_module)
    .bind(req.owner_id)
    .bind(&slot_code)
    .bind(&clean_file_name)
    .bind(&normalized_mime)
    .bind(file_size_i64)
    .bind(&final_s3_key)
    .bind(&normalized_sha256)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "presign_upload: lỗi chèn evidence_files");
        ApiError::database_unavailable()
    })?;

    // Ký PUT URL vào staging key (khóa `content-type`) trước khi commit DB
    let (upload_url, expires_in) = storage.presign_put(&staging_key, &normalized_mime)?;

    tx.commit().await?;

    Ok(ApiResponse::ok(PresignUploadResponse {
        file_id,
        upload_url,
        s3_key: final_s3_key,
        content_type: normalized_mime,
        expires_in,
    }))
}

/// Đọc thông tin phiên `PENDING_UPLOAD` trong 1 transaction ngắn (nhả kết nối trước khi stream S3).
async fn load_pending_file(
    state: &AppState,
    ctx: &TenantContext,
    file_id: Uuid,
) -> Result<PendingFileRecord, ApiError> {
    type PendingRow = (
        Uuid,
        String,
        Uuid,
        Option<String>,
        String,
        String,
        i64,
        String,
        String,
        String,
        Uuid,
        DateTime<Utc>,
    );

    let mut tx = TenantTx::begin(&state.db, ctx).await?;
    let tenant_id = tx.tenant_id();

    let row: PendingRow = sqlx::query_as(
        r#"
        SELECT
            id, owner_module, owner_id, slot_code, file_name, mime_type,
            file_size_bytes, s3_key, sha256, status, uploaded_by, uploaded_at
        FROM public.evidence_files
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(file_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %file_id, "load_pending_file: lỗi đọc evidence_files");
        ApiError::database_unavailable()
    })?
    .ok_or_else(|| {
        ApiError::not_found("Không tìm thấy phiên tải tệp bằng chứng trong phòng xét nghiệm.")
    })?;

    // Pre-check nhanh trạng thái thực thể cha cho PENDING_UPLOAD trước khi tiến hành tải/hash S3 (lên tới 50 MiB)
    if row.9 == "PENDING_UPLOAD"
        && let Err(owner_err) = ensure_owner_exists_for_upload(
            &mut tx,
            tenant_id,
            ctx,
            &row.1,
            row.2,
            Some(&row.7),
            row.3.as_deref(),
            &row.5,
        )
        .await
    {
        if matches!(
            owner_err.code,
            ErrorCode::RecordLocked | ErrorCode::NotFound
        ) {
            let deleted: Option<(Uuid,)> = sqlx::query_as(
                r#"
                DELETE FROM public.evidence_files
                WHERE id = $1 AND tenant_id = $2 AND status = 'PENDING_UPLOAD'
                RETURNING id
                "#,
            )
            .bind(row.0)
            .bind(tenant_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .ok()
            .flatten();
            if deleted.is_some()
                && tx.commit().await.is_ok()
                && let Ok(staging_key) = build_staging_s3_key(tenant_id, row.0, &row.4)
                && let Some(ref storage) = state.storage
            {
                let _ = storage.delete_object(&staging_key).await;
            }
            return Err(owner_err);
        }
        let _ = tx.rollback().await;
        return Err(owner_err);
    }

    tx.commit().await?;

    let file_size_bytes = u64::try_from(row.6)
        .map_err(|_| ApiError::file_integrity_mismatch("Dung lượng tệp khai báo không hợp lệ."))?;
    let staging_key = build_staging_s3_key(tenant_id, row.0, &row.4)?;

    Ok(PendingFileRecord {
        file_id: row.0,
        owner_module: row.1,
        owner_id: row.2,
        slot_code: row.3,
        file_name: row.4,
        mime_type: row.5,
        file_size_bytes,
        s3_key: row.7,
        staging_key,
        expected_sha256: row.8,
        status: row.9,
        uploaded_by: row.10,
        uploaded_at: row.11,
    })
}

/// Xóa nguyên tử bản ghi `PENDING_UPLOAD` trong DB trước; CHỈ trả `true` khi xóa đúng 1 dòng
/// để bảo đảm đối tượng đã `COMMITTED` không bao giờ bị xóa do race condition.
async fn claim_and_delete_pending_row(
    state: &AppState,
    ctx: &TenantContext,
    file_id: Uuid,
) -> bool {
    let Ok(mut tx) = TenantTx::begin(&state.db, ctx).await else {
        return false;
    };
    let tenant_id = tx.tenant_id();
    let deleted: Result<Option<(Uuid,)>, _> = sqlx::query_as(
        r#"
        DELETE FROM public.evidence_files
        WHERE id = $1 AND tenant_id = $2 AND status = 'PENDING_UPLOAD'
        RETURNING id
        "#,
    )
    .bind(file_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await;

    match deleted {
        Ok(Some(_)) => tx.commit().await.is_ok(),
        _ => false,
    }
}

/// Bước 3 nguyên tử (thuần SQL, KHÔNG giữ khóa DB khi gọi S3 I/O):
/// khóa `evidence_files FOR UPDATE` kiểm `PENDING_UPLOAD`, kiểm lại thực thể cha (`FOR SHARE`),
/// kiểm hạn mức nguyên tử + `enabled_modules`, chốt `COMMITTED` và ghi `audit_logs`.
async fn finalize_commit_tx(
    state: &AppState,
    ctx: &TenantContext,
    pending: &PendingFileRecord,
    verified_sha256: &str,
    ip_addr: Option<String>,
) -> Result<(), (ApiError, bool, bool)> {
    let mut tx = TenantTx::begin(&state.db, ctx)
        .await
        .map_err(|e| (e, false, false))?;
    let tenant_id = tx.tenant_id();

    // 1. Khóa dòng `evidence_files` TRƯỚC khi kiểm thực thể cha & quota để chặn race double-commit
    let current_status: Option<(String,)> = sqlx::query_as(
        r#"
        SELECT status
        FROM public.evidence_files
        WHERE id = $1 AND tenant_id = $2
        FOR UPDATE
        "#,
    )
    .bind(pending.file_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, file_id = %pending.file_id, "finalize_commit_tx: lỗi khóa evidence_files");
        (ApiError::database_unavailable(), false, false)
    })?;

    match current_status.as_ref().map(|(s,)| s.as_str()) {
        None => {
            return Err((
                ApiError::not_found(
                    "Không tìm thấy phiên tải tệp bằng chứng trong phòng xét nghiệm.",
                ),
                false,
                false,
            ));
        }
        Some("COMMITTED") => {
            // Đã commit bởi request song song khác -> TUYỆT ĐỐI không xóa final key
            return Err((
                ApiError::conflict("Tệp bằng chứng này đã được xác nhận trước đó."),
                false,
                false,
            ));
        }
        Some("PENDING_UPLOAD") => {}
        Some(_) => {
            return Err((
                ApiError::conflict("Trạng thái tệp bằng chứng không hợp lệ."),
                false,
                false,
            ));
        }
    }

    // 1b. Kiểm tra lại thực thể cha ngay trong giao dịch khóa để chặn race presign → đóng phiếu → commit
    if let Err(owner_err) = ensure_owner_exists_for_upload(
        &mut tx,
        tenant_id,
        ctx,
        &pending.owner_module,
        pending.owner_id,
        Some(&pending.s3_key),
        pending.slot_code.as_deref(),
        &pending.mime_type,
    )
    .await
    {
        if matches!(
            owner_err.code,
            ErrorCode::RecordLocked | ErrorCode::NotFound
        ) {
            let deleted: Option<(Uuid,)> = sqlx::query_as(
                r#"
                DELETE FROM public.evidence_files
                WHERE id = $1 AND tenant_id = $2 AND status = 'PENDING_UPLOAD'
                RETURNING id
                "#,
            )
            .bind(pending.file_id)
            .bind(tenant_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .ok()
            .flatten();
            let claimed = deleted.is_some() && tx.commit().await.is_ok();
            return Err((owner_err, claimed, claimed));
        }
        let _ = tx.rollback().await;
        return Err((owner_err, false, true));
    }

    // 2. Kiểm tra hạn mức nguyên tử (`pg_advisory_xact_lock`) + kiểm lại `enabled_modules`
    if let Err(quota_err) = ensure_tenant_quota_and_module(
        &mut tx,
        tenant_id,
        pending.file_size_bytes,
        false,
        Some(&pending.owner_module),
    )
    .await
    {
        if quota_err.code == ErrorCode::ValidationFailed {
            let deleted: Option<(Uuid,)> = sqlx::query_as(
                r#"
                DELETE FROM public.evidence_files
                WHERE id = $1 AND tenant_id = $2 AND status = 'PENDING_UPLOAD'
                RETURNING id
                "#,
            )
            .bind(pending.file_id)
            .bind(tenant_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .ok()
            .flatten();
            let claimed = deleted.is_some() && tx.commit().await.is_ok();
            return Err((quota_err, claimed, claimed));
        }
        return Err((quota_err, false, true));
    }

    // 3. Chốt `COMMITTED` + ghi `audit_logs` trong cùng transaction (không chứa S3 I/O)
    sqlx::query(
        r#"
        UPDATE public.evidence_files
        SET status = 'COMMITTED', sha256 = $3
        WHERE id = $1 AND tenant_id = $2 AND status = 'PENDING_UPLOAD'
        "#,
    )
    .bind(pending.file_id)
    .bind(tenant_id)
    .bind(verified_sha256)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, file_id = %pending.file_id, "finalize_commit_tx: lỗi UPDATE evidence_files");
        (ApiError::database_unavailable(), false, true)
    })?;

    let audit_entry = AuditRecordInput {
        module_code: pending.owner_module.clone(),
        action: "EVIDENCE_FILE_COMMIT".to_owned(),
        is_high_risk: false,
        before_json: Some(serde_json::json!({
            "file_id": pending.file_id,
            "status": "PENDING_UPLOAD",
        })),
        after_json: Some(serde_json::json!({
            "file_id": pending.file_id,
            "owner_module": pending.owner_module,
            "owner_id": pending.owner_id,
            "slot_code": pending.slot_code,
            "file_name": pending.file_name,
            "mime_type": pending.mime_type,
            "file_size_bytes": pending.file_size_bytes,
            "s3_key": pending.s3_key,
            "sha256": verified_sha256,
            "status": "COMMITTED",
        })),
        reason: None,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry)
        .await
        .map_err(|e| (e, false, true))?;

    tx.commit().await.map_err(|e| (e, false, true))?;
    Ok(())
}

/// `POST /api/v1/files/commit` — Bước 3: Xác minh tệp trên staging key (`Content-Type`, magic bytes,
/// dung lượng, `SHA-256`), thăng hạng (`CopyObject`) sang key đích bất biến, chốt `COMMITTED`,
/// ghi `audit_logs` và xóa staging key.
async fn commit_upload(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CommitUploadRequest>,
) -> Result<(StatusCode, ApiResponse<CommitUploadResponse>), ApiError> {
    let storage = require_storage(&state)?;
    require_write(&ctx)?;

    if let Some(ref supplied_key) = req.s3_key {
        validate_tenant_s3_key(ctx.tenant_id, supplied_key.trim())?;
    }
    let supplied_sha256 = match req
        .sha256
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(validate_sha256_hex(raw)?),
        None => None,
    };

    let pending = load_pending_file(&state, &ctx, req.file_id).await?;
    if pending.status == "COMMITTED" {
        return Err(ApiError::conflict(
            "Tệp bằng chứng này đã được xác nhận trước đó.",
        ));
    }

    require_module_upload_permission(&ctx, &pending.owner_module, pending.slot_code.as_deref())?;
    validate_lab_logo_upload_constraints(
        &pending.owner_module,
        pending.slot_code.as_deref(),
        &pending.mime_type,
        pending.file_size_bytes,
    )?;
    if pending.uploaded_by != ctx.user_id && !ctx.role.is_lab_admin_or_super() {
        return Err(ApiError::forbidden());
    }
    validate_tenant_s3_key(ctx.tenant_id, &pending.s3_key)?;
    validate_tenant_s3_key(ctx.tenant_id, &pending.staging_key)?;

    if Utc::now() - pending.uploaded_at > Duration::minutes(PENDING_UPLOAD_MAX_AGE_MINS) {
        if claim_and_delete_pending_row(&state, &ctx, pending.file_id).await {
            let _ = storage.delete_object(&pending.staging_key).await;
        }
        return Err(ApiError::validation(
            "Phiên tải tệp (presign) đã hết hạn. Vui lòng tạo lại yêu cầu presign mới.",
        ));
    }

    if let Some(ref supplied_key) = req.s3_key
        && supplied_key.trim() != pending.s3_key
    {
        return Err(ApiError::validation(
            "Đường dẫn `s3_key` không khớp với phiên presign đã cấp.",
        ));
    }

    if let Some(ref supplied_sha) = supplied_sha256
        && supplied_sha != &pending.expected_sha256
    {
        if claim_and_delete_pending_row(&state, &ctx, pending.file_id).await {
            let _ = storage.delete_object(&pending.staging_key).await;
        }
        return Err(ApiError::file_integrity_mismatch(
            "Mã băm SHA-256 gửi khi commit không khớp với giá trị đã khai báo khi presign.",
        ));
    }

    // 1. Kiểm tra nhanh staging key tồn tại & dung lượng hợp lệ trước khi tạo bản chụp server-only `_verifying/`
    match storage
        .head_object(&pending.staging_key)
        .await
        .map_err(|e| e.into_api_error())?
    {
        ObjectHead::Missing => {
            return Err(ApiError::file_integrity_mismatch(
                "Tệp chưa tồn tại trên kho lưu trữ S3.",
            ));
        }
        ObjectHead::Present {
            content_length,
            content_type,
        } => {
            if let Some(actual_len) = content_length
                && (actual_len != pending.file_size_bytes || actual_len > MAX_FILE_SIZE_BYTES)
            {
                if claim_and_delete_pending_row(&state, &ctx, pending.file_id).await {
                    let _ = storage.delete_object(&pending.staging_key).await;
                }
                return Err(ApiError::file_integrity_mismatch(
                    "Dung lượng tệp thực tế trên S3 không khớp giá trị đã khai báo.",
                ));
            }
            if let Some(actual_ct) = content_type
                && actual_ct != pending.mime_type
            {
                if claim_and_delete_pending_row(&state, &ctx, pending.file_id).await {
                    let _ = storage.delete_object(&pending.staging_key).await;
                }
                return Err(ApiError::file_integrity_mismatch(format!(
                    "Content-Type thực tế trên S3 (`{actual_ct}`) không khớp `{}` đã khai báo.",
                    pending.mime_type
                )));
            }
        }
    }

    // 2. Chụp ảnh staging sang `_verifying/` (client không bao giờ có PUT URL vào prefix này -> triệt tiêu TOCTOU)
    let verifying_key = build_verifying_s3_key(
        ctx.tenant_id,
        pending.file_id,
        Uuid::new_v4(),
        &pending.file_name,
    )?;
    validate_tenant_s3_key(ctx.tenant_id, &verifying_key)?;
    storage
        .copy_object(&pending.staging_key, &verifying_key, &pending.mime_type)
        .await?;

    // 3. Xác minh bản chụp `_verifying/` bất biến (stream O(1) RAM: size, Content-Type, magic bytes, SHA-256)
    let verified_sha256 = match storage
        .verify_uploaded_object(
            &verifying_key,
            pending.file_size_bytes,
            &pending.mime_type,
            &pending.expected_sha256,
        )
        .await
    {
        Ok(digest) => digest,
        Err(verify_err) => {
            let _ = storage.delete_object(&verifying_key).await;
            // CHỈ xóa DB + staging S3 khi là sai lệch toàn vẹn xác định (không xóa khi lỗi 5xx/Missing)
            if verify_err.is_definitive_integrity_failure()
                && claim_and_delete_pending_row(&state, &ctx, pending.file_id).await
            {
                let _ = storage.delete_object(&pending.staging_key).await;
            }
            return Err(verify_err.into_api_error());
        }
    };

    // 4. Thăng hạng bản chụp `_verifying/` sang key đích bất biến TRƯỚC khi mở khóa DB
    //    để không bao giờ giữ `pg_advisory_xact_lock` / `FOR SHARE` qua mạng S3 I/O.
    if let Err(copy_err) = storage
        .copy_object(&verifying_key, &pending.s3_key, &pending.mime_type)
        .await
    {
        let _ = storage.delete_object(&verifying_key).await;
        return Err(copy_err);
    }

    // 5. Giao dịch ngắn thuần SQL: khóa `evidence_files FOR UPDATE` -> kiểm thực thể cha & quota -> chốt COMMITTED
    let ip_addr = extract_client_ip(&headers);
    let finalize_res = finalize_commit_tx(&state, &ctx, &pending, &verified_sha256, ip_addr).await;

    // Luôn dọn bản chụp `_verifying/` dù thành công hay thất bại
    let _ = storage.delete_object(&verifying_key).await;

    if let Err((err, should_cleanup_staging, should_cleanup_final)) = finalize_res {
        if should_cleanup_staging {
            let _ = storage.delete_object(&pending.staging_key).await;
        }
        if should_cleanup_final {
            let _ = storage.delete_object(&pending.s3_key).await;
        }
        return Err(err);
    }

    // Xóa staging key sau khi đã chốt COMMITTED thành công
    let _ = storage.delete_object(&pending.staging_key).await;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(CommitUploadResponse {
            file_id: pending.file_id,
            s3_key: pending.s3_key,
            file_name: pending.file_name,
            mime_type: pending.mime_type,
            file_size_bytes: pending.file_size_bytes,
            sha256: verified_sha256,
            status: EvidenceFileStatus::Committed,
        }),
    ))
}

/// `GET /api/v1/files/{id}/download-url` — Truy vấn metadata qua `TenantTx` RLS và cấp Presigned GET URL ngắn hạn.
async fn get_download_url(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(file_id): Path<Uuid>,
) -> Result<ApiResponse<DownloadUrlResponse>, ApiError> {
    let storage = require_storage(&state)?;

    ctx.ensure_user_active()?;
    if ctx.role != RoleCode::SuperAdmin {
        ctx.ensure_lab_active()?;
    }

    let (s3_key, file_name, status): (String, String, String) = {
        let mut tx = TenantTx::begin(&state.db, &ctx).await?;
        let tenant_id = tx.tenant_id();

        let row: (String, String, String, String, Uuid) = sqlx::query_as(
            r#"
            SELECT s3_key, file_name, status, owner_module, owner_id
            FROM public.evidence_files
            WHERE id = $1 AND tenant_id = $2
            "#,
        )
        .bind(file_id)
        .bind(tenant_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %tenant_id, %file_id, "get_download_url: lỗi đọc evidence_files");
            ApiError::database_unavailable()
        })?
        .ok_or_else(|| {
            ApiError::not_found("Không tìm thấy tệp bằng chứng trong phòng xét nghiệm.")
        })?;

        ensure_module_enabled_for_read(&mut tx, tenant_id, &row.3).await?;
        ensure_document_read_access(&mut tx, &ctx, tenant_id, &row.3, row.4, Some(&row.0)).await?;
        validate_tenant_s3_key(tenant_id, &row.0)?;
        tx.commit().await?;
        (row.0, row.1, row.2)
    };

    if status != "COMMITTED" {
        return Err(ApiError::conflict(
            "Tệp bằng chứng chưa hoàn tất xác nhận (PENDING_UPLOAD).",
        ));
    }

    let (download_url, expires_in) = storage.presign_get(&s3_key, Some(&file_name))?;

    Ok(ApiResponse::ok(DownloadUrlResponse {
        file_id,
        download_url,
        expires_in,
    }))
}
