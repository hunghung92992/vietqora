//! Repository functions cho MOD-013 LIS Bridge (`WEB_SPEC.md v3.0-RS §3.5`).
//!
//! Toàn bộ truy vấn chạy qua `TenantTx` để cưỡng chế RLS. Xử lý idempotency
//! trên `lis_ingest_batches` (UNIQUE tenant_id, agent_id, idempotency_key),
//! khớp mapping ghi thẳng vào `iqc_staged_points` (source = LIS_AUTO / ANALYZER_AUTO),
//! điểm chưa khớp đưa vào `lis_quarantine_items`.

use chrono::Utc;
use uuid::Uuid;

use crate::tenant_tx::TenantTx;
use vietqora_domain::error::ApiError;
use vietqora_domain::{
    AgentStatus, AnalyzerDialectProfile, ArchiveParseStatus, ArchiveSyncStatus, ChannelType,
    EdgeCommandStatus, EdgeCommandType, IngestPoint, LisChannelMapping, LisEdgeAgent,
    LisEdgeArchiveEntry, LisEdgeChannel, LisEdgeCommand, LisQuarantineItem, MappingFilter,
    MappingPatch, QuarantineFilter, QuarantineReason, SourceType, TransportConfig, ZeroPiiString,
};

/// Kết quả ingest batch từ repo.
#[derive(Debug)]
pub struct IngestResult {
    pub batch_id: Uuid,
    pub staged: i16,
    pub quarantined: i16,
}

/// Tạo Agent Edge mới.
pub async fn create_edge_agent(
    tx: &mut TenantTx<'_>,
    agent: &LisEdgeAgent,
) -> Result<Uuid, ApiError> {
    sqlx::query(
        r#"
        INSERT INTO public.lis_edge_agents
            (id, tenant_id, device_name, token_hash, token_prefix, status, connection_info_json)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(agent.id)
    .bind(agent.tenant_id)
    .bind(agent.device_name.as_str())
    .bind(&agent.token_hash)
    .bind(&agent.token_prefix)
    .bind(agent_status_str(agent.status))
    .bind(&agent.connection_info_json)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "create_edge_agent failed");
        ApiError::database_unavailable()
    })?;

    Ok(agent.id)
}

/// Lấy Agent Edge theo ID.
pub async fn get_edge_agent(
    tx: &mut TenantTx<'_>,
    id: Uuid,
) -> Result<Option<LisEdgeAgent>, ApiError> {
    let row: Option<LisEdgeAgent> = sqlx::query_as::<_, LisEdgeAgent>(
        r#"
        SELECT id, tenant_id, device_name, token_hash, token_prefix, status,
               last_heartbeat_at, daemon_version, pending_offline_count,
               connection_info_json, created_at, updated_at
        FROM public.lis_edge_agents
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(id)
    .bind(tx.tenant_id())
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "get_edge_agent failed");
        ApiError::database_unavailable()
    })?;

    Ok(row.map(|r| LisEdgeAgent {
        id: r.id,
        tenant_id: r.tenant_id,
        device_name: ZeroPiiString::try_new(r.device_name).unwrap(), // DB already validated
        token_hash: r.token_hash,
        token_prefix: r.token_prefix,
        status: r.status,
        last_heartbeat_at: r.last_heartbeat_at,
        daemon_version: r.daemon_version,
        pending_offline_count: r.pending_offline_count,
        connection_info_json: r.connection_info_json,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }))
}

/// Lấy Agent Edge theo token_prefix (dùng cho xác thực Edge).
/// Liệt kê Agent Edge của tenant.
pub async fn list_edge_agents(tx: &mut TenantTx<'_>) -> Result<Vec<LisEdgeAgent>, ApiError> {
    let rows: Vec<LisEdgeAgent> = sqlx::query_as::<_, LisEdgeAgent>(
        r#"
        SELECT id, tenant_id, device_name, token_hash, token_prefix, status,
               last_heartbeat_at, daemon_version, pending_offline_count,
               connection_info_json, created_at, updated_at
        FROM public.lis_edge_agents
        WHERE tenant_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(tx.tenant_id())
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "list_edge_agents failed");
        ApiError::database_unavailable()
    })?;

    Ok(rows
        .into_iter()
        .map(|r| LisEdgeAgent {
            id: r.id,
            tenant_id: r.tenant_id,
            device_name: ZeroPiiString::try_new(r.device_name).unwrap(),
            token_hash: r.token_hash,
            token_prefix: r.token_prefix,
            status: r.status,
            last_heartbeat_at: r.last_heartbeat_at,
            daemon_version: r.daemon_version,
            pending_offline_count: r.pending_offline_count,
            connection_info_json: r.connection_info_json,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect())
}

/// Xoay vòng token Agent — trả về (raw_token, token_prefix).
pub async fn rotate_edge_agent_token(
    tx: &mut TenantTx<'_>,
    id: Uuid,
) -> Result<(String, String), ApiError> {
    // Generate new token (32 bytes = 64 hex chars)
    let raw_token =
        Uuid::new_v4().to_string().replace('-', "") + &Uuid::new_v4().to_string().replace('-', "");
    let token_hash = sha256_hex(&raw_token);
    let token_prefix = raw_token[..8].to_uppercase();

    let updated = sqlx::query(
        r#"
        UPDATE public.lis_edge_agents
        SET token_hash = $1, token_prefix = $2, updated_at = now()
        WHERE id = $3 AND tenant_id = $4 AND status != 'REVOKED'
        "#,
    )
    .bind(&token_hash)
    .bind(&token_prefix)
    .bind(id)
    .bind(tx.tenant_id())
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "rotate_edge_agent_token failed");
        ApiError::database_unavailable()
    })?;

    if updated.rows_affected() == 0 {
        return Err(ApiError::not_found("Agent not found or revoked"));
    }

    Ok((raw_token, token_prefix))
}

