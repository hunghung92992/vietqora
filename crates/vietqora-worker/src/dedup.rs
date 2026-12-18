use std::collections::HashMap;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use vietqora_domain::AlertSource;

use crate::types::{ActiveAlert, AlertCandidate, DedupPlan};

pub fn dedup_key(tenant_id: Uuid, source: AlertSource, entity_id: &str, rule_code: &str) -> String {
    format!("{tenant_id}:{source:?}:{entity_id}:{rule_code}")
}

pub fn can_manually_dismiss(alert: &ActiveAlert) -> bool {
    !alert.kind.is_source_locked()
}

pub fn merge_alert_batch(
    existing: &[ActiveAlert],
    incoming: &[AlertCandidate],
    now: DateTime<Utc>,
    window_minutes: i64,
) -> DedupPlan {
    let window = chrono::Duration::minutes(window_minutes.max(0));
    let mut alerts = existing.to_vec();
    let mut index: HashMap<(Uuid, AlertSource, String, String), usize> = HashMap::new();
    for (position, alert) in alerts.iter().enumerate() {
        if alert.resolved_at.is_none() {
            index.insert(
                (
                    alert.tenant_id,
                    alert.source,
                    alert.entity_id.clone(),
                    alert.rule_code.clone(),
                ),
                position,
            );
        }
    }
    let mut inserted = 0;
    let mut merged = 0;
    for candidate in incoming {
        let key = (
            candidate.tenant_id,
            candidate.source,
            candidate.entity_id.clone(),
            candidate.rule_code.clone(),
        );
        let matching = index.get(&key).copied().filter(|position| {
            let alert = &alerts[*position];
            alert.resolved_at.is_none() && now.signed_duration_since(alert.last_seen_at) <= window
        });
        if let Some(position) = matching {
            let alert = &mut alerts[position];
            alert.last_seen_at = now.max(candidate.occurred_at);
            alert.occurrence_count = alert.occurrence_count.saturating_add(1);
            if candidate.severity > alert.severity {
                alert.severity = candidate.severity;
            }
            if !candidate.message.is_empty() {
                alert.message = candidate.message.clone();
            }
            merged += 1;
        } else {
            let alert = ActiveAlert {
                id: candidate.id,
                tenant_id: candidate.tenant_id,
                source: candidate.source,
                entity_id: candidate.entity_id.clone(),
                rule_code: candidate.rule_code.clone(),
                kind: candidate.kind,
                severity: candidate.severity,
                message: candidate.message.clone(),
                first_seen_at: candidate.occurred_at,
                last_seen_at: candidate.occurred_at,
                occurrence_count: 1,
                resolved_at: None,
                acknowledged_at: None,
                escalated_tier: crate::types::EscalationTier::Tier1Staff,
            };
            index.insert(key, alerts.len());
            alerts.push(alert);
            inserted += 1;
        }
    }
    DedupPlan {
        alerts,
        inserted,
        merged,
    }
}
