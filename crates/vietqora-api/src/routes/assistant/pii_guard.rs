//! Bộ lọc đầu vào Zero-PII cho Trợ lý AI (`MOD-AI`).
//!
//! Chuẩn hóa ký tự tàng hình (zero-width), chữ số fullwidth, tổ hợp dấu NFD trước khi kiểm tra
//! phân đoạn ASTM/HL7, số điện thoại VN (`0[35789]` / `+84`), CCCD 12 số và nhãn bệnh nhân.

use vietqora_domain::{ApiError, ZeroPiiString, assert_no_patient_segments};

pub const MAX_PROMPT_CHARS: usize = 2000;

const PII_GUIDANCE: &str = "Từ chối nội dung nghi ngờ chứa thông tin định danh bệnh nhân (CCCD, SĐT, mã/tên bệnh nhân, phân đoạn P|/PID|). Vui lòng xóa thông tin bệnh nhân trước khi gửi.";

/// Kiểm tra độ dài (`1..=2000` ký tự) và lọc tuyệt đối thông tin bệnh nhân.
pub fn validate_user_prompt(input: &str) -> Result<String, ApiError> {
    let trimmed = input.trim();
    let char_len = trimmed.chars().count();
    if char_len == 0 {
        return Err(ApiError::validation(
            "Nội dung câu hỏi không được để trống.",
        ));
    }
    if char_len > MAX_PROMPT_CHARS {
        return Err(ApiError::validation(format!(
            "Câu hỏi vượt quá giới hạn {MAX_PROMPT_CHARS} ký tự."
        )));
    }

    if contains_any_pii(trimmed) {
        return Err(ApiError::pii_rejected(PII_GUIDANCE));
    }

    Ok(trimmed.to_owned())
}

pub(super) fn contains_any_pii(trimmed: &str) -> bool {
    let norm = normalize_for_inspection(trimmed);
    [trimmed, norm.as_str()].iter().any(|candidate| {
        assert_no_patient_segments(candidate).is_err()
            || ZeroPiiString::try_new(*candidate).is_err()
    }) || contains_patient_segment(&norm)
        || contains_patient_label(&norm)
        || contains_vn_phone(&norm)
        || contains_separated_cccd(&norm)
}

/// Loại bỏ ký tự tàng hình (zero-width/format), quy đổi fullwidth ASCII sang ASCII thường,
/// bỏ combining marks (NFD) và giữ nguyên dấu xuống dòng để phát hiện phân đoạn ASTM/HL7.
pub(super) fn normalize_for_inspection(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if is_invisible_or_combining(ch) {
            continue;
        }
        let mapped = match ch {
            '\u{00A0}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => ' ',
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            '\u{FF01}'..='\u{FF5E}' => char::from_u32((ch as u32) - 0xFF01 + 0x21).unwrap_or(ch),
            _ => ch,
        };
        out.push(mapped);
    }
    out
}

fn is_invisible_or_combining(ch: char) -> bool {
    matches!(
        ch,
        '\u{00AD}' | '\u{0300}'..='\u{036F}' | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}'
    )
}

pub(super) fn fold_vietnamese_ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_space = false;
    for ch in text.to_lowercase().chars() {
        let base = match ch {
            'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ'
            | 'ặ' | 'ẳ' | 'ẵ' => 'a',
            'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' => {
                'e'
            }
            'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' => 'i',
            'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ'
            | 'ợ' | 'ở' | 'ỡ' => 'o',
            'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' => {
                'u'
            }
            'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
            'đ' => 'd',
            '\t' | '\n' | '\r' | ' ' => ' ',
            c => c,
        };
        if base == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(base);
            prev_space = false;
        }
    }
    out
}

fn contains_patient_segment(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    for line in upper.split(['\r', '\n']) {
        let trimmed = line.trim_start_matches([' ', '\t', '\u{0002}']);
        if trimmed.starts_with("P|")
            || (trimmed.len() >= 3
                && matches!(trimmed.as_bytes()[0], b'0'..=b'7')
                && trimmed[1..].starts_with("P|"))
        {
            return true;
        }
    }
    for seg in ["PID|", "PD1|", "NK1|", "GT1|", "IN1|"] {
        for (idx, _) in upper.match_indices(seg) {
            let boundary = idx == 0
                || !upper[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric);
            if boundary {
                return true;
            }
        }
    }
    false
}

fn contains_patient_label(text: &str) -> bool {
    let folded = fold_vietnamese_ascii(text);
    const PHRASES: [&str; 8] = [
        "benh nhan:",
        "benh nhan :",
        "ho ten bn",
        "ho va ten bn",
        "ngay sinh bn",
        "nam sinh bn",
        "ma benh nhan",
        "ma bn",
    ];
    if PHRASES.iter().any(|p| folded.contains(p)) {
        return true;
    }
    for pat in ["bn:", "bn :"] {
        for (idx, _) in folded.match_indices(pat) {
            if idx == 0
                || !folded[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric)
            {
                return true;
            }
        }
    }
    false
}