/// Thu hồi Agent Edge (chuyển status = REVOKED).
pub async fn revoke_edge_agent(tx: &mut TenantTx<'_>, id: Uuid) -> Result<(), ApiError> {
    let updated = sqlx::query(
        r#"
        UPDATE public.lis_edge_agents
        SET status = 'REVOKED', updated_at = now()
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(id)
    .bind(tx.tenant_id())
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "revoke_edge_agent failed");
        ApiError::database_unavailable()
    })?;

    if updated.rows_affected() == 0 {
        return Err(ApiError::not_found("Agent not found"));
    }

    Ok(())
}

/// Cập nhật heartbeat từ Edge Daemon.
pub async fn update_heartbeat(
    tx: &mut TenantTx<'_>,
    agent_id: Uuid,
    version: Option<String>,
    queue_depth: i32,
) -> Result<(), ApiError> {
    sqlx::query(
        r#"
        UPDATE public.lis_edge_agents
        SET last_heartbeat_at = now(),
            daemon_version = COALESCE($3, daemon_version),
            pending_offline_count = $4,
            updated_at = now()
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(agent_id)
    .bind(tx.tenant_id())
    .bind(version)
    .bind(queue_depth)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "update_heartbeat failed");
        ApiError::database_unavailable()
    })?;

    Ok(())
}

/// Tạo mapping kênh mới.
pub async fn create_mapping(
    tx: &mut TenantTx<'_>,
    m: &LisChannelMapping,
) -> Result<Uuid, ApiError> {
    sqlx::query(
        r#"
        INSERT INTO public.lis_channel_mappings
            (id, tenant_id, source_type, raw_test_code, qc_sample_pattern, raw_level_code,
             equipment_id, test_id, level_no, unit_multiplier, is_active)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        "#,
    )
    .bind(m.id)
    .bind(m.tenant_id)
    .bind(source_type_str(m.source_type))
    .bind(m.raw_test_code.as_str())
    .bind(m.qc_sample_pattern.as_ref().map(|s| s.as_str()))
    .bind(m.raw_level_code.as_ref().map(|s| s.as_str()))
    .bind(m.equipment_id)
    .bind(m.test_id)
    .bind(m.level_no)
    .bind(m.unit_multiplier)
    .bind(m.is_active)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "create_mapping failed");
        ApiError::database_unavailable()
    })?;

    Ok(m.id)
}

/// Liệt kê mapping với bộ lọc.
pub async fn list_mappings(
    tx: &mut TenantTx<'_>,
    filter: MappingFilter,
) -> Result<Vec<LisChannelMapping>, ApiError> {
    let rows: Vec<LisChannelMapping> = sqlx::query_as::<_, LisChannelMapping>(
        r#"
        SELECT id, tenant_id, source_type, raw_test_code, qc_sample_pattern, raw_level_code,
               equipment_id, test_id, level_no, unit_multiplier, is_active,
               created_at, updated_at
        FROM public.lis_channel_mappings
        WHERE tenant_id = $1
          AND ($2::varchar IS NULL OR source_type = $2)
          AND ($3::uuid IS NULL OR equipment_id = $3)
          AND ($4::uuid IS NULL OR test_id = $4)
          AND ($5::boolean IS NULL OR is_active = $5)
        ORDER BY created_at DESC
        "#,
    )
    .bind(tx.tenant_id())
    .bind(filter.source_type.map(source_type_str))
    .bind(filter.equipment_id)
    .bind(filter.test_id)
    .bind(filter.is_active)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "list_mappings failed");
        ApiError::database_unavailable()
    })?;

    Ok(rows
        .into_iter()
        .map(|r| LisChannelMapping {
            id: r.id,
            tenant_id: r.tenant_id,
            source_type: r.source_type,
            raw_test_code: ZeroPiiString::try_new(r.raw_test_code).unwrap(),
            qc_sample_pattern: r
                .qc_sample_pattern
                .map(|s| ZeroPiiString::try_new(s).unwrap()),
            raw_level_code: r.raw_level_code.map(|s| ZeroPiiString::try_new(s).unwrap()),
            equipment_id: r.equipment_id,
            test_id: r.test_id,
            level_no: r.level_no,
            unit_multiplier: r.unit_multiplier,
            is_active: r.is_active,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect())
}

/// Cập nhật mapping kênh.
pub async fn update_mapping(
    tx: &mut TenantTx<'_>,
    id: Uuid,
    patch: MappingPatch,
) -> Result<(), ApiError> {
    let exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.lis_channel_mappings WHERE id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(tx.tenant_id())
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "lookup_mapping_for_update failed");
        ApiError::database_unavailable()
    })?;
    if exists.is_none() {
        return Err(ApiError::not_found("Mapping not found"));
    }

    if let Some(v) = patch.is_active {
        sqlx::query(
            "UPDATE public.lis_channel_mappings SET is_active = $1, updated_at = now() WHERE id = $2 AND tenant_id = $3",
        )
        .bind(v)
        .bind(id)
        .bind(tx.tenant_id())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "update_mapping_is_active failed");
            ApiError::database_unavailable()
        })?;
    }
    if let Some(v) = patch.unit_multiplier {
        sqlx::query(
            "UPDATE public.lis_channel_mappings SET unit_multiplier = $1, updated_at = now() WHERE id = $2 AND tenant_id = $3",
        )
        .bind(v)
        .bind(id)
        .bind(tx.tenant_id())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "update_mapping_unit_multiplier failed");
            ApiError::database_unavailable()
        })?;
    }
    if let Some(v) = patch.qc_sample_pattern {
        sqlx::query(
            "UPDATE public.lis_channel_mappings SET qc_sample_pattern = $1, updated_at = now() WHERE id = $2 AND tenant_id = $3",
        )
        .bind(v)
        .bind(id)
        .bind(tx.tenant_id())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "update_mapping_qc_sample_pattern failed");
            ApiError::database_unavailable()
        })?;
    }
    if let Some(v) = patch.raw_level_code {
        sqlx::query(
            "UPDATE public.lis_channel_mappings SET raw_level_code = $1, updated_at = now() WHERE id = $2 AND tenant_id = $3",
        )
        .bind(v)
        .bind(id)
        .bind(tx.tenant_id())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "update_mapping_raw_level_code failed");
            ApiError::database_unavailable()
        })?;
    }

    Ok(())
}

