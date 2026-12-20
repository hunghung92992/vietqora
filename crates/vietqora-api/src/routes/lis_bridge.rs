//! MOD-013 LIS Bridge routes.
//!
//! Device routes are deliberately separate from JWT-protected admin routes. An
//! Edge request gets its tenant only from the verified device token; admin
//! requests get their tenant only from the JWT middleware extension.

use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::{delete, get, patch, post};
use axum::{Extension, Json, Router};
use chrono::Utc;
use sha2::Digest;
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{
    ApiError, ApiResponse, AuditRecordInput, CreateEdgeAgentRequest, CreateEdgeChannelRequest,
    CreateEdgeCommandRequest, CreateMappingRequest, EdgeCommandStatus, HeartbeatResponse,
    IngestPoint, IngestRequest, IngestResponse, LisBridgeStats, LisChannelMapping,
    LisChannelMappingDto, LisEdgeAgent, LisEdgeAgentDto, LisEdgeArchiveEntry,
    LisEdgeArchiveEntryDto, LisEdgeChannel, LisEdgeChannelDto, LisEdgeCommand, LisEdgeCommandDto,
    LisQuarantineItemDto, MappingFilter, MappingPatch, QuarantineFilter,
    ReprocessQuarantineRequest, RotateTokenResponse, TenantContext, UpdateEdgeChannelRequest,
};

use crate::auth::{edge_auth::EdgeAuth, require_write};
use crate::state::AppState;

#[derive(Debug, serde::Deserialize)]
struct HeartbeatRequest {
    daemon_version: Option<String>,
    #[serde(default)]
    scanned_ports: Vec<String>,
    pending_offline_count: i32,
}

#[derive(Debug, serde::Deserialize)]
struct CommandAckRequest {
    status: EdgeCommandStatus,
    result_message: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct ArchiveReportRequest {
    local_archive_id: String,
    channel_id: Option<Uuid>,
    received_at: chrono::DateTime<Utc>,
    transport_meta: serde_json::Value,
    scrubbed_payload: Vec<u8>,
    parse_status: vietqora_domain::ArchiveParseStatus,
    error_reason: Option<String>,
}

#[derive(Debug, serde::Serialize)]
struct CreateEdgeAgentResponse {
    agent: LisEdgeAgentDto,
    raw_token: String,
}

pub fn edge_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/lis-bridge/edge/heartbeat", post(edge_heartbeat))
        .route("/api/v1/lis-bridge/edge/config", get(edge_config))
        .route("/api/v1/lis-bridge/edge/ingest", post(edge_ingest))
        .route(
            "/api/v1/lis-bridge/edge/archive/report",
            post(edge_archive_report).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route(
            "/api/v1/lis-bridge/edge/commands/{id}/ack",
            post(edge_command_ack),
        )
}

pub fn admin_router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/lis-bridge/agents",
            get(list_agents).post(create_agent),
        )
        .route("/api/v1/lis-bridge/agents/{id}/rotate", post(rotate_agent))
        .route("/api/v1/lis-bridge/agents/{id}", delete(revoke_agent))
        .route(
            "/api/v1/lis-bridge/channels",
            get(list_channels).post(create_channel),
        )
        .route(
            "/api/v1/lis-bridge/channels/{id}",
            patch(update_channel).delete(delete_channel),
        )
        .route("/api/v1/lis-bridge/channels/dry-run", post(channel_dry_run))
        .route(
            "/api/v1/lis-bridge/mappings",
            get(list_mappings).post(create_mapping),
        )
        .route(
            "/api/v1/lis-bridge/mappings/{id}",
            patch(update_mapping).delete(delete_mapping),
        )
        .route("/api/v1/lis-bridge/quarantine", get(list_quarantine))
        .route(
            "/api/v1/lis-bridge/quarantine/{id}/reprocess",
            post(reprocess_quarantine),
        )
        .route(
            "/api/v1/lis-bridge/quarantine/{id}/dismiss",
            post(dismiss_quarantine),
        )
        .route("/api/v1/lis-bridge/archive", get(list_archive))
        .route(
            "/api/v1/lis-bridge/commands",
            get(list_commands).post(create_command),
        )
        .route("/api/v1/lis-bridge/stats", get(stats))
}

