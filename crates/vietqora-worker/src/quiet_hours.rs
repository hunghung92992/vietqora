use chrono::{DateTime, Duration, NaiveTime, Timelike, Utc};

use crate::{
    WorkerError,
    types::{ActiveAlert, DeliveryDecision, QuietHoursConfig},
};

const VN_OFFSET_HOURS: i64 = 7;

pub fn decide_delivery(
    alert: &ActiveAlert,
    now_utc: DateTime<Utc>,
    cfg: &QuietHoursConfig,
) -> DeliveryDecision {
    if alert.kind.is_source_locked() || alert.severity == crate::types::AlertSeverity::Critical {
        return DeliveryDecision::DeliverNow;
    }
    if !cfg.enabled
        || cfg.start_hour_vn > 23
        || cfg.end_hour_vn > 23
        || cfg.start_hour_vn == cfg.end_hour_vn
    {
        return DeliveryDecision::DeliverNow;
    }
    let vn = now_utc + Duration::hours(VN_OFFSET_HOURS);
    let hour = vn.hour() as u8;
    if !in_quiet_window(hour, cfg.start_hour_vn, cfg.end_hour_vn) {
        return DeliveryDecision::DeliverNow;
    }
    let base_date = vn.date_naive();
    let next_date = if vn.time() >= NaiveTime::from_hms_opt(7, 30, 0).unwrap_or(NaiveTime::MIN) {
        base_date + Duration::days(1)
    } else {
        base_date
    };
    let naive = next_date.and_time(NaiveTime::from_hms_opt(7, 30, 0).unwrap_or(NaiveTime::MIN));
    let next =
        DateTime::<Utc>::from_naive_utc_and_offset(naive - Duration::hours(VN_OFFSET_HOURS), Utc);
    DeliveryDecision::DeferUntil(next)
}

fn in_quiet_window(hour: u8, start: u8, end: u8) -> bool {
    if start < end {
        hour >= start && hour < end
    } else {
        hour >= start || hour < end
    }
}

pub fn validate_config(cfg: &QuietHoursConfig) -> Result<(), WorkerError> {
    if cfg.start_hour_vn > 23 || cfg.end_hour_vn > 23 {
        Err(WorkerError::InvalidQuietHours)
    } else {
        Ok(())
    }
}
