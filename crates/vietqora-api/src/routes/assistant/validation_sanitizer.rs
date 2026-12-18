#![forbid(unsafe_code)]

use super::pii_guard::{fold_vietnamese_ascii, normalize_for_inspection};

/// Làm sạch tiêu đề nghiệp vụ để không phát tán thông tin tài chính hoặc chuỗi số có thể là PII.
pub(crate) fn sanitize_validation_title(title: &str) -> String {
    let folded = fold_vietnamese_ascii(&normalize_for_inspection(title));
    let financial_markers = [
        "don gia",
        "chi phi",
        "thanh tien",
        "bao gia",
        "gia tien",
        "vnd",
        "usd",
        "eur",
        "price",
        "cost",
        "₫",
        "$",
        "€",
    ];
    let number_scan = folded.replace("iso 15189:2022", "iso standard");
    let long_digit_run = number_scan
        .chars()
        .scan(0usize, |run, character| {
            *run = if character.is_ascii_digit() {
                *run + 1
            } else {
                0
            };
            Some(*run)
        })
        .any(|run| run >= 5);
    let grouped_amount = number_scan
        .split(|character: char| !character.is_ascii_digit() && !matches!(character, '.' | ','))
        .any(|token| {
            token.bytes().filter(|byte| byte.is_ascii_digit()).count() >= 5
                && token.bytes().any(|byte| matches!(byte, b'.' | b','))
        });
    if long_digit_run
        || grouped_amount
        || financial_markers
            .iter()
            .any(|marker| folded.contains(marker))
    {
        "[đã ẩn thông tin tài chính]".to_owned()
    } else {
        title.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::sanitize_validation_title;

    #[test]
    fn financial_or_long_number_titles_are_hidden() {
        assert_eq!(
            sanitize_validation_title("Đơn giá hóa chất Glucose"),
            "[đã ẩn thông tin tài chính]"
        );
        assert_eq!(
            sanitize_validation_title("Hồ sơ Lot 123456"),
            "[đã ẩn thông tin tài chính]"
        );
        assert_eq!(
            sanitize_validation_title("Xác nhận phương pháp Glucose"),
            "Xác nhận phương pháp Glucose"
        );
        assert_eq!(
            sanitize_validation_title("Don gia hoa chat"),
            "[đã ẩn thông tin tài chính]"
        );
        assert_eq!(
            sanitize_validation_title("Chi phi 1.500.000 vnđ"),
            "[đã ẩn thông tin tài chính]"
        );
        assert_eq!(
            sanitize_validation_title("Gia tien USD 200"),
            "[đã ẩn thông tin tài chính]"
        );
        assert_eq!(
            sanitize_validation_title("Xác nhận phương pháp Glucose ISO 15189:2022"),
            "Xác nhận phương pháp Glucose ISO 15189:2022"
        );
    }
}