fn contains_vn_phone(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    for i in 0..n {
        if i > 0 && chars[i - 1].is_ascii_digit() {
            continue;
        }
        // Nhánh +84 / (+84) với dấu ngăn cách tùy chọn hoặc (0)
        if chars[i] == '+' && i + 2 < n && chars[i + 1] == '8' && chars[i + 2] == '4' {
            let mut start = i + 3;
            while start < n && matches!(chars[start], ' ' | '.' | '-' | '/' | ')' | '(') {
                start += 1;
            }
            if start < n && chars[start] == '0' {
                start += 1;
                while start < n && matches!(chars[start], ' ' | '.' | '-' | '/' | ')') {
                    start += 1;
                }
            }
            if let Some((digits, end_idx)) = collect_grouped_digits(&chars, start, 9)
                && is_vn_mobile_prefix(digits[0])
                && (end_idx >= n || !chars[end_idx].is_ascii_digit())
            {
                return true;
            }
        }
        // Nhánh 0[35789]xxxxxxxx
        if chars[i] == '0'
            && let Some((digits, end_idx)) = collect_grouped_digits(&chars, i, 10)
            && is_vn_mobile_prefix(digits[1])
            && (end_idx >= n || !chars[end_idx].is_ascii_digit())
        {
            return true;
        }
    }
    false
}

fn is_vn_mobile_prefix(ch: char) -> bool {
    matches!(ch, '3' | '5' | '7' | '8' | '9')
}

fn collect_grouped_digits(
    chars: &[char],
    start: usize,
    target: usize,
) -> Option<(Vec<char>, usize)> {
    let mut digits = Vec::with_capacity(target);
    let mut idx = start;
    while idx < chars.len() && digits.len() < target {
        let ch = chars[idx];
        if ch.is_ascii_digit() {
            digits.push(ch);
            idx += 1;
        } else if matches!(ch, ' ' | '.' | '-' | '/') && !digits.is_empty() {
            idx += 1;
        } else {
            break;
        }
    }
    (digits.len() == target).then_some((digits, idx))
}

fn contains_separated_cccd(text: &str) -> bool {
    let folded = fold_vietnamese_ascii(text);
    for kw in ["cccd", "cmnd", "can cuoc", "dinh danh"] {
        for (idx, _) in folded.match_indices(kw) {
            let tail: Vec<char> = folded[idx + kw.len()..].chars().take(48).collect();
            let mut pos = 0;
            while pos < tail.len() && !tail[pos].is_ascii_digit() {
                if tail[pos..].starts_with(&['q', 'c']) {
                    pos = tail.len();
                    break;
                }
                pos += 1;
            }
            if pos < tail.len()
                && (has_exact_digit_run(&tail, pos, 12) || has_exact_digit_run(&tail, pos, 9))
            {
                return true;
            }
        }
    }
    // Bắt CCCD 12 số phân tách (VD: 079 095 012 345) có mã tỉnh VN hợp lệ 001..=096
    let chars: Vec<char> = text.chars().collect();
    for i in 0..chars.len() {
        if chars[i] == '0'
            && (i == 0 || !chars[i - 1].is_ascii_digit())
            && let Some((digits, end_idx)) = collect_grouped_digits(&chars, i, 12)
            && (end_idx >= chars.len() || !chars[end_idx].is_ascii_digit())
            && is_vn_province_code(&digits)
        {
            return true;
        }
    }
    false
}

fn has_exact_digit_run(chars: &[char], start: usize, len: usize) -> bool {
    if let Some((_, end_idx)) = collect_grouped_digits(chars, start, len) {
        end_idx >= chars.len() || !chars[end_idx].is_ascii_digit()
    } else {
        false
    }
}

fn is_vn_province_code(digits: &[char]) -> bool {
    if digits.len() < 3 {
        return false;
    }
    let code: u32 = digits[0..3]
        .iter()
        .filter_map(|c| c.to_digit(10))
        .fold(0, |acc, d| acc * 10 + d);
    (1..=96).contains(&code)
}

/// Kiểm tra Zero-PII chiều ra (phản hồi LLM trước khi phát SSE & lưu DB).
pub fn sanitize_assistant_output(raw: &str) -> String {
    const MAX_OUT_CHARS: usize = 12_000;
    const REDACTED: &str = "Nội dung phản hồi đã được tự động che lọc để đảm bảo quy định Zero-PII (không chứa thông tin định danh bệnh nhân hoặc phân đoạn ASTM/HL7). Vui lòng đặt câu hỏi tập trung vào chỉ số chất lượng hoặc quy trình phòng xét nghiệm.";

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Hiện chưa có dữ liệu phù hợp để trả lời câu hỏi này.".to_owned();
    }
    if contains_any_pii(trimmed) {
        return REDACTED.to_owned();
    }
    trimmed.chars().take(MAX_OUT_CHARS).collect()
}

#[cfg(test)]
#[path = "pii_guard_tests.rs"]
mod tests;
