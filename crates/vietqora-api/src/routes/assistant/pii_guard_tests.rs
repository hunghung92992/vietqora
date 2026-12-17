use super::*;
use vietqora_domain::ErrorCode;

#[test]
fn pii_guard_rejects_cccd_phone_unicode_and_hl7_astm() {
    let forbidden = [
        "Tra cứu BN: Nguyễn Văn A",
        "Tra cứu BN : Nguyễn Văn A",
        "Bệnh nhân: Trần Thị B bị đường huyết cao",
        "Be\u{0302}\u{0323}nh nha\u{0302}n: NFD text",
        "Họ tên BN Lê Văn C",
        "Ngày sinh BN 01/01/1990",
        "CCCD 012345678901",
        "CCCD 012 345 678 901 - 2024",
        "CCCD: 012/345/678/901",
        "Căn cước công dân 079 095 012 345",
        "079-095-012-345",
        "SĐT 0912345678",
        "Liên hệ 0389.123.456 giúp tôi",
        "Số điện thoại +84987654321",
        "Số điện thoại +84 912 345 678",
        "Số điện thoại +84-912-345-678",
        "Số (+84) 987 654 321",
        "Fullwidth ０９１２３４５６７８",
        "Zero-width P\u{200B}ID|1||123",
        "PID|1||123||NGUYEN^A",
        "pid|1||123||lowercase",
        "H|\\^&|||AU480\r2P|1||BN001",
        "H|\\^&|||AU480\n  P|1||BN001",
        "NK1|1|NGUYEN^B",
    ];
    for prompt in forbidden {
        let err = validate_user_prompt(prompt).unwrap_err();
        assert_eq!(
            err.code,
            ErrorCode::PiiRejected,
            "phải chặn PII cho: {prompt}"
        );
        assert_eq!(err.status, 422);
    }
}

#[test]
fn pii_guard_accepts_clean_qc_prompts_and_enforces_length() {
    for prompt in [
        "Máy AU480 bị Hard-Lock hôm nay vì sao?",
        "Giải thích quy tắc Westgard 1-3s và Z-score 2.5",
        "Lô hóa chất QC-20260101 có sắp hết hạn trong 30 ngày không?",
        "Tóm tắt tiêu chí 2429-BYT mục quản lý thiết bị",
    ] {
        assert_eq!(validate_user_prompt(prompt).unwrap(), prompt);
    }
    assert_eq!(
        validate_user_prompt("   ").unwrap_err().code,
        ErrorCode::ValidationFailed
    );
    assert_eq!(
        validate_user_prompt(&"a".repeat(MAX_PROMPT_CHARS + 1))
            .unwrap_err()
            .code,
        ErrorCode::ValidationFailed
    );
}

#[test]
fn sanitize_assistant_output_scrubs_pii_and_keeps_clean_answers() {
    let clean = "Theo dữ liệu IQC lúc 08:00, máy AU480 không có vi phạm Westgard 1-3s.";
    assert_eq!(sanitize_assistant_output(clean), clean);

    let leaked_hl7 = sanitize_assistant_output("Ví dụ bản tin PID|1||BN001||NGUYEN^A");
    assert!(!leaked_hl7.contains("PID|"));
    assert!(leaked_hl7.contains("Zero-PII"));

    let leaked_phone = sanitize_assistant_output("Liên hệ số 0912345678 để xác nhận.");
    assert!(!leaked_phone.contains("0912345678"));
}