/// Xóa mapping kênh.
pub async fn delete_mapping(tx: &mut TenantTx<'_>, id: Uuid) -> Result<(), ApiError> {
    let deleted =
        sqlx::query("DELETE FROM public.lis_channel_mappings WHERE id = $1 AND tenant_id = $2")
            .bind(id)
            .bind(tx.tenant_id())
            .execute(&mut **tx.tx_mut())
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "delete_mapping failed");
                ApiError::database_unavailable()
            })?;

    if deleted.rows_affected() == 0 {
        return Err(ApiError::not_found("Mapping not found"));
    }

    Ok(())
}

/// Tìm mapping khớp cho một điểm ingest.
async fn find_matching_mapping(
    tx: &mut TenantTx<'_>,
    source_type: SourceType,
    equipment_id: Uuid,
    raw_test_code: &str,
    qc_sample_pattern: Option<&str>,
    raw_level_code: Option<&str>,
) -> Result<Option<LisChannelMapping>, ApiError> {
    // Try exact match first
    if let (Some(qc_pattern), Some(level_code)) = (qc_sample_pattern, raw_level_code) {
        let row: Option<LisChannelMapping> = sqlx::query_as::<_, LisChannelMapping>(
            r#"
            SELECT id, tenant_id, source_type, raw_test_code, qc_sample_pattern, raw_level_code,
                   equipment_id, test_id, level_no, unit_multiplier, is_active,
                   created_at, updated_at
            FROM public.lis_channel_mappings
            WHERE tenant_id = $1
              AND source_type = $2
              AND equipment_id = $3
              AND raw_test_code = $4
              AND qc_sample_pattern = $5
              AND raw_level_code = $6
              AND is_active = true
            "#,
        )
        .bind(tx.tenant_id())
        .bind(source_type_str(source_type))
        .bind(equipment_id)
        .bind(raw_test_code)
        .bind(qc_pattern)
        .bind(level_code)
        .fetch_optional(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "find_mapping_exact failed");
            ApiError::database_unavailable()
        })?;

        if let Some(r) = row {
            return Ok(Some(LisChannelMapping {
                id: r.id,
                tenant_id: r.tenant_id,
                source_type: r.source_type,
                raw_test_code: ZeroPiiString::try_new(r.raw_test_code).unwrap(),
                qc_sample_pattern: r
                    .qc_sample_pattern
                    .map(|s| ZeroPiiString::try_new(s).unwrap()),
                raw_level_code: r.raw_level_code.map(|s| ZeroPiiString::try_new(s).unwrap()),
                equipment_id: r.equipment_id,
                test_id: r.test_id,
                level_no: r.level_no,
                unit_multiplier: r.unit_multiplier,
                is_active: r.is_active,
                created_at: r.created_at,
                updated_at: r.updated_at,
            }));
        }
    }

    // Fallback: wildcard match
    let row: Option<LisChannelMapping> = sqlx::query_as::<_, LisChannelMapping>(
        r#"
        SELECT id, tenant_id, source_type, raw_test_code, qc_sample_pattern, raw_level_code,
               equipment_id, test_id, level_no, unit_multiplier, is_active,
               created_at, updated_at
        FROM public.lis_channel_mappings
        WHERE tenant_id = $1
          AND source_type = $2
          AND equipment_id = $3
          AND raw_test_code = $4
          AND (qc_sample_pattern IS NULL OR qc_sample_pattern = '')
          AND (raw_level_code IS NULL OR raw_level_code = '')
          AND is_active = true
        LIMIT 1
        "#,
    )
    .bind(tx.tenant_id())
    .bind(source_type_str(source_type))
    .bind(equipment_id)
    .bind(raw_test_code)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "find_mapping_fallback failed");
        ApiError::database_unavailable()
    })?;

    Ok(row.map(|r| LisChannelMapping {
        id: r.id,
        tenant_id: r.tenant_id,
        source_type: r.source_type,
        raw_test_code: ZeroPiiString::try_new(r.raw_test_code).unwrap(),
        qc_sample_pattern: r
            .qc_sample_pattern
            .map(|s| ZeroPiiString::try_new(s).unwrap()),
        raw_level_code: r.raw_level_code.map(|s| ZeroPiiString::try_new(s).unwrap()),
        equipment_id: r.equipment_id,
        test_id: r.test_id,
        level_no: r.level_no,
        unit_multiplier: r.unit_multiplier,
        is_active: r.is_active,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }))
}