async fn edge_heartbeat(
    State(state): State<AppState>,
    EdgeAuth(ctx, agent): EdgeAuth,
    Json(req): Json<HeartbeatRequest>,
) -> Result<ApiResponse<HeartbeatResponse>, ApiError> {
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    sqlx::query(
        "UPDATE public.lis_edge_agents SET last_heartbeat_at = now(), daemon_version = COALESCE($1, daemon_version), pending_offline_count = $2, connection_info_json = jsonb_set(connection_info_json, '{scanned_ports}', $3::jsonb, true), updated_at = now() WHERE id = $4 AND tenant_id = $5 AND status = 'ACTIVE'",
    )
    .bind(&req.daemon_version)
    .bind(req.pending_offline_count.max(0))
    .bind(serde_json::to_value(&req.scanned_ports).map_err(|_| ApiError::bad_request("Danh sách cổng không hợp lệ."))?)
    .bind(agent.id)
    .bind(ctx.tenant_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let commands = vietqora_db::get_pending_commands_for_agent(&mut tx, agent.id).await?;
    let config_version: i32 = sqlx::query_scalar("SELECT COALESCE(MAX(config_version), 0) FROM public.lis_edge_channels WHERE tenant_id = $1 AND agent_id = $2 AND enabled")
        .bind(ctx.tenant_id).bind(agent.id).fetch_one(tx.tx_mut().as_mut()).await
        .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await?;
    Ok(ApiResponse::ok(HeartbeatResponse {
        agent_id: agent.id,
        daemon_version: req.daemon_version,
        config_version,
        commands: commands.into_iter().map(LisEdgeCommandDto::from).collect(),
    }))
}

async fn edge_config(
    State(state): State<AppState>,
    EdgeAuth(ctx, agent): EdgeAuth,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let channels: Vec<LisEdgeChannel> = sqlx::query_as(
        "SELECT id, tenant_id, agent_id, equipment_id, source_type, channel_type, enabled, transport_config, dialect_profile, config_version, created_at, updated_at FROM public.lis_edge_channels WHERE tenant_id = $1 AND agent_id = $2 AND enabled = true ORDER BY created_at",
    )
    .bind(ctx.tenant_id)
    .bind(agent.id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let version = channels.iter().map(|c| c.config_version).max().unwrap_or(0);
    tx.commit().await?;
    let body = ApiResponse::ok(
        channels
            .into_iter()
            .map(LisEdgeChannelDto::from)
            .collect::<Vec<_>>(),
    )
    .with_meta(serde_json::json!({ "config_version": version }));
    Ok(([(header::ETAG, format!("\"{version}\""))], Json(body)))
}

async fn edge_ingest(
    State(state): State<AppState>,
    EdgeAuth(ctx, agent): EdgeAuth,
    Json(req): Json<IngestRequest>,
) -> Result<ApiResponse<IngestResponse>, ApiError> {
    if req.points.len() > 2_000 || req.points.is_empty() {
        return Err(ApiError::validation("Lô điểm phải có từ 1 đến 2.000 điểm."));
    }
    let points = req
        .points
        .into_iter()
        .map(|p| IngestPoint {
            chain_id: p.chain_id,
            source: p.source,
            source_message_id: p.source_message_id,
            measured_at: p.measured_at,
            value: p.value,
            qual_value: p.qual_value,
            equipment_id: p.equipment_id,
            raw_test_code: p.raw_test_code,
            qc_sample_pattern: p.qc_sample_pattern,
            raw_level_code: p.raw_level_code,
        })
        .collect();
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let result = vietqora_db::ingest_batch(&mut tx, agent.id, req.idempotency_key, points).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(IngestResponse {
        batch_id: result.batch_id,
        staged: result.staged,
        quarantined: result.quarantined,
    }))
}

async fn edge_archive_report(
    State(state): State<AppState>,
    EdgeAuth(ctx, agent): EdgeAuth,
    Json(req): Json<ArchiveReportRequest>,
) -> Result<(StatusCode, ApiResponse<serde_json::Value>), ApiError> {
    if req.scrubbed_payload.len() > 10 * 1024 * 1024 {
        return Err(ApiError::validation("Khung tin vượt quá 10 MB."));
    }
    let text = String::from_utf8_lossy(&req.scrubbed_payload).into_owned();
    vietqora_domain::ZeroPiiString::try_new(text)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let entry = LisEdgeArchiveEntry {
        id: Uuid::new_v4(),
        tenant_id: ctx.tenant_id,
        agent_id: agent.id,
        channel_id: req.channel_id,
        local_archive_id: req.local_archive_id,
        received_at: req.received_at,
        transport_meta: req.transport_meta,
        scrubbed_payload: req.scrubbed_payload,
        parse_status: req.parse_status,
        sync_status: vietqora_domain::ArchiveSyncStatus::Synced,
        error_reason: req.error_reason,
        retention_until: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    let id = vietqora_db::create_archive_entry(&mut tx, &entry).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(serde_json::json!({ "archive_entry_id": id })),
    ))
}

