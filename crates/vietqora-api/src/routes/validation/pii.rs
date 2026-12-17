//! Kiểm định Zero-PII lớp ứng dụng đồng bộ 100% với `app.validation_text_is_zero_pii` trong `M27`.

use serde_json::Value;
use uuid::Uuid;

use vietqora_domain::{ApiError, ZeroPiiString};

const HL7_SEGMENTS: [&str; 5] = ["PID|", "PD1|", "NK1|", "GT1|", "IN1|"];
const PII_KEYWORDS: [&str; 8] = [
    "họ tên bệnh nhân",
    "ho ten benh nhan",
    "bệnh nhân:",
    "benh nhan:",
    "số cccd",
    "so cccd",
    "số cmnd",
    "so cmnd",
];

/// Chuẩn hóa các số thực đơn lẻ (`84.912345678`, `0.998765432`) bằng cách giữ phần nguyên
/// (không làm hỏng mẫu SĐT/CCCD nhiều dấu chấm như `09.12.34.56.78` hay `079.095.001.234`).
fn strip_standalone_decimal_fractions(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b'.'
            && i > 0
            && bytes[i - 1].is_ascii_digit()
            && i + 1 < len
            && bytes[i + 1].is_ascii_digit()
        {
            // Kiểm tra xem ngay trước chuỗi số nguyên hay ngay sau chuỗi thập phân có thêm dấu chấm nữa không
            let mut int_start = i;
            while int_start > 0 && bytes[int_start - 1].is_ascii_digit() {
                int_start -= 1;
            }
            let prev_is_dot = int_start > 0 && bytes[int_start - 1] == b'.';

            let mut frac_end = i + 1;
            while frac_end < len && bytes[frac_end].is_ascii_digit() {
                frac_end += 1;
            }
            let next_is_dot = frac_end < len && bytes[frac_end] == b'.';

            if !prev_is_dot && !next_is_dot {
                // Số thập phân đơn lẻ (ví dụ `0.998765432`, `84.912345678`) -> bỏ phần thập phân
                i = frac_end;
                continue;
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn contains_astm_or_hl7_pii(value: &str) -> bool {
    let expanded = value
        .replace("\\r", "\r")
        .replace("\\n", "\n")
        .replace("\\t", "\t");
    for seg in expanded.split(['\r', '\n']) {
        let trimmed = seg.trim_start();
        let upper = trimmed.to_ascii_uppercase();
        if upper.starts_with("P|")
            || (upper.len() >= 3
                && matches!(upper.as_bytes()[0], b'0'..=b'7')
                && upper.as_bytes()[1] == b'P'
                && upper.as_bytes()[2] == b'|')
        {
            return true;
        }
    }

    let upper_all = expanded.to_ascii_uppercase();
    let bytes = upper_all.as_bytes();
    for marker in HL7_SEGMENTS {
        let mut search_from = 0usize;
        while let Some(pos) = upper_all[search_from..].find(marker) {
            let abs = search_from + pos;
            let boundary_ok =
                abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric() && bytes[abs - 1] != b'_';
            if boundary_ok {
                return true;
            }
            search_from = abs + marker.len();
        }
    }
    false
}

/// Kiểm tra SĐT di động Việt Nam (gồm `03/05/07/08/09`, `+84`/`(+84)`/`84` kèm hoặc không kèm `0`).
fn contains_vn_phone_pii(value: &str) -> bool {
    let bytes = value.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
        let skip = if !prev_digit && bytes[i..].starts_with(b"(+84)") {
            Some(5usize)
        } else if bytes[i..].starts_with(b"+84") {
            Some(3usize)
        } else if !prev_digit && bytes[i..].starts_with(b"84") {
            Some(2usize)
        } else if !prev_digit && bytes[i] == b'0' {
            Some(1usize)
        } else {
            None
        };

        if let Some(prefix_len) = skip {
            let mut j = i + prefix_len;
            // Bỏ qua dấu ngăn cách sau +84/84 và số 0 tùy chọn (+84 09..., +8409...)
            if prefix_len >= 2 {
                while j < len && matches!(bytes[j], b' ' | b'.' | b'-') {
                    j += 1;
                }
                if j < len && bytes[j] == b'0' {
                    j += 1;
                }
            }
            let mut digits = Vec::with_capacity(11);
            while j < len && digits.len() <= 10 {
                let b = bytes[j];
                if b.is_ascii_digit() {
                    digits.push(b);
                    j += 1;
                } else if matches!(b, b' ' | b'.' | b'-' | b'/' | b')' | b'(')
                    && j + 1 < len
                    && (bytes[j + 1].is_ascii_digit()
                        || matches!(bytes[j + 1], b' ' | b'-' | b'.' | b'('))
                {
                    j += 1;
                } else {
                    break;
                }
            }
            let trailing_digit = j < len && bytes[j].is_ascii_digit();
            if !trailing_digit
                && digits.len() == 9
                && matches!(digits[0], b'3' | b'5' | b'7' | b'8' | b'9')
            {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Kiểm tra CCCD 12 số phân tách đúng định dạng 3-3-3-3 (`0XX XXX XXX XXX`, `.`, `-`), khớp `M27`.
fn contains_separated_cccd(value: &str) -> bool {
    let bytes = value.as_bytes();
    let len = bytes.len();
    if len < 15 {
        return false;
    }
    let mut i = 0usize;
    while i + 15 <= len {
        let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
        let next_digit = i + 15 < len && bytes[i + 15].is_ascii_digit();
        if !prev_digit
            && !next_digit
            && bytes[i] == b'0'
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
            && matches!(bytes[i + 3], b' ' | b'.' | b'-')
            && bytes[i + 4..i + 7].iter().all(u8::is_ascii_digit)
            && matches!(bytes[i + 7], b' ' | b'.' | b'-')
            && bytes[i + 8..i + 11].iter().all(u8::is_ascii_digit)
            && matches!(bytes[i + 11], b' ' | b'.' | b'-')
            && bytes[i + 12..i + 15].iter().all(u8::is_ascii_digit)
        {
            return true;
        }
        i += 1;
    }
    false
}

/// Kiểm tra Zero-PII lớp ứng dụng đồng bộ 100% với `app.validation_text_is_zero_pii` trong `M27`.
pub(crate) fn ensure_validation_zero_pii_text(value: &str) -> Result<(), ApiError> {
    if contains_astm_or_hl7_pii(value) {
        return Err(ApiError::pii_rejected(
            "Từ chối dữ liệu chứa phân đoạn thông tin bệnh nhân HL7/ASTM (Zero-PII).",
        ));
    }
    let lower = value.to_lowercase();
    if PII_KEYWORDS.iter().any(|m| lower.contains(m)) {
        return Err(ApiError::pii_rejected(
            "Từ chối dữ liệu chứa từ khóa định danh bệnh nhân (Zero-PII).",
        ));
    }

    let cleaned = strip_standalone_decimal_fractions(value);
    ZeroPiiString::try_new(cleaned.clone())?;

    if contains_vn_phone_pii(&cleaned) {
        return Err(ApiError::pii_rejected(
            "Từ chối dữ liệu chứa số điện thoại cá nhân (Zero-PII).",
        ));
    }
    if contains_separated_cccd(value) {
        return Err(ApiError::pii_rejected(
            "Từ chối dữ liệu chứa chuỗi nghi ngờ số CCCD 12 chữ số (Zero-PII).",
        ));
    }
    Ok(())
}

/// Kiểm tra Zero-PII đệ quy trên JSONB; tránh dương tính giả với UUID và phần thập phân `f64`.
pub(crate) fn ensure_validation_zero_pii_json(val: &Value) -> Result<(), ApiError> {
    match val {
        Value::String(s) => {
            if Uuid::parse_str(s.trim()).is_ok() {
                return Ok(());
            }
            ensure_validation_zero_pii_text(s)
        }
        Value::Number(n) => {
            let raw = n.to_string();
            let int_part = raw.split('.').next().unwrap_or(&raw);
            ensure_validation_zero_pii_text(int_part)
        }
        Value::Array(items) => {
            for item in items {
                ensure_validation_zero_pii_json(item)?;
            }
            Ok(())
        }
        Value::Object(map) => {
            for (k, v) in map {
                ensure_validation_zero_pii_text(k)?;
                ensure_validation_zero_pii_json(v)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