/// Ingest batch điểm QC từ Edge Daemon — idempotent via idempotency_key.
pub async fn ingest_batch(
    tx: &mut TenantTx<'_>,
    agent_id: Uuid,
    idempotency_key: Uuid,
    points: Vec<IngestPoint>,
) -> Result<IngestResult, ApiError> {
    let batch_id = Uuid::new_v4();
    let received_at = Utc::now();

    // Try insert new batch
    let insert_result = sqlx::query_as::<_, (Uuid,)>(
        r#"
        INSERT INTO public.lis_ingest_batches
            (id, tenant_id, agent_id, idempotency_key, status, points_received, received_at)
        VALUES
            ($1, $2, $3, $4, 'PENDING', $5, $6)
        ON CONFLICT (tenant_id, agent_id, idempotency_key) DO NOTHING
        RETURNING id
        "#,
    )
    .bind(batch_id)
    .bind(tx.tenant_id())
    .bind(agent_id)
    .bind(idempotency_key)
    .bind(points.len() as i16)
    .bind(received_at)
    .fetch_optional(&mut **tx.tx_mut())
    .await;

    let existing_batch_id = match insert_result {
        Ok(Some(row)) => row.0,
        Ok(None) => {
            // Conflict - fetch existing
            let row: (Uuid, Option<i16>, Option<i16>) = sqlx::query_as(
                "SELECT id, points_staged, points_quarantined FROM public.lis_ingest_batches WHERE tenant_id = $1 AND agent_id = $2 AND idempotency_key = $3",
            )
            .bind(tx.tenant_id())
            .bind(agent_id)
            .bind(idempotency_key)
            .fetch_one(&mut **tx.tx_mut())
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "fetch_existing_batch failed");
                ApiError::database_unavailable()
            })?;

            return Ok(IngestResult {
                batch_id: row.0,
                staged: row.1.unwrap_or(0),
                quarantined: row.2.unwrap_or(0),
            });
        }
        Err(e) => {
            tracing::error!(error = %e, "insert_ingest_batch failed");
            return Err(ApiError::database_unavailable());
        }
    };

    // Process each point against its explicit parser-provided mapping key.
    let mut staged_count: i16 = 0;
    let mut quarantined_count: i16 = 0;

    for point in points {
        // `iqc_staged_points.source_message_id` has a composite FK to the legacy
        // LIS message table.  Edge frames are already scrubbed before ingest, so
        // create a minimal Zero-PII PARSED envelope when the edge has not created
        // the message row yet.  This preserves the existing M18 relation without
        // weakening its NOT NULL/FK contract.
        sqlx::query(
            r#"
            INSERT INTO public.lis_device_messages
                (id, tenant_id, equipment_id, raw_payload, parse_status)
            VALUES ($1, $2, $3, $4, 'PARSED')
            ON CONFLICT (tenant_id, id) DO NOTHING
            "#,
        )
        .bind(point.source_message_id)
        .bind(tx.tenant_id())
        .bind(point.equipment_id)
        .bind(format!(
            "VIETQORA_EDGE|{}|{}",
            point.source.as_str(),
            point.raw_test_code
        ))
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "ensure_lis_device_message failed");
            ApiError::validation(format!("Không thể ghi bản tin LIS: {e}"))
        })?;

        // Find mapping for this point's test code
        // The raw_test_code would come from the parsed message
        // For now use a placeholder - in reality this comes from the Edge Daemon parser
        let mapping = find_matching_mapping(
            tx,
            point.source,
            point.equipment_id,
            &point.raw_test_code,
            point.qc_sample_pattern.as_deref(),
            point.raw_level_code.as_deref(),
        )
        .await?;

        match mapping {
            Some(m) => {
                let adjusted_value = point.value.map(|v| v * m.unit_multiplier);

                sqlx::query(
                    r#"
                    INSERT INTO public.iqc_staged_points
                        (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, value, qual_value)
                    VALUES
                        ($1, $2, $3, $4, $5, $6, $7, $8)
                    "#,
                )
                .bind(tx.tenant_id())
                .bind(existing_batch_id)
                .bind(point.chain_id)
                .bind(point.source.as_staged_source())
                .bind(point.source_message_id)
                .bind(point.measured_at)
                .bind(adjusted_value)
                .bind(point.qual_value)
                .execute(&mut **tx.tx_mut())
                .await
                .map_err(|e| {
                    tracing::error!(error = %e, "insert_staged_point failed");
                    ApiError::validation(format!("Không thể ghi điểm IQC staging: {e}"))
                })?;

                staged_count += 1;
            }
            None => {
                sqlx::query(
                    r#"
                    INSERT INTO public.lis_quarantine_items
                        (id, tenant_id, batch_id, chain_id, source, source_message_id,
                         measured_at, value, qual_value, reason)
                    VALUES
                        ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'NO_MAPPING')
                    "#,
                )
                .bind(Uuid::new_v4())
                .bind(tx.tenant_id())
                .bind(existing_batch_id)
                .bind(point.chain_id)
                .bind(source_type_str(point.source))
                .bind(point.source_message_id)
                .bind(point.measured_at)
                .bind(point.value)
                .bind(point.qual_value)
                .execute(&mut **tx.tx_mut())
                .await
                .map_err(|e| {
                    tracing::error!(error = %e, "insert_quarantine failed");
                    ApiError::validation(format!("Không thể ghi quarantine: {e}"))
                })?;

                quarantined_count += 1;
            }
        }
    }

    // Close the batch through the tenant-scoped SECURITY DEFINER helper: the
    // table stays INSERT-only for the API role.
    sqlx::query("SELECT app.commit_lis_ingest_batch($1, $2, $3)")
        .bind(existing_batch_id)
        .bind(staged_count)
        .bind(quarantined_count)
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "commit_lis_ingest_batch failed");
            ApiError::database_unavailable()
        })?;

    Ok(IngestResult {
        batch_id: existing_batch_id,
        staged: staged_count,
        quarantined: quarantined_count,
    })
}