async fn edge_command_ack(
    State(state): State<AppState>,
    EdgeAuth(ctx, agent): EdgeAuth,
    Path(id): Path<Uuid>,
    Json(req): Json<CommandAckRequest>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    if !matches!(
        req.status,
        EdgeCommandStatus::Succeeded | EdgeCommandStatus::Failed
    ) {
        return Err(ApiError::bad_request("ACK chỉ được SUCCEEDED hoặc FAILED."));
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::ack_edge_command(&mut tx, agent.id, id, req.status, req.result_message).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({ "acknowledged": true })))
}

fn require_operations_write(ctx: &TenantContext) -> Result<(), ApiError> {
    require_write(ctx)?;
    if matches!(
        ctx.role,
        vietqora_domain::RoleCode::LabAdmin
            | vietqora_domain::RoleCode::TruongKhoa
            | vietqora_domain::RoleCode::Qa
            | vietqora_domain::RoleCode::LabStaff
            | vietqora_domain::RoleCode::SuperAdmin
    ) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

fn require_admin_write(ctx: &TenantContext) -> Result<(), ApiError> {
    require_write(ctx)?;
    if matches!(
        ctx.role,
        vietqora_domain::RoleCode::LabAdmin
            | vietqora_domain::RoleCode::TruongKhoa
            | vietqora_domain::RoleCode::Qa
            | vietqora_domain::RoleCode::SuperAdmin
    ) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

fn require_command_write(
    ctx: &TenantContext,
    command_type: vietqora_domain::EdgeCommandType,
) -> Result<(), ApiError> {
    require_write(ctx)?;
    match (ctx.role, command_type) {
        (
            vietqora_domain::RoleCode::LabAdmin
            | vietqora_domain::RoleCode::TruongKhoa
            | vietqora_domain::RoleCode::Qa
            | vietqora_domain::RoleCode::SuperAdmin,
            _,
        )
        | (vietqora_domain::RoleCode::LabStaff, vietqora_domain::EdgeCommandType::ReplayArchive) => {
            Ok(())
        }
        _ => Err(ApiError::forbidden()),
    }
}

fn admin_read(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_lab_active()
}

async fn list_agents(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<LisEdgeAgentDto>>, ApiError> {
    admin_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let rows = vietqora_db::list_edge_agents(&mut tx).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        rows.into_iter().map(LisEdgeAgentDto::from).collect(),
    ))
}

fn new_raw_token() -> (String, String, String) {
    let raw = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let hash = hex::encode(sha2::Sha256::digest(raw.as_bytes()));
    let prefix = raw[..8].to_owned();
    (raw, hash, prefix)
}

async fn create_agent(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateEdgeAgentRequest>,
) -> Result<(StatusCode, ApiResponse<CreateEdgeAgentResponse>), ApiError> {
    require_admin_write(&ctx)?;
    let device_name = vietqora_domain::ZeroPiiString::try_new(req.device_name)?;
    let (raw, hash, prefix) = new_raw_token();
    let agent = LisEdgeAgent {
        id: Uuid::new_v4(),
        tenant_id: ctx.tenant_id,
        device_name,
        token_hash: hash,
        token_prefix: prefix,
        status: vietqora_domain::AgentStatus::Active,
        last_heartbeat_at: None,
        daemon_version: None,
        pending_offline_count: 0,
        connection_info_json: serde_json::json!({}),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::create_edge_agent(&mut tx, &agent).await?;
    append_audit_log(&mut tx, &AuditRecordInput { module_code: "MOD-013".into(), action: "EDGE_AGENT_CREATE".into(), is_high_risk: true, before_json: None, after_json: Some(serde_json::json!({"agent_id": agent.id, "device_name": agent.device_name.as_str()})), reason: None, ip_addr: crate::routes::auth::extract_client_ip(&headers), created_at: Utc::now() }).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(CreateEdgeAgentResponse {
            agent: LisEdgeAgentDto::from(agent),
            raw_token: raw,
        }),
    ))
}

