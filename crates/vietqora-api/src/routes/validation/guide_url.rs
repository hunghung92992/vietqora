use std::net::IpAddr;

use vietqora_domain::ApiError;

pub fn validate_safe_video_url(raw: &str) -> Result<String, ApiError> {
    if raw.len() > 1024 || raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(ApiError::validation(
            "URL video quá dài hoặc chứa ký tự không hợp lệ.",
        ));
    }
    let parsed = reqwest::Url::parse(raw)
        .map_err(|_| ApiError::validation("URL video phải là địa chỉ HTTPS hợp lệ."))?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ApiError::validation(
            "URL video chỉ hỗ trợ HTTPS công khai và không có userinfo.",
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| ApiError::validation("URL video thiếu host."))?;
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    let blocked = lower == "localhost"
        || lower.ends_with(".localhost")
        || lower == "metadata"
        || lower == "metadata.google.internal"
        || lower.ends_with(".local");
    let ip_host = host
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(host);
    let ip = ip_host.parse::<IpAddr>().ok();
    if blocked || ip.is_some_and(is_private_or_local_ip) {
        return Err(ApiError::validation(
            "URL video không được trỏ tới máy chủ nội bộ hoặc địa chỉ metadata.",
        ));
    }
    Ok(parsed.to_string())
}

fn is_private_or_local_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified()
        }
        IpAddr::V6(v6) => {
            let segments = v6.segments();
            v6.is_loopback()
                || v6.is_unspecified()
                || (segments[0] & 0xfe00) == 0xfc00
                || (segments[0] & 0xffc0) == 0xfe80
                || v6.to_ipv4_mapped().is_some_and(|mapped| {
                    mapped.is_loopback()
                        || mapped.is_private()
                        || mapped.is_link_local()
                        || mapped.is_unspecified()
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::validate_safe_video_url;

    #[test]
    fn accepts_https_public_urls_and_rejects_unsafe_targets() {
        assert!(validate_safe_video_url("https://video.example.org/watch?v=abc").is_ok());
        for url in [
            "http://video.example.org/v",
            "javascript:alert(1)",
            "data:text/html,x",
            "https://user:pass@video.example.org/v",
            "https://localhost/v",
            "https://x.local/v",
            "https://127.0.0.1/v",
            "https://10.1.2.3/v",
            "https://172.16.2.3/v",
            "https://172.31.255.1/v",
            "https://192.168.1.2/v",
            "https://169.254.169.254/latest/meta-data",
            "https://0.0.0.0/v",
            "https://[::1]/v",
            "https://[fc00::1]/v",
            "https://[fe80::1]/v",
            "https://ok.example.org/a b",
            "https://ok.example.org/\nheader",
        ] {
            assert!(validate_safe_video_url(url).is_err(), "accepted {url}");
        }
        assert!(validate_safe_video_url(&format!("https://{}.org/v", "a".repeat(1024))).is_err());
    }
}