/// Liệt kê quarantine items với bộ lọc.
pub async fn list_quarantine(
    tx: &mut TenantTx<'_>,
    filter: QuarantineFilter,
) -> Result<Vec<LisQuarantineItem>, ApiError> {
    let rows: Vec<LisQuarantineItem> = sqlx::query_as::<_, LisQuarantineItem>(
        r#"
        SELECT id, tenant_id, batch_id, chain_id, source, source_message_id,
               measured_at, value, qual_value, reason, ingested_at, reprocessed_at,
               created_at, updated_at
        FROM public.lis_quarantine_items
        WHERE tenant_id = $1
          AND ($2::varchar IS NULL OR reason = $2)
          AND ($3::varchar IS NULL OR source = $3)
          AND ($4::uuid IS NULL OR chain_id = $4)
          AND ($5::timestamptz IS NULL OR ingested_at >= $5)
          AND ($6::timestamptz IS NULL OR ingested_at <= $6)
        ORDER BY ingested_at DESC
        LIMIT $7 OFFSET $8
        "#,
    )
    .bind(tx.tenant_id())
    .bind(filter.reason.map(QuarantineReason::as_str))
    .bind(filter.source.map(source_type_str))
    .bind(filter.chain_id)
    .bind(filter.from_date)
    .bind(filter.to_date)
    .bind(filter.limit.unwrap_or(100))
    .bind(filter.offset.unwrap_or(0))
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "list_quarantine failed");
        ApiError::database_unavailable()
    })?;

    Ok(rows
        .into_iter()
        .map(|r| LisQuarantineItem {
            id: r.id,
            tenant_id: r.tenant_id,
            batch_id: r.batch_id,
            chain_id: r.chain_id,
            source: r.source,
            source_message_id: r.source_message_id,
            measured_at: r.measured_at,
            value: r.value,
            qual_value: r.qual_value,
            reason: r.reason,
            ingested_at: r.ingested_at,
            reprocessed_at: r.reprocessed_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect())
}

/// Xử lý lại quarantine item — chuyển sang iqc_staged_points với chain_id mới.
pub async fn reprocess_quarantine(
    tx: &mut TenantTx<'_>,
    id: Uuid,
    chain_id: Uuid,
) -> Result<(), ApiError> {
    // Get quarantine item
    let item: LisQuarantineItem = sqlx::query_as::<_, LisQuarantineItem>(
        r#"
        SELECT id, tenant_id, batch_id, chain_id, source, source_message_id,
               measured_at, value, qual_value, reason, ingested_at, reprocessed_at,
               created_at, updated_at
        FROM public.lis_quarantine_items
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(id)
    .bind(tx.tenant_id())
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "get_quarantine_item failed");
        ApiError::database_unavailable()
    })?
    .ok_or(ApiError::not_found("Quarantine item not found"))?;

    // Insert into iqc_staged_points with new chain_id
    sqlx::query(
        r#"
        INSERT INTO public.iqc_staged_points
            (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, value, qual_value)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(tx.tenant_id())
    .bind(item.batch_id)
    .bind(chain_id)
    .bind(item.source.as_staged_source())
    .bind(item.source_message_id)
    .bind(item.measured_at)
    .bind(item.value)
    .bind(item.qual_value)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "insert_staged_point_reprocess failed");
        ApiError::database_unavailable()
    })?;

    // Mark quarantine as reprocessed
    sqlx::query(
        r#"
        UPDATE public.lis_quarantine_items
        SET chain_id = $1, reprocessed_at = now(), updated_at = now()
        WHERE id = $2 AND tenant_id = $3
        "#,
    )
    .bind(chain_id)
    .bind(id)
    .bind(tx.tenant_id())
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "update_quarantine_reprocessed failed");
        ApiError::database_unavailable()
    })?;

    Ok(())
}