async fn rotate_agent(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<RotateTokenResponse>, ApiError> {
    require_admin_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let (raw, hash, prefix) = new_raw_token();
    let updated = sqlx::query("UPDATE public.lis_edge_agents SET token_hash = $1, token_prefix = $2, status = 'ACTIVE', updated_at = now() WHERE id = $3 AND tenant_id = $4 AND status <> 'REVOKED'").bind(hash).bind(&prefix).bind(id).bind(ctx.tenant_id).execute(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::not_found(
            "Không tìm thấy Agent hoặc Agent đã bị thu hồi.",
        ));
    }
    let agent = vietqora_db::get_edge_agent(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy Agent."))?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "EDGE_AGENT_TOKEN_ROTATE".into(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(serde_json::json!({"agent_id": id})),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(RotateTokenResponse {
        agent: LisEdgeAgentDto::from(agent),
        raw_token: raw,
    }))
}

async fn revoke_agent(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_admin_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::revoke_edge_agent(&mut tx, id).await?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "EDGE_AGENT_REVOKE".into(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(serde_json::json!({"agent_id": id})),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"revoked": true})))
}

async fn list_channels(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<LisEdgeChannelDto>>, ApiError> {
    admin_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let rows: Vec<LisEdgeChannel> = sqlx::query_as("SELECT id, tenant_id, agent_id, equipment_id, source_type, channel_type, enabled, transport_config, dialect_profile, config_version, created_at, updated_at FROM public.lis_edge_channels WHERE tenant_id = $1 ORDER BY created_at").bind(ctx.tenant_id).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        rows.into_iter().map(LisEdgeChannelDto::from).collect(),
    ))
}

async fn create_channel(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateEdgeChannelRequest>,
) -> Result<(StatusCode, ApiResponse<LisEdgeChannelDto>), ApiError> {
    require_admin_write(&ctx)?;
    let ch = LisEdgeChannel {
        id: Uuid::new_v4(),
        tenant_id: ctx.tenant_id,
        agent_id: req.agent_id,
        equipment_id: req.equipment_id,
        source_type: req.source_type,
        channel_type: req.channel_type,
        enabled: req.enabled.unwrap_or(true),
        transport_config: serde_json::to_value(req.transport_config)
            .map_err(|_| ApiError::bad_request("transport_config không hợp lệ."))?,
        dialect_profile: serde_json::to_value(req.dialect_profile)
            .map_err(|_| ApiError::bad_request("dialect_profile không hợp lệ."))?,
        config_version: 1,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::create_edge_channel(&mut tx, &ch).await?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "EDGE_CHANNEL_CREATE".into(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(serde_json::json!({"channel_id": ch.id, "agent_id": ch.agent_id})),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(LisEdgeChannelDto::from(ch)),
    ))
}

