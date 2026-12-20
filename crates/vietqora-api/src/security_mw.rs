#![forbid(unsafe_code)]

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use axum::Json;
use axum::extract::{State, connect_info::ConnectInfo};
use axum::http::{HeaderValue, Request, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use vietqora_domain::ErrorCode;

use crate::state::AppState;

const WINDOW: Duration = Duration::from_secs(60);
const MAX_ENTRIES: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct RateKey {
    bucket: &'static str,
    key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimiterError;

#[derive(Debug)]
pub struct RateLimiter {
    entries: Mutex<HashMap<RateKey, VecDeque<Instant>>>,
    auth_limit: usize,
    presign_export_limit: usize,
    edge_limit: usize,
}

impl RateLimiter {
    pub fn with_limits(auth: usize, presign_export: usize, edge: usize) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            auth_limit: auth.max(1),
            presign_export_limit: presign_export.max(1),
            edge_limit: edge.max(1),
        }
    }

    pub fn from_override(per_minute: Option<usize>) -> Self {
        match per_minute {
            Some(limit) => Self::with_limits(limit, limit, limit),
            None => Self::with_limits(30, 60, 120),
        }
    }

    fn limit_for(&self, bucket: &'static str) -> usize {
        match bucket {
            "auth" => self.auth_limit,
            "presign_export" => self.presign_export_limit,
            _ => self.edge_limit,
        }
    }

    /// Returns the number of seconds until the oldest request expires when denied.
    pub fn check(
        &self,
        bucket: &'static str,
        key: impl AsRef<str>,
        now: Instant,
    ) -> Result<Option<u64>, RateLimiterError> {
        let key = key.as_ref().to_owned();
        let mut entries = self.entries.lock().map_err(|_| RateLimiterError)?;
        if entries.len() >= MAX_ENTRIES
            && !entries.contains_key(&RateKey {
                bucket,
                key: key.clone(),
            })
        {
            entries.retain(|_, requests| {
                requests
                    .back()
                    .is_some_and(|at| now.duration_since(*at) < WINDOW)
            });
            if entries.len() >= MAX_ENTRIES {
                return Ok(Some(WINDOW.as_secs()));
            }
        }

        let queue = entries.entry(RateKey { bucket, key }).or_default();
        while queue
            .front()
            .is_some_and(|at| now.duration_since(*at) >= WINDOW)
        {
            queue.pop_front();
        }
        let limit = self.limit_for(bucket);
        if queue.len() >= limit {
            let retry_after = queue
                .front()
                .map(|at| {
                    WINDOW
                        .saturating_sub(now.duration_since(*at))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(1);
            return Ok(Some(retry_after));
        }
        queue.push_back(now);
        Ok(None)
    }
}

#[derive(Debug, Serialize)]
struct ProblemBody {
    #[serde(rename = "type")]
    type_uri: &'static str,
    title: &'static str,
    status: u16,
    detail: &'static str,
    code: &'static str,
}

fn problem_response(
    status: StatusCode,
    title: &'static str,
    detail: &'static str,
    code: &'static str,
) -> Response {
    let body = Json(ProblemBody {
        type_uri: "https://vietqora.vn/problems/request",
        title,
        status: status.as_u16(),
        detail,
        code,
    });
    let mut response = (status, body).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    response
}

fn resolved_client_key(req: &Request<axum::body::Body>, state: &AppState) -> String {
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    if let Some(ip) = crate::routes::auth::extract_client_ip_with_trust(
        req.headers(),
        peer,
        state.trusted_proxy_ips.as_slice(),
    ) {
        return ip;
    }
    let token = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or("anonymous");
    let digest = Sha256::digest(token.as_bytes());
    format!("token:{}", hex::encode(digest))
}

fn rate_bucket(path: &str) -> Option<&'static str> {
    match path {
        "/api/v1/auth/login"
        | "/api/v1/auth/2fa/verify"
        | "/api/v1/auth/unlock"
        | "/api/v1/auth/register-lab" => Some("auth"),
        "/api/v1/files/presign" => Some("presign_export"),
        "/api/v1/lis-bridge/edge/ingest" | "/api/v1/lis-bridge/edge/archive/report" => Some("edge"),
        path if path == "/export" || path.ends_with("/export") || path.contains("/export/") => {
            Some("presign_export")
        }
        _ => None,
    }
}

pub async fn security_rate_limit(
    State(state): State<AppState>,
    req: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let Some(bucket) = rate_bucket(req.uri().path()) else {
        return next.run(req).await;
    };
    let client_key = resolved_client_key(&req, &state);
    match state.rate_limiter.check(bucket, client_key, Instant::now()) {
        Ok(None) => next.run(req).await,
        Ok(Some(retry_after)) => {
            let mut response = problem_response(
                StatusCode::TOO_MANY_REQUESTS,
                "RATE_LIMITED",
                "Quá nhiều yêu cầu. Vui lòng thử lại sau.",
                ErrorCode::RateLimited.as_str(),
            );
            if let Ok(value) = HeaderValue::from_str(&retry_after.to_string()) {
                response.headers_mut().insert(header::RETRY_AFTER, value);
            }
            response
        }
        Err(RateLimiterError) => problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "RATE_LIMITER_UNAVAILABLE",
            "Không thể kiểm tra giới hạn yêu cầu.",
            ErrorCode::Internal.as_str(),
        ),
    }
}

pub async fn request_timeout(req: Request<axum::body::Body>, next: Next) -> Response {
    let path = req.uri().path();
    let accepts_sse = req
        .headers()
        .get(header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.to_ascii_lowercase().contains("text/event-stream"));
    let excluded = accepts_sse
        || matches!(
            path,
            "/api/v1/ai/chat" | "/api/v1/assistant/chat" | "/api/v1/events/stream"
        );
    if excluded {
        return next.run(req).await;
    }
    match tokio::time::timeout(Duration::from_secs(30), next.run(req)).await {
        Ok(response) => response,
        Err(_) => problem_response(
            StatusCode::REQUEST_TIMEOUT,
            "REQUEST_TIMEOUT",
            "Yêu cầu vượt quá thời gian xử lý cho phép.",
            "REQUEST_TIMEOUT",
        ),
    }
}

pub async fn normalize_payload_limit(req: Request<axum::body::Body>, next: Next) -> Response {
    let response = next.run(req).await;
    if response.status() == StatusCode::PAYLOAD_TOO_LARGE {
        problem_response(
            StatusCode::PAYLOAD_TOO_LARGE,
            "PAYLOAD_TOO_LARGE",
            "Nội dung yêu cầu vượt quá giới hạn cho phép.",
            "PAYLOAD_TOO_LARGE",
        )
    } else {
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn sliding_window_denies_and_expires() {
        let limiter = RateLimiter::with_limits(2, 2, 2);
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST).to_string();
        let start = Instant::now();
        assert_eq!(limiter.check("auth", &ip, start), Ok(None));
        assert_eq!(limiter.check("auth", &ip, start), Ok(None));
        assert!(matches!(limiter.check("auth", &ip, start), Ok(Some(_))));
        assert_eq!(limiter.check("auth", &ip, start + WINDOW), Ok(None));
    }

    #[test]
    fn rate_limiter_bounds_distinct_keys() {
        let limiter = RateLimiter::with_limits(1, 1, 1);
        let start = Instant::now();
        for octet in 1..=255u8 {
            let ip = IpAddr::V4(Ipv4Addr::new(192, 0, 2, octet)).to_string();
            assert!(limiter.check("edge", ip, start).is_ok());
        }
    }
}
