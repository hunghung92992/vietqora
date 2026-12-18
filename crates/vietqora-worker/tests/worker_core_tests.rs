use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use uuid::Uuid;

use vietqora_domain::{AlertSource, RoleCode};
use vietqora_worker::*;

fn candidate(
    tenant_id: Uuid,
    source: AlertSource,
    severity: AlertSeverity,
    kind: AlertKind,
) -> AlertCandidate {
    AlertCandidate {
        id: Uuid::new_v4(),
        tenant_id,
        source,
        entity_id: "EQ-1".into(),
        rule_code: "R-1".into(),
        kind,
        severity,
        message: "technical alert".into(),
        occurred_at: ts(0),
    }
}

fn ts(minutes: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(minutes * 60, 0)
        .single()
        .unwrap_or_default()
}

fn active(candidate: AlertCandidate) -> ActiveAlert {
    ActiveAlert {
        id: candidate.id,
        tenant_id: candidate.tenant_id,
        source: candidate.source,
        entity_id: candidate.entity_id,
        rule_code: candidate.rule_code,
        kind: candidate.kind,
        severity: candidate.severity,
        message: candidate.message,
        first_seen_at: candidate.occurred_at,
        last_seen_at: candidate.occurred_at,
        occurrence_count: 1,
        resolved_at: None,
        acknowledged_at: None,
        escalated_tier: EscalationTier::Tier1Staff,
    }
}

#[test]
fn deduplicates_same_tenant_but_keeps_tenants_separate() {
    let one = Uuid::new_v4();
    let two = Uuid::new_v4();
    let first = candidate(
        one,
        AlertSource::Eqa,
        AlertSeverity::Low,
        AlertKind::ReviewDue,
    );
    let result = merge_alert_batch(
        &[active(first.clone())],
        &[
            candidate(
                one,
                AlertSource::Eqa,
                AlertSeverity::High,
                AlertKind::ReviewDue,
            ),
            candidate(
                two,
                AlertSource::Eqa,
                AlertSeverity::Low,
                AlertKind::ReviewDue,
            ),
        ],
        ts(5),
        10,
    );
    assert_eq!(result.merged, 1);
    assert_eq!(result.inserted, 1);
    assert_eq!(
        result
            .alerts
            .iter()
            .find(|a| a.tenant_id == one)
            .map(|a| a.severity),
        Some(AlertSeverity::High)
    );
}

#[test]
fn source_locked_alerts_cannot_be_manually_dismissed() {
    let tenant = Uuid::new_v4();
    for kind in [AlertKind::HardLock, AlertKind::Overdue] {
        assert!(!can_manually_dismiss(&active(candidate(
            tenant,
            AlertSource::IqcHardLock,
            AlertSeverity::Critical,
            kind
        ))));
    }
}

#[test]
fn escalation_reaches_three_tiers_and_stops_after_resolution() {
    let tenant = Uuid::new_v4();
    let mut alert = active(candidate(
        tenant,
        AlertSource::CapaValidation,
        AlertSeverity::High,
        AlertKind::Violation,
    ));
    let policy = EscalationPolicy {
        tier2_after_minutes: 30,
        tier3_after_minutes: 120,
    };
    assert_eq!(
        evaluate_escalation(&alert, ts(10), &policy).target_roles,
        vec![RoleCode::LabStaff]
    );
    alert.first_seen_at = ts(0);
    alert.escalated_tier = EscalationTier::Tier2LeadQa;
    assert_eq!(
        evaluate_escalation(&alert, ts(40), &policy).tier,
        EscalationTier::Tier2LeadQa
    );
    assert_eq!(
        evaluate_escalation(&alert, ts(130), &policy).target_roles,
        vec![RoleCode::LabAdmin]
    );
    alert.resolved_at = Some(ts(140));
    assert!(!evaluate_escalation(&alert, ts(300), &policy).should_notify_immediately);
}

