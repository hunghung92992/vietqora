use chrono::NaiveDate;
use uuid::Uuid;

use vietqora_domain::AlertSource;

use crate::{
    WorkerError,
    types::{ActiveAlert, DailyDigest, ShiftHandoverNote},
};

pub fn build_daily_digest(
    tenant_id: Uuid,
    date_vn: NaiveDate,
    active_alerts: &[ActiveAlert],
    handovers: &[ShiftHandoverNote],
) -> Result<DailyDigest, WorkerError> {
    let mut alerts: Vec<ActiveAlert> = active_alerts
        .iter()
        .filter(|alert| alert.tenant_id == tenant_id && alert.resolved_at.is_none())
        .cloned()
        .collect();
    if alerts.iter().any(|alert| {
        contains_pii(&alert.message)
            || (Uuid::parse_str(&alert.entity_id).is_err() && contains_pii(&alert.entity_id))
            || contains_pii(&alert.rule_code)
    }) {
        return Err(WorkerError::PiiRejected);
    }
    alerts.sort_by(|left, right| {
        right
            .severity
            .cmp(&left.severity)
            .then_with(|| left.first_seen_at.cmp(&right.first_seen_at))
    });
    let source_counts = AlertSource::ALL
        .into_iter()
        .map(|source| {
            (
                source,
                alerts.iter().filter(|alert| alert.source == source).count() as u32,
            )
        })
        .collect();
    let handover_summaries = handovers
        .iter()
        .filter(|note| {
            note.tenant_id == tenant_id && note.shift_date_vn == date_vn && !note.is_closed
        })
        .map(|note| note.summary.clone())
        .collect::<Vec<_>>();
    if handover_summaries
        .iter()
        .any(|summary| contains_pii(summary))
    {
        return Err(WorkerError::PiiRejected);
    }
    Ok(DailyDigest {
        tenant_id,
        date_vn,
        source_counts,
        alerts,
        handover_summaries,
    })
}

fn has_twelve_contiguous_digits(value: &str) -> bool {
    let mut run = 0usize;
    for ch in value.chars() {
        if ch.is_ascii_digit() {
            run += 1;
            if run >= 12 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

fn has_vn_phone_digits(value: &str) -> bool {
    let mut digits = String::new();
    let mut in_number = false;
    for ch in value.chars().chain(std::iter::once('x')) {
        if ch.is_ascii_digit() {
            digits.push(ch);
            in_number = true;
        } else if in_number && matches!(ch, ' ' | '-' | '.') {
            continue;
        } else {
            if (digits.len() == 10 && digits.starts_with('0'))
                || (digits.len() == 11 && digits.starts_with("84"))
            {
                return true;
            }
            digits.clear();
            in_number = false;
        }
    }
    false
}

pub(crate) fn contains_pii(value: &str) -> bool {
    let upper = value.to_ascii_uppercase();
    if upper.contains("PID|")
        || upper.starts_with("P|")
        || upper.contains("\nP|")
        || upper.contains("\rP|")
        || value.contains('@')
    {
        return true;
    }
    if has_twelve_contiguous_digits(value) || has_vn_phone_digits(value) {
        return true;
    }
    value
        .split(|ch: char| !ch.is_ascii_digit() && ch != '+')
        .any(|part| {
            let normalized = part.strip_prefix('+').unwrap_or(part);
            (normalized.len() == 10 && normalized.starts_with('0'))
                || (normalized.len() == 11 && normalized.starts_with("84"))
        })
}