/// Bỏ qua quarantine item.
pub async fn dismiss_quarantine(tx: &mut TenantTx<'_>, id: Uuid) -> Result<(), ApiError> {
    let updated = sqlx::query(
        r#"
        UPDATE public.lis_quarantine_items
        SET reprocessed_at = now(), updated_at = now()
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(id)
    .bind(tx.tenant_id())
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "dismiss_quarantine failed");
        ApiError::database_unavailable()
    })?;

    if updated.rows_affected() == 0 {
        return Err(ApiError::not_found("Quarantine item not found"));
    }

    Ok(())
}

/// Tạo kênh Edge mới.
pub async fn create_edge_channel(
    tx: &mut TenantTx<'_>,
    ch: &LisEdgeChannel,
) -> Result<Uuid, ApiError> {
    sqlx::query(
        r#"
        INSERT INTO public.lis_edge_channels
            (id, tenant_id, agent_id, equipment_id, source_type, channel_type,
             enabled, transport_config, dialect_profile, config_version)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(ch.id)
    .bind(ch.tenant_id)
    .bind(ch.agent_id)
    .bind(ch.equipment_id)
    .bind(source_type_str(ch.source_type))
    .bind(channel_type_str(ch.channel_type))
    .bind(ch.enabled)
    .bind(&ch.transport_config)
    .bind(&ch.dialect_profile)
    .bind(ch.config_version)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "create_edge_channel failed");
        ApiError::database_unavailable()
    })?;

    Ok(ch.id)
}

/// Lấy kênh Edge theo agent.
pub async fn list_edge_channels_by_agent(
    tx: &mut TenantTx<'_>,
    agent_id: Uuid,
) -> Result<Vec<LisEdgeChannel>, ApiError> {
    let rows: Vec<LisEdgeChannel> = sqlx::query_as::<_, LisEdgeChannel>(
        r#"
        SELECT id, tenant_id, agent_id, equipment_id, source_type, channel_type, enabled,
               transport_config, dialect_profile, config_version,
               created_at, updated_at
        FROM public.lis_edge_channels
        WHERE tenant_id = $1 AND agent_id = $2
        ORDER BY created_at
        "#,
    )
    .bind(tx.tenant_id())
    .bind(agent_id)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "list_edge_channels_by_agent failed");
        ApiError::database_unavailable()
    })?;

    Ok(rows
        .into_iter()
        .map(|r| LisEdgeChannel {
            id: r.id,
            tenant_id: r.tenant_id,
            agent_id: r.agent_id,
            equipment_id: r.equipment_id,
            source_type: r.source_type,
            channel_type: r.channel_type,
            enabled: r.enabled,
            transport_config: r.transport_config,
            dialect_profile: r.dialect_profile,
            config_version: r.config_version,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect())
}

/// Cập nhật kênh Edge.
pub async fn update_edge_channel(
    tx: &mut TenantTx<'_>,
    id: Uuid,
    enabled: Option<bool>,
    transport_config: Option<TransportConfig>,
    dialect_profile: Option<AnalyzerDialectProfile>,
) -> Result<(), ApiError> {
    let exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.lis_edge_channels WHERE id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(tx.tenant_id())
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "lookup_edge_channel_for_update failed");
        ApiError::database_unavailable()
    })?;
    if exists.is_none() {
        return Err(ApiError::not_found("Edge channel not found"));
    }

    if let Some(v) = enabled {
        sqlx::query(
            "UPDATE public.lis_edge_channels SET enabled = $1, updated_at = now() WHERE id = $2 AND tenant_id = $3",
        )
        .bind(v)
        .bind(id)
        .bind(tx.tenant_id())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "update_channel_enabled failed");
            ApiError::database_unavailable()
        })?;
    }
    if let Some(v) = transport_config {
        sqlx::query(
            "UPDATE public.lis_edge_channels SET transport_config = $1, updated_at = now() WHERE id = $2 AND tenant_id = $3",
        )
        .bind(serde_json::to_value(v).unwrap())
        .bind(id)
        .bind(tx.tenant_id())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "update_channel_transport failed");
            ApiError::database_unavailable()
        })?;
    }
    if let Some(v) = dialect_profile {
        sqlx::query(
            "UPDATE public.lis_edge_channels SET dialect_profile = $1, config_version = config_version + 1, updated_at = now() WHERE id = $2 AND tenant_id = $3",
        )
        .bind(serde_json::to_value(v).unwrap())
        .bind(id)
        .bind(tx.tenant_id())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "update_channel_dialect failed");
            ApiError::database_unavailable()
        })?;
    }

    Ok(())
}