async fn update_channel(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateEdgeChannelRequest>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_admin_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::update_edge_channel(
        &mut tx,
        id,
        req.enabled,
        req.transport_config,
        req.dialect_profile,
    )
    .await?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "EDGE_CHANNEL_UPDATE".into(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(serde_json::json!({"channel_id": id})),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"updated": true})))
}
async fn delete_channel(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_admin_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::delete_edge_channel(&mut tx, id).await?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "EDGE_CHANNEL_DELETE".into(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(serde_json::json!({"channel_id": id})),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"deleted": true})))
}
#[derive(Debug, serde::Deserialize)]
struct DryRunRequest {
    channel_id: Uuid,
    sample_frame: String,
}

#[derive(Debug, serde::Serialize)]
struct DryRunObservation {
    test_code: String,
    value: Option<f64>,
    raw_value: String,
    unit: Option<String>,
    qc_level: Option<String>,
    flag: Option<String>,
}

fn parse_number(raw: &str, decimal_separator: Option<&str>) -> Option<f64> {
    let mut value = raw.trim().to_owned();
    if let Some(separator) = decimal_separator {
        if separator == "," {
            value = value.replace('.', "").replace(',', ".");
        }
    }
    value.parse().ok()
}

fn dry_run_parse(
    profile: &serde_json::Value,
    frame: &str,
) -> Result<Vec<DryRunObservation>, ApiError> {
    vietqora_domain::assert_no_patient_segments(frame)?;
    let dialect = profile
        .get("dialect")
        .and_then(|v| v.as_str())
        .unwrap_or("CUSTOM");
    let decimal_separator = profile.get("decimal_separator").and_then(|v| v.as_str());
    let strip_flags = profile
        .get("strip_flag_chars")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let component_index = profile
        .get("test_code_component_index")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let mut observations = Vec::new();

    match dialect {
        "HL7" | "SIEMENS_ATELLICA" | "CUSTOM_REGEX" | "CUSTOM" => {
            for segment in frame.split(['\r', '\n']).filter(|s| s.starts_with("OBX|")) {
                let fields: Vec<&str> = segment.split('|').collect();
                if fields.len() <= 5 {
                    continue;
                }
                let code_parts: Vec<&str> = fields[3].split('^').collect();
                let test_code = code_parts
                    .get(component_index)
                    .copied()
                    .unwrap_or(fields[3])
                    .trim();
                let mut raw_value = fields[5].trim().to_owned();
                let flag = fields
                    .get(8)
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned);
                if strip_flags {
                    if let Some(f) = flag.as_deref() {
                        raw_value = raw_value.replace(f, "");
                    }
                }
                observations.push(DryRunObservation {
                    test_code: test_code.to_owned(),
                    value: parse_number(&raw_value, decimal_separator),
                    raw_value,
                    unit: fields.get(6).map(|s| (*s).to_owned()),
                    qc_level: None,
                    flag,
                });
            }
        }
        "ASTM_STANDARD" | "ABBOTT_ARCHITECT" | "ROCHE_COBAS" | "BECKMAN_COULTER_AU"
        | "ORTHO_CLINICAL" | "SYSMEX_XN" => {
            for record in frame.split(['\r', '\n']).filter(|s| s.starts_with('R')) {
                let fields: Vec<&str> = record.split('|').collect();
                if fields.len() <= 3 {
                    continue;
                }
                let code = fields
                    .get(2)
                    .copied()
                    .unwrap_or("")
                    .split('^')
                    .next()
                    .unwrap_or("")
                    .trim();
                let raw_value = fields.get(3).copied().unwrap_or("").trim().to_owned();
                observations.push(DryRunObservation {
                    test_code: code.to_owned(),
                    value: parse_number(&raw_value, decimal_separator),
                    raw_value,
                    unit: fields.get(4).map(|s| (*s).to_owned()),
                    qc_level: None,
                    flag: None,
                });
            }
        }
        other => {
            return Err(ApiError::validation(format!(
                "Dialect '{}' không được hỗ trợ.",
                other
            )));
        }
    }
    Ok(observations)
}

