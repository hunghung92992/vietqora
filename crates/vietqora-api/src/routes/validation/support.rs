use axum::{
    body::Body,
    http::{HeaderValue, Response, StatusCode, header},
};
use vietqora_domain::ApiError;
use vietqora_reports::ReportError;

pub(super) fn warning_text(payload: &serde_json::Value) -> Option<String> {
    let text = match payload.get("warnings")? {
        serde_json::Value::Array(items) => items
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect::<Vec<_>>()
            .join("; "),
        serde_json::Value::String(value) => value.clone(),
        _ => String::new(),
    };
    let text = text.trim();
    (!text.is_empty()).then(|| text.chars().take(240).collect())
}

pub(super) fn sanitize_filename_component(value: &str) -> String {
    let mut result = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    result.truncate(96);
    if result.is_empty() {
        "DOSSIER".to_owned()
    } else {
        result
    }
}

pub(super) fn binary_response(
    content_type: &str,
    filename: &str,
    bytes: Vec<u8>,
) -> Result<Response<Body>, ApiError> {
    let disposition = HeaderValue::from_str(&format!(
        "attachment; filename=\"{}\"",
        sanitize_filename_component(filename)
    ))
    .map_err(|_| ApiError::internal())?;
    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            HeaderValue::from_str(content_type).map_err(|_| ApiError::internal())?,
        )
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))
        .header(
            "X-Content-Type-Options",
            HeaderValue::from_static("nosniff"),
        )
        .body(Body::from(bytes))
        .map_err(|_| ApiError::internal())
}

pub(super) fn map_report_error(error: ReportError) -> ApiError {
    match error {
        ReportError::ZeroPiiViolation(detail) => ApiError::pii_rejected(detail),
        ReportError::InvalidInput(detail) => ApiError::validation(detail),
        other => {
            tracing::error!(error = %other, "MOD-002 report export failed");
            ApiError::internal()
        }
    }
}