/// Xóa kênh Edge.
pub async fn delete_edge_channel(tx: &mut TenantTx<'_>, id: Uuid) -> Result<(), ApiError> {
    let deleted =
        sqlx::query("DELETE FROM public.lis_edge_channels WHERE id = $1 AND tenant_id = $2")
            .bind(id)
            .bind(tx.tenant_id())
            .execute(&mut **tx.tx_mut())
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "delete_edge_channel failed");
                ApiError::database_unavailable()
            })?;

    if deleted.rows_affected() == 0 {
        return Err(ApiError::not_found("Edge channel not found"));
    }

    Ok(())
}

/// Tạo lệnh Edge (Admin).
pub async fn create_edge_command(
    tx: &mut TenantTx<'_>,
    cmd: &LisEdgeCommand,
) -> Result<Uuid, ApiError> {
    sqlx::query(
        r#"
        INSERT INTO public.lis_edge_commands
            (id, tenant_id, agent_id, channel_id, command_type, payload, created_by)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(cmd.id)
    .bind(cmd.tenant_id)
    .bind(cmd.agent_id)
    .bind(cmd.channel_id)
    .bind(command_type_str(cmd.command_type))
    .bind(&cmd.payload)
    .bind(cmd.created_by)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "create_edge_command failed");
        ApiError::database_unavailable()
    })?;

    Ok(cmd.id)
}

/// Lấy lệnh PENDING cho agent (dùng khi heartbeat trả về commands).
pub async fn get_pending_commands_for_agent(
    tx: &mut TenantTx<'_>,
    agent_id: Uuid,
) -> Result<Vec<LisEdgeCommand>, ApiError> {
    // Claim rows while holding row locks. `SKIP LOCKED` ensures two concurrent
    // heartbeats cannot dispatch the same command.
    let commands: Vec<LisEdgeCommand> = sqlx::query_as::<_, LisEdgeCommand>(
        r#"
        WITH claimed AS (
          SELECT id
          FROM public.lis_edge_commands
          WHERE tenant_id = $1 AND agent_id = $2 AND status = 'PENDING'
          ORDER BY created_at
          FOR UPDATE SKIP LOCKED
        )
        UPDATE public.lis_edge_commands c
        SET status = 'DISPATCHED'
        FROM claimed
        WHERE c.id = claimed.id
        RETURNING c.id, c.tenant_id, c.agent_id, c.channel_id, c.command_type,
                  c.payload, c.status, c.result_message, c.created_by,
                  c.created_at, c.completed_at
        "#,
    )
    .bind(tx.tenant_id())
    .bind(agent_id)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "claim_pending_commands failed");
        ApiError::database_unavailable()
    })?;

    Ok(commands)
}

/// ACK lệnh từ Edge Daemon.
pub async fn ack_edge_command(
    tx: &mut TenantTx<'_>,
    agent_id: Uuid,
    id: Uuid,
    status: EdgeCommandStatus,
    result_message: Option<String>,
) -> Result<(), ApiError> {
    let completed_at = if matches!(
        status,
        EdgeCommandStatus::Succeeded | EdgeCommandStatus::Failed
    ) {
        Some(Utc::now())
    } else {
        None
    };

    let updated = sqlx::query(
        r#"
        UPDATE public.lis_edge_commands
        SET status = $1, result_message = $2, completed_at = $3, updated_at = now()
        WHERE id = $4 AND tenant_id = $5 AND agent_id = $6 AND status = 'DISPATCHED'
        "#,
    )
    .bind(command_status_str(status))
    .bind(result_message)
    .bind(completed_at)
    .bind(id)
    .bind(tx.tenant_id())
    .bind(agent_id)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "ack_edge_command failed");
        ApiError::database_unavailable()
    })?;

    if updated.rows_affected() == 0 {
        return Err(ApiError::conflict(
            "Lệnh không thuộc trạm Edge hoặc đã được ACK.",
        ));
    }

    Ok(())
}

/// Lưu archive entry từ Edge Daemon.
pub async fn create_archive_entry(
    tx: &mut TenantTx<'_>,
    entry: &LisEdgeArchiveEntry,
) -> Result<Uuid, ApiError> {
    let row = sqlx::query_as::<_, (Uuid,)>(
        r#"
        INSERT INTO public.lis_edge_archive_entries
            (id, tenant_id, agent_id, channel_id, local_archive_id, received_at,
             transport_meta, scrubbed_payload, parse_status, sync_status, error_reason, retention_until)
        VALUES
            ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        ON CONFLICT (tenant_id, local_archive_id) DO NOTHING
        RETURNING id
        "#,
    )
    .bind(entry.id)
    .bind(entry.tenant_id)
    .bind(entry.agent_id)
    .bind(entry.channel_id)
    .bind(&entry.local_archive_id)
    .bind(entry.received_at)
    .bind(&entry.transport_meta)
    .bind(&entry.scrubbed_payload)
    .bind(archive_parse_status_str(entry.parse_status))
    .bind(archive_sync_status_str(entry.sync_status))
    .bind(&entry.error_reason)
    .bind(entry.retention_until)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "create_archive_entry failed");
        ApiError::database_unavailable()
    })?
    .ok_or(ApiError::conflict("Archive entry already exists"))?;

    Ok(row.0)
}