async fn channel_dry_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<DryRunRequest>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_operations_write(&ctx)?;
    vietqora_domain::assert_no_patient_segments(&req.sample_frame)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let profile: Option<serde_json::Value> = sqlx::query_scalar(
        "SELECT dialect_profile FROM public.lis_edge_channels WHERE id = $1 AND tenant_id = $2 AND enabled = true",
    )
    .bind(req.channel_id)
    .bind(ctx.tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let profile =
        profile.ok_or_else(|| ApiError::not_found("Không tìm thấy kênh đang hoạt động."))?;
    let observations = dry_run_parse(&profile, &req.sample_frame)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({
        "parsed": true,
        "persisted": false,
        "dialect": profile.get("dialect"),
        "observations": observations,
    })))
}

async fn list_mappings(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<LisChannelMappingDto>>, ApiError> {
    admin_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let rows = vietqora_db::list_mappings(&mut tx, MappingFilter::default()).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        rows.into_iter().map(LisChannelMappingDto::from).collect(),
    ))
}
async fn create_mapping(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateMappingRequest>,
) -> Result<(StatusCode, ApiResponse<LisChannelMappingDto>), ApiError> {
    require_operations_write(&ctx)?;
    let m = LisChannelMapping {
        id: Uuid::new_v4(),
        tenant_id: ctx.tenant_id,
        source_type: req.source_type,
        raw_test_code: vietqora_domain::ZeroPiiString::try_new(req.raw_test_code)?,
        qc_sample_pattern: req
            .qc_sample_pattern
            .map(vietqora_domain::ZeroPiiString::try_new)
            .transpose()?,
        raw_level_code: req
            .raw_level_code
            .map(vietqora_domain::ZeroPiiString::try_new)
            .transpose()?,
        equipment_id: req.equipment_id,
        test_id: req.test_id,
        level_no: req.level_no,
        unit_multiplier: req.unit_multiplier.unwrap_or(1.0),
        is_active: true,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::create_mapping(&mut tx, &m).await?;
    append_audit_log(&mut tx, &AuditRecordInput { module_code: "MOD-013".into(), action: "LIS_MAPPING_CREATE".into(), is_high_risk: false, before_json: None, after_json: Some(serde_json::json!({"mapping_id": m.id, "equipment_id": m.equipment_id, "test_id": m.test_id})), reason: None, ip_addr: crate::routes::auth::extract_client_ip(&headers), created_at: Utc::now() }).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(LisChannelMappingDto::from(m)),
    ))
}
async fn update_mapping(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<vietqora_domain::UpdateMappingRequest>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_operations_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::update_mapping(
        &mut tx,
        id,
        MappingPatch {
            is_active: req.is_active,
            unit_multiplier: req.unit_multiplier,
            qc_sample_pattern: req.qc_sample_pattern,
            raw_level_code: req.raw_level_code,
        },
    )
    .await?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "LIS_MAPPING_UPDATE".into(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({"mapping_id": id})),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"updated": true})))
}
async fn delete_mapping(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_operations_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::delete_mapping(&mut tx, id).await?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "LIS_MAPPING_DELETE".into(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({"mapping_id": id})),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"deleted": true})))
}

