use chrono::{DateTime, Utc};

use crate::{WorkerError, digest::contains_pii, types::CalendarItem};

pub fn export_calendar_ics(
    calendar_name: &str,
    items: &[CalendarItem],
) -> Result<String, WorkerError> {
    if contains_pii(calendar_name)
        || items.iter().any(|item| {
            contains_pii(&item.summary)
                || contains_pii(&item.description)
                || contains_pii(&item.category)
        })
    {
        return Err(WorkerError::PiiRejected);
    }
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//VIETQORA//MOD-015 Calendar//VI".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        format!("X-WR-CALNAME:{}", escape_ics(calendar_name)),
    ];
    for item in items {
        if item.ends_at < item.starts_at {
            return Err(WorkerError::InvalidCalendarInterval);
        }
        lines.extend([
            "BEGIN:VEVENT".to_owned(),
            format!("UID:{}", item.uid),
            format!("DTSTAMP:{}", format_ics_time(item.starts_at)),
            format!("DTSTART:{}", format_ics_time(item.starts_at)),
            format!("DTEND:{}", format_ics_time(item.ends_at)),
            format!("SUMMARY:{}", escape_ics(&item.summary)),
            format!("DESCRIPTION:{}", escape_ics(&item.description)),
            format!("CATEGORIES:{}", escape_ics(&item.category)),
            "END:VEVENT".to_owned(),
        ]);
    }
    lines.push("END:VCALENDAR".to_owned());
    let mut output = String::new();
    for line in lines {
        for folded in fold_line(&line) {
            output.push_str(&folded);
            output.push_str("\r\n");
        }
    }
    Ok(output)
}

fn format_ics_time(value: DateTime<Utc>) -> String {
    value.format("%Y%m%dT%H%M%SZ").to_string()
}

fn escape_ics(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\r', "")
        .replace('\n', "\\n")
}

fn fold_line(line: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut bytes = 0;
    for ch in line.chars() {
        let width = ch.len_utf8();
        let limit = if result.is_empty() { 75 } else { 74 };
        if bytes + width > limit && !current.is_empty() {
            result.push(current);
            current = " ".to_owned();
            bytes = 1;
        }
        current.push(ch);
        bytes += width;
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}