/// Lấy danh sách archive entries.
pub async fn list_archive_entries(
    tx: &mut TenantTx<'_>,
    agent_id: Option<Uuid>,
    sync_status: Option<ArchiveSyncStatus>,
    limit: i64,
    offset: i64,
) -> Result<Vec<LisEdgeArchiveEntry>, ApiError> {
    let rows: Vec<LisEdgeArchiveEntry> = sqlx::query_as::<_, LisEdgeArchiveEntry>(
        r#"
        SELECT id, tenant_id, agent_id, channel_id, local_archive_id, received_at,
               transport_meta, scrubbed_payload, parse_status, sync_status, error_reason,
               retention_until, created_at, updated_at
        FROM public.lis_edge_archive_entries
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR agent_id = $2)
          AND ($3::varchar IS NULL OR sync_status = $3)
        ORDER BY received_at DESC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(tx.tenant_id())
    .bind(agent_id)
    .bind(sync_status.map(ArchiveSyncStatus::as_str))
    .bind(limit)
    .bind(offset)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "list_archive_entries failed");
        ApiError::database_unavailable()
    })?;

    Ok(rows
        .into_iter()
        .map(|r| LisEdgeArchiveEntry {
            id: r.id,
            tenant_id: r.tenant_id,
            agent_id: r.agent_id,
            channel_id: r.channel_id,
            local_archive_id: r.local_archive_id,
            received_at: r.received_at,
            transport_meta: r.transport_meta,
            scrubbed_payload: r.scrubbed_payload,
            parse_status: r.parse_status,
            sync_status: r.sync_status,
            error_reason: r.error_reason,
            retention_until: r.retention_until,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect())
}

/// Stats cho dashboard LIS Bridge.
pub async fn get_lis_bridge_stats(tx: &mut TenantTx<'_>) -> Result<(i64, i64, i64, i64), ApiError> {
    let agents_online: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM public.lis_edge_agents WHERE tenant_id = $1 AND status = 'ACTIVE' AND last_heartbeat_at > now() - interval '5 minutes'",
    )
    .bind(tx.tenant_id())
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "stats_agents_online failed");
        ApiError::database_unavailable()
    })?
    ;

    let agents_total: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM public.lis_edge_agents WHERE tenant_id = $1",
    )
    .bind(tx.tenant_id())
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "stats_agents_total failed");
        ApiError::database_unavailable()
    })?;

    let points_staged_today: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM public.iqc_staged_points WHERE tenant_id = $1 AND source IN ('LIS_AUTO', 'ANALYZER_AUTO') AND created_at >= CURRENT_DATE",
    )
    .bind(tx.tenant_id())
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "stats_points_staged failed");
        ApiError::database_unavailable()
    })?
    ;

    let quarantine_pending: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM public.lis_quarantine_items WHERE tenant_id = $1 AND reprocessed_at IS NULL",
    )
    .bind(tx.tenant_id())
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "stats_quarantine failed");
        ApiError::database_unavailable()
    })?
    ;

    Ok((
        agents_online,
        agents_total,
        points_staged_today,
        quarantine_pending,
    ))
}

fn agent_status_str(status: AgentStatus) -> &'static str {
    match status {
        AgentStatus::Offline => "OFFLINE",
        AgentStatus::Active => "ACTIVE",
        AgentStatus::Revoked => "REVOKED",
    }
}

fn source_type_str(source: SourceType) -> &'static str {
    source.as_str()
}

fn channel_type_str(channel: ChannelType) -> &'static str {
    match channel {
        ChannelType::Serial => "SERIAL",
        ChannelType::TcpServer => "TCP_SERVER",
        ChannelType::TcpClient => "TCP_CLIENT",
        ChannelType::DropFolder => "DROP_FOLDER",
    }
}

fn command_type_str(command: EdgeCommandType) -> &'static str {
    match command {
        EdgeCommandType::ReplayArchive => "REPLAY_ARCHIVE",
        EdgeCommandType::TestPort => "TEST_PORT",
        EdgeCommandType::ReloadConfig => "RELOAD_CONFIG",
    }
}

fn command_status_str(status: EdgeCommandStatus) -> &'static str {
    match status {
        EdgeCommandStatus::Pending => "PENDING",
        EdgeCommandStatus::Dispatched => "DISPATCHED",
        EdgeCommandStatus::Succeeded => "SUCCEEDED",
        EdgeCommandStatus::Failed => "FAILED",
    }
}

fn archive_parse_status_str(status: ArchiveParseStatus) -> &'static str {
    match status {
        ArchiveParseStatus::Captured => "CAPTURED",
        ArchiveParseStatus::Parsed => "PARSED",
        ArchiveParseStatus::ParseFailed => "PARSE_FAILED",
    }
}

fn archive_sync_status_str(status: ArchiveSyncStatus) -> &'static str {
    status.as_str()
}

/// Helper: SHA-256 hex.
fn sha256_hex(input: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}
