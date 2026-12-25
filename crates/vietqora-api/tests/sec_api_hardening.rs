#![forbid(unsafe_code)]

use std::net::{IpAddr, Ipv4Addr};
use std::time::Instant;

use axum::http::{HeaderMap, HeaderValue};
use vietqora_api::TrustedProxyNet;
use vietqora_api::routes::auth::extract_client_ip_with_trust;
use vietqora_api::security_mw::RateLimiter;
use vietqora_domain::{ErrorCode, ZeroPiiString};

#[test]
fn forwarded_headers_are_ignored_for_untrusted_peer() {
    let mut headers = HeaderMap::new();
    headers.insert("x-forwarded-for", HeaderValue::from_static("198.51.100.10"));
    let peer: IpAddr = Ipv4Addr::new(203, 0, 113, 5).into();
    let trusted_ip: IpAddr = Ipv4Addr::new(203, 0, 113, 6).into();
    let trusted = TrustedProxyNet::from(trusted_ip);
    assert_eq!(
        extract_client_ip_with_trust(&headers, Some(peer), &[trusted]),
        Some(peer.to_string())
    );
    assert_eq!(
        extract_client_ip_with_trust(&headers, Some(trusted_ip), &[trusted]),
        Some("198.51.100.10".to_owned())
    );
    let docker_cidr = TrustedProxyNet::parse("172.16.0.0/12").expect("valid CIDR");
    let nginx_peer: IpAddr = Ipv4Addr::new(172, 18, 0, 4).into();
    assert_eq!(
        extract_client_ip_with_trust(&headers, Some(nginx_peer), &[docker_cidr]),
        Some("198.51.100.10".to_owned())
    );
}

#[test]
fn rate_limiter_returns_retry_after_when_limit_is_exceeded() {
    let limiter = RateLimiter::with_limits(1, 1, 1);
    let now = Instant::now();
    assert_eq!(limiter.check("auth", "203.0.113.5", now), Ok(None));
    let retry = limiter.check("auth", "203.0.113.5", now);
    assert!(matches!(retry, Ok(Some(_))));
}

#[test]
fn archive_payload_validator_rejects_patient_segments() {
    for payload in ["pid|1||BN001", "\u{02}1p|1||BN001"] {
        let error = ZeroPiiString::try_new(payload).expect_err("patient segment must be rejected");
        assert_eq!(error.code, ErrorCode::PiiRejected);
        assert_eq!(error.status, 422);
    }
}

#[test]
fn archive_payload_validator_accepts_clean_qc_message() {
    assert!(ZeroPiiString::try_new("MSH|^~\\&\rOBX|1|NM|QC-GLU||5.2").is_ok());
}
