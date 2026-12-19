use chrono::{DateTime, Duration, NaiveDate, Utc};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{AlertSource, ApiError};
use vietqora_worker::{
    ActiveAlert, AlertKind, AlertSeverity, EscalationPolicy, EscalationTier, dedup_key,
    evaluate_escalation,
};

#[derive(Debug, Clone)]
pub struct ScanAlert {
    pub source_module: &'static str,
    pub entity_id: Uuid,
    pub rule_code: &'static str,
    pub severity: &'static str,
    pub is_non_dismissible: bool,
    pub message: String,
    pub occurred_at: DateTime<Utc>,
}

pub fn alert_source_from_module(module: &str) -> AlertSource {
    match module {
        "EQUIPMENT" => AlertSource::EquipmentCalibration,
        "INVENTORY" => AlertSource::InventoryFefo,
        "IQC" => AlertSource::IqcHardLock,
        "LIS" => AlertSource::LisBridge,
        "EQA" => AlertSource::Eqa,
        _ => AlertSource::CapaValidation,
    }
}

pub fn source_dedup_key(tenant_id: Uuid, alert: &ScanAlert) -> String {
    let raw = dedup_key(
        tenant_id,
        alert_source_from_module(alert.source_module),
        &alert.entity_id.to_string(),
        alert.rule_code,
    );
    if raw.len() <= 128 {
        raw
    } else {
        format!(
            "{}:{}:{}",
            alert.source_module, alert.entity_id, alert.rule_code
        )
    }
}

pub fn tier_to_level(tier: EscalationTier) -> i16 {
    match tier {
        EscalationTier::Tier1Staff => 1,
        EscalationTier::Tier2LeadQa => 2,
        EscalationTier::Tier3LabAdmin => 3,
    }
}

pub fn level_to_tier(level: i16) -> EscalationTier {
    match level {
        3.. => EscalationTier::Tier3LabAdmin,
        2 => EscalationTier::Tier2LeadQa,
        _ => EscalationTier::Tier1Staff,
    }
}

pub fn compute_next_escalation_level(
    tenant_id: Uuid,
    source_module: &str,
    first_seen_at: DateTime<Utc>,
    current_level: i16,
    now: DateTime<Utc>,
) -> i16 {
    let probe = ActiveAlert {
        id: Uuid::nil(),
        tenant_id,
        source: alert_source_from_module(source_module),
        entity_id: String::new(),
        rule_code: String::new(),
        kind: AlertKind::Violation,
        severity: AlertSeverity::High,
        message: String::new(),
        first_seen_at,
        last_seen_at: now,
        occurrence_count: 1,
        resolved_at: None,
        acknowledged_at: None,
        escalated_tier: level_to_tier(current_level),
    };
    let decision = evaluate_escalation(&probe, now, &EscalationPolicy::default());
    tier_to_level(decision.tier)
}

