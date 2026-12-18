use chrono::{DateTime, Utc};

use vietqora_domain::RoleCode;

use crate::types::{ActiveAlert, EscalationDecision, EscalationPolicy, EscalationTier};

pub fn evaluate_escalation(
    alert: &ActiveAlert,
    now: DateTime<Utc>,
    policy: &EscalationPolicy,
) -> EscalationDecision {
    if alert.resolved_at.is_some() {
        return decision(alert.escalated_tier, false);
    }
    let age = now.signed_duration_since(alert.first_seen_at).num_minutes();
    let (tier, immediate) = if age >= policy.tier3_after_minutes.max(policy.tier2_after_minutes) {
        (EscalationTier::Tier3LabAdmin, true)
    } else if age >= policy.tier2_after_minutes {
        (EscalationTier::Tier2LeadQa, true)
    } else {
        (EscalationTier::Tier1Staff, true)
    };
    if tier < alert.escalated_tier {
        decision(alert.escalated_tier, false)
    } else {
        decision(tier, immediate)
    }
}

fn decision(tier: EscalationTier, should_notify_immediately: bool) -> EscalationDecision {
    let target_roles = match tier {
        EscalationTier::Tier1Staff => vec![RoleCode::LabStaff],
        EscalationTier::Tier2LeadQa => vec![RoleCode::Qa, RoleCode::TruongKhoa],
        EscalationTier::Tier3LabAdmin => vec![RoleCode::LabAdmin],
    };
    EscalationDecision {
        tier,
        target_roles,
        should_notify_immediately,
    }
}
