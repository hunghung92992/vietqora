use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use vietqora_domain::{AlertSource, RoleCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AlertSeverity {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AlertKind {
    HardLock,
    Overdue,
    ExpiringSoon,
    Disconnect,
    Violation,
    ReviewDue,
}

impl AlertKind {
    pub const fn is_source_locked(self) -> bool {
        matches!(self, Self::HardLock | Self::Overdue)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertCandidate {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub source: AlertSource,
    pub entity_id: String,
    pub rule_code: String,
    pub kind: AlertKind,
    pub severity: AlertSeverity,
    pub message: String,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveAlert {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub source: AlertSource,
    pub entity_id: String,
    pub rule_code: String,
    pub kind: AlertKind,
    pub severity: AlertSeverity,
    pub message: String,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub occurrence_count: u32,
    pub resolved_at: Option<DateTime<Utc>>,
    pub acknowledged_at: Option<DateTime<Utc>>,
    pub escalated_tier: EscalationTier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EscalationTier {
    Tier1Staff,
    Tier2LeadQa,
    Tier3LabAdmin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EscalationPolicy {
    pub tier2_after_minutes: i64,
    pub tier3_after_minutes: i64,
}

impl Default for EscalationPolicy {
    fn default() -> Self {
        Self {
            tier2_after_minutes: 30,
            tier3_after_minutes: 120,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShiftHandoverNote {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub shift_date_vn: NaiveDate,
    pub summary: String,
    pub is_closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarItem {
    pub uid: Uuid,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub summary: String,
    pub description: String,
    pub category: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietHoursConfig {
    pub start_hour_vn: u8,
    pub end_hour_vn: u8,
    pub enabled: bool,
}

impl Default for QuietHoursConfig {
    fn default() -> Self {
        Self {
            start_hour_vn: 22,
            end_hour_vn: 6,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryDecision {
    DeliverNow,
    DeferUntil(DateTime<Utc>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscalationDecision {
    pub tier: EscalationTier,
    pub target_roles: Vec<RoleCode>,
    pub should_notify_immediately: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupPlan {
    pub alerts: Vec<ActiveAlert>,
    pub inserted: usize,
    pub merged: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyDigest {
    pub tenant_id: Uuid,
    pub date_vn: NaiveDate,
    pub source_counts: Vec<(AlertSource, u32)>,
    pub alerts: Vec<ActiveAlert>,
    pub handover_summaries: Vec<String>,
}