pub async fn scan_six_sources(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
) -> Result<Vec<ScanAlert>, ApiError> {
    let today = (Utc::now() + Duration::hours(7)).date_naive();
    let mut out = Vec::new();
    let eq = sqlx::query(
        "select id,code,status::text as status from public.equipment where tenant_id=$1 and is_deleted=false and (status in ('BROKEN','MAINTENANCE') or next_calibration_date <= $2)",
    )
    .bind(tenant_id)
    .bind(today + Duration::days(15))
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    for r in eq {
        out.push(ScanAlert {
            source_module: "EQUIPMENT",
            entity_id: r.get("id"),
            rule_code: "EQUIPMENT_CALIBRATION",
            severity: "WARNING",
            is_non_dismissible: false,
            message: format!(
                "Thiết bị {} cần xử lý/hiệu chuẩn",
                r.get::<String, _>("code")
            ),
            occurred_at: Utc::now(),
        });
    }
    let lots = sqlx::query(
        "select id,lot_number,expiry_date from public.inventory_lots where tenant_id=$1 and qty_on_hand>0 and expiry_date <= $2",
    )
    .bind(tenant_id)
    .bind(today + Duration::days(30))
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    for r in lots {
        let expired = r.get::<NaiveDate, _>("expiry_date") < today;
        out.push(ScanAlert {
            source_module: "INVENTORY",
            entity_id: r.get("id"),
            rule_code: "LOT_EXPIRY",
            severity: if expired { "CRITICAL" } else { "WARNING" },
            is_non_dismissible: expired,
            message: format!(
                "Lô hóa chất {} cận/hết hạn",
                r.get::<String, _>("lot_number")
            ),
            occurred_at: Utc::now(),
        });
    }
    let qc_lots = sqlx::query(
        "select id,lot_number,coalesce(open_expiry_date,closed_expiry_date) as eff_exp from public.qc_lots where tenant_id=$1 and is_active=true and is_deleted=false and coalesce(open_expiry_date,closed_expiry_date) <= $2",
    )
    .bind(tenant_id)
    .bind(today + Duration::days(30))
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    for r in qc_lots {
        let expired = r.get::<NaiveDate, _>("eff_exp") < today;
        out.push(ScanAlert {
            source_module: "INVENTORY",
            entity_id: r.get("id"),
            rule_code: "QC_LOT_EXPIRY",
            severity: if expired { "CRITICAL" } else { "WARNING" },
            is_non_dismissible: expired,
            message: format!("Lô QC {} cận/hết hạn", r.get::<String, _>("lot_number")),
            occurred_at: Utc::now(),
        });
    }
    let locks = sqlx::query(
        "select id,reason,created_at from public.iqc_hard_lock_events where tenant_id=$1 and event_type like 'LOCKED_%' and resolution_run_id is null",
    )
    .bind(tenant_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    for r in locks {
        out.push(ScanAlert {
            source_module: "IQC",
            entity_id: r.get("id"),
            rule_code: "IQC_HARD_LOCK_OPEN",
            severity: "CRITICAL",
            is_non_dismissible: true,
            message: r.get("reason"),
            occurred_at: r.get("created_at"),
        });
    }
    let lis = sqlx::query(
        "select id,device_name from public.edge_sync_states where tenant_id=$1 and token_revoked_at is null and (last_heartbeat_at is null or last_heartbeat_at < now()-interval '5 minutes')",
    )
    .bind(tenant_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    for r in lis {
        out.push(ScanAlert {
            source_module: "LIS",
            entity_id: r.get("id"),
            rule_code: "LIS_HEARTBEAT",
            severity: "WARNING",
            is_non_dismissible: false,
            message: format!("Mất kết nối LIS {}", r.get::<String, _>("device_name")),
            occurred_at: Utc::now(),
        });
    }
    let eqa = sqlx::query(
        "select id,round_code,due_date from public.eqa_rounds where tenant_id=$1 and phase not in ('LOCKED','VOID') and due_date <= $2",
    )
    .bind(tenant_id)
    .bind(today + Duration::days(7))
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    for r in eqa {
        let overdue = r.get::<NaiveDate, _>("due_date") < today;
        out.push(ScanAlert {
            source_module: "EQA",
            entity_id: r.get("id"),
            rule_code: "EQA_DUE",
            severity: if overdue { "CRITICAL" } else { "WARNING" },
            is_non_dismissible: overdue,
            message: format!("Đợt EQA {} đến/quá hạn", r.get::<String, _>("round_code")),
            occurred_at: Utc::now(),
        });
    }
    let capa = sqlx::query(
        "select id,ticket_code,created_at from public.capa_tickets where tenant_id=$1 and status <> 'CLOSED' and (part_a_json->>'due_date') ~ '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' and (part_a_json->>'due_date')::date < $2",
    )
    .bind(tenant_id)
    .bind(today)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    for r in capa {
        out.push(ScanAlert {
            source_module: "CAPA_VALIDATION",
            entity_id: r.get("id"),
            rule_code: "CAPA_OVERDUE",
            severity: "CRITICAL",
            is_non_dismissible: true,
            message: format!("Phiếu CAPA {} quá hạn", r.get::<String, _>("ticket_code")),
            occurred_at: r.get("created_at"),
        });
    }
    let dossiers = sqlx::query(
        "select id,dossier_code,created_at from public.validation_dossiers where tenant_id=$1 and status in ('DRAFT','REVIEW') and updated_at < now()-interval '7 days'",
    )
    .bind(tenant_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    for r in dossiers {
        out.push(ScanAlert {
            source_module: "CAPA_VALIDATION",
            entity_id: r.get("id"),
            rule_code: "VALIDATION_DOSSIER_OVERDUE",
            severity: "WARNING",
            is_non_dismissible: false,
            message: format!(
                "Hồ sơ XNGTSD {} quá hạn rà soát",
                r.get::<String, _>("dossier_code")
            ),
            occurred_at: r.get("created_at"),
        });
    }
    Ok(out)
}