async fn list_quarantine(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(filter): Query<QuarantineFilter>,
) -> Result<ApiResponse<Vec<LisQuarantineItemDto>>, ApiError> {
    admin_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let rows = vietqora_db::list_quarantine(&mut tx, filter).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        rows.into_iter().map(LisQuarantineItemDto::from).collect(),
    ))
}
async fn reprocess_quarantine(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<ReprocessQuarantineRequest>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_operations_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::reprocess_quarantine(&mut tx, id, req.chain_id).await?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "LIS_QUARANTINE_REPROCESS".into(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({"quarantine_id": id, "chain_id": req.chain_id})),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"reprocessed": true})))
}
async fn dismiss_quarantine(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_operations_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    vietqora_db::dismiss_quarantine(&mut tx, id).await?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "LIS_QUARANTINE_DISMISS".into(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({"quarantine_id": id})),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"dismissed": true})))
}

async fn list_archive(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Result<ApiResponse<Vec<LisEdgeArchiveEntryDto>>, ApiError> {
    admin_read(&ctx)?;
    let agent = q.get("agent_id").and_then(|v| Uuid::parse_str(v).ok());
    let status = q
        .get("sync_status")
        .and_then(|v| serde_json::from_value(serde_json::Value::String(v.clone())).ok());
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let rows = vietqora_db::list_archive_entries(&mut tx, agent, status, 100, 0).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        rows.into_iter().map(LisEdgeArchiveEntryDto::from).collect(),
    ))
}
async fn list_commands(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<LisEdgeCommandDto>>, ApiError> {
    admin_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let rows: Vec<LisEdgeCommand> = sqlx::query_as("SELECT id, tenant_id, agent_id, channel_id, command_type, payload, status, result_message, created_by, created_at, completed_at FROM public.lis_edge_commands WHERE tenant_id = $1 ORDER BY created_at DESC LIMIT 100").bind(ctx.tenant_id).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        rows.into_iter().map(LisEdgeCommandDto::from).collect(),
    ))
}
async fn create_command(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateEdgeCommandRequest>,
) -> Result<(StatusCode, ApiResponse<LisEdgeCommandDto>), ApiError> {
    require_command_write(&ctx, req.command_type)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let agent_exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.lis_edge_agents WHERE id = $1 AND tenant_id = $2",
    )
    .bind(req.agent_id)
    .bind(ctx.tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    if agent_exists.is_none() {
        return Err(ApiError::not_found(
            "Không tìm thấy trạm Edge trong phòng xét nghiệm.",
        ));
    }
    if let Some(channel_id) = req.channel_id {
        let channel_exists: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM public.lis_edge_channels WHERE id = $1 AND tenant_id = $2 AND agent_id = $3",
        )
        .bind(channel_id)
        .bind(ctx.tenant_id)
        .bind(req.agent_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
        if channel_exists.is_none() {
            return Err(ApiError::not_found("Kênh không thuộc trạm Edge này."));
        }
    }
    let cmd = LisEdgeCommand {
        id: Uuid::new_v4(),
        tenant_id: ctx.tenant_id,
        agent_id: req.agent_id,
        channel_id: req.channel_id,
        command_type: req.command_type,
        payload: req.payload,
        status: vietqora_domain::EdgeCommandStatus::Pending,
        result_message: None,
        created_by: Some(ctx.user_id),
        created_at: Utc::now(),
        completed_at: None,
    };
    vietqora_db::create_edge_command(&mut tx, &cmd).await?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-013".into(),
            action: "EDGE_COMMAND_CREATE".into(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(
                serde_json::json!({"command_id": cmd.id, "command_type": cmd.command_type}),
            ),
            reason: None,
            ip_addr: crate::routes::auth::extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(LisEdgeCommandDto::from(cmd)),
    ))
}
async fn stats(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<LisBridgeStats>, ApiError> {
    admin_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let (a, t, p, q) = vietqora_db::get_lis_bridge_stats(&mut tx).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(LisBridgeStats {
        agents_online: a,
        agents_total: t,
        points_staged_today: p,
        quarantine_pending: q,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_token_has_prefix_and_hash() {
        let (raw, hash, prefix) = new_raw_token();
        assert_eq!(prefix.len(), 8);
        assert_eq!(hash.len(), 64);
        assert!(raw.starts_with(&prefix));
    }
}