#[test]
fn quiet_hours_use_vietnam_time_and_bypass_critical() {
    let tenant = Uuid::new_v4();
    let alert = active(candidate(
        tenant,
        AlertSource::InventoryFefo,
        AlertSeverity::Low,
        AlertKind::ExpiringSoon,
    ));
    let cfg = QuietHoursConfig::default();
    let at_2200 = Utc
        .with_ymd_and_hms(2026, 1, 1, 15, 0, 0)
        .single()
        .unwrap_or_default();
    let at_0600 = Utc
        .with_ymd_and_hms(2026, 1, 1, 23, 0, 0)
        .single()
        .unwrap_or_default();
    assert!(
        matches!(decide_delivery(&alert, at_2200, &cfg), DeliveryDecision::DeferUntil(value) if value == Utc.with_ymd_and_hms(2026, 1, 2, 0, 30, 0).single().unwrap_or_default())
    );
    let at_2159 = Utc
        .with_ymd_and_hms(2026, 1, 1, 14, 59, 0)
        .single()
        .unwrap_or_default();
    let at_0559 = Utc
        .with_ymd_and_hms(2026, 1, 1, 22, 59, 0)
        .single()
        .unwrap_or_default();
    assert_eq!(
        decide_delivery(&alert, at_2159, &cfg),
        DeliveryDecision::DeliverNow
    );
    assert!(matches!(
        decide_delivery(&alert, at_0559, &cfg),
        DeliveryDecision::DeferUntil(_)
    ));
    assert_eq!(
        decide_delivery(&alert, at_0600, &cfg),
        DeliveryDecision::DeliverNow
    );
    let critical = active(candidate(
        tenant,
        AlertSource::InventoryFefo,
        AlertSeverity::Critical,
        AlertKind::ExpiringSoon,
    ));
    assert_eq!(
        decide_delivery(&critical, at_2200, &cfg),
        DeliveryDecision::DeliverNow
    );
}

#[test]
fn digest_has_all_sources_and_rejects_pii() {
    let tenant = Uuid::new_v4();
    let alerts = AlertSource::ALL
        .into_iter()
        .map(|source| {
            active(candidate(
                tenant,
                source,
                AlertSeverity::Low,
                AlertKind::ReviewDue,
            ))
        })
        .collect::<Vec<_>>();
    let digest = build_daily_digest(
        tenant,
        NaiveDate::from_ymd_opt(2026, 1, 1).unwrap_or_default(),
        &alerts,
        &[],
    )
    .unwrap_or_else(|_| panic!("digest should pass"));
    assert_eq!(digest.source_counts.len(), 6);
    let mut bad = alerts;
    bad[0].message = "PID|1||bad".into();
    assert_eq!(
        build_daily_digest(tenant, digest.date_vn, &bad, &[]),
        Err(WorkerError::PiiRejected)
    );
    bad[0].message = "mã 079 095 0123".into();
    assert_eq!(
        build_daily_digest(tenant, digest.date_vn, &bad, &[]),
        Err(WorkerError::PiiRejected)
    );
}

#[test]
fn ics_uses_crlf_and_utf8_safe_folding_and_rejects_injection() {
    let item = CalendarItem {
        uid: Uuid::new_v4(),
        starts_at: ts(0),
        ends_at: ts(60),
        summary: "Cảnh báo thiết bị kiểm chuẩn ".repeat(10),
        description: "Mô tả kỹ thuật".into(),
        category: "QA".into(),
    };
    let ics = export_calendar_ics("Lịch XN", &[item]).unwrap_or_default();
    assert!(ics.contains("\r\n") && !ics.contains("\n\n"));
    for line in ics.split("\r\n").filter(|line| !line.is_empty()) {
        assert!(line.len() <= 75);
    }
    let escaped = export_calendar_ics("safe\r\nX-EVIL:1", &[]).unwrap_or_default();
    assert!(escaped.contains("X-WR-CALNAME:safe\\nX-EVIL:1"));
    assert!(!escaped.contains("\r\nX-EVIL:1"));
}

#[test]
fn restore_drill_is_fail_closed_across_five_dimensions() {
    let pass = RestoreDrillChecks {
        db_migration: true,
        s3_integrity: true,
        rls_isolation: true,
        audit_and_snapshot: true,
        auth_jwks_revocation: true,
    };
    assert!(verify_restore_drill_5dim(pass).overall_passed);
    let fail = RestoreDrillChecks {
        auth_jwks_revocation: false,
        ..pass
    };
    let report = verify_restore_drill_5dim(fail);
    assert!(!report.overall_passed);
    assert_eq!(report.audit_action, "RESTORE_FAILED");
}
