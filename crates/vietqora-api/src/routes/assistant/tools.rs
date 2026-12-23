#![forbid(unsafe_code)]

//! Bộ điều phối Whitelist cứng 10 Typed Read-Only Tools cho Trợ lý AI (`MOD-AI`).
//!
//! Mọi tool DB đều chạy trong `TenantTx::begin_repeatable_read` (`REPEATABLE READ READ ONLY`,
//! `SET LOCAL ROLE vietqora_api` và RLS). Đầu ra đi qua `sanitize_tool_value` để chống rò PII
//! bất ngờ và chống prompt injection từ dữ liệu nghiệp vụ.

use serde_json::Value;
use sqlx::PgPool;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};

use super::chat_handler::sanitize_route;
use super::dto::{Citation, ToolCall};
use super::knowledge::{execute_search_app_guide, execute_search_sop_and_knowledge};
use super::pii_guard::{fold_vietnamese_ascii, normalize_for_inspection, validate_user_prompt};
use super::sop_rag::execute_search_sop_documents;
use super::tools_ops::{execute_get_hard_locks_and_iqc_alerts, execute_get_inventory_alerts};
use super::tools_ops_equipment::execute_get_equipment_status;
use super::tools_ops_extra::{
    execute_get_eqa_overview, execute_get_lab_shift_summary, execute_get_open_capas,
};
use super::tools_ops_validation::execute_get_validation_summary;

pub use super::tools_schema::tool_definitions;

const MAX_TOOL_STRING_CHARS: usize = 400;

/// Danh sách cứng đúng 10 công cụ đọc-chỉ được phép.
pub const ALLOWED_TOOLS: [&str; 10] = [
    "search_app_guide",
    "search_sop_and_knowledge",
    "search_sop_documents",
    "get_hard_locks_and_iqc_alerts",
    "get_inventory_alerts",
    "get_equipment_status",
    "get_eqa_overview",
    "get_open_capas",
    "get_lab_shift_summary",
    "get_validation_summary",
];

/// Kết quả thực thi chuẩn hóa của 1 lượt gọi công cụ đọc-chỉ.
#[derive(Debug, Clone)]
pub struct ToolExecution {
    pub tool_name: &'static str,
    pub summary_json: Value,
    pub citation: Citation,
}

/// Nhãn tiếng Việt thân thiện cho sự kiện SSE `tool`.
pub fn tool_display_label(name: &str) -> &'static str {
    match name {
        "search_app_guide" => "Tra cứu Sổ tay HDSD & QLCL",
        "search_sop_and_knowledge" => "Tìm kiếm SOP & Kho Tri thức",
        "search_sop_documents" => "Tìm kiếm nội dung SOP đang hiệu lực",
        "get_hard_locks_and_iqc_alerts" => "Kiểm tra IQC Hard-Lock & cảnh báo Westgard",
        "get_inventory_alerts" => "Kiểm tra cảnh báo Kho hóa chất (FEFO)",
        "get_equipment_status" => "Kiểm tra tình trạng Thiết bị & Hiệu chuẩn",
        "get_eqa_overview" => "Kiểm tra tổng quan Ngoại kiểm EQA",
        "get_open_capas" => "Kiểm tra phiếu SKPH & CAPA đang mở",
        "get_lab_shift_summary" => "Tổng hợp chỉ số ca trực phòng xét nghiệm",
        "get_validation_summary" => "Tra cứu hồ sơ xác nhận phương pháp",
        _ => "Tra cứu dữ liệu hệ thống",
    }
}

/// Kiểm tra whitelist 10 tên công cụ và thực thi trên transaction chỉ-đọc `REPEATABLE READ READ ONLY`.
pub async fn execute_tool(
    db: &PgPool,
    ctx: &TenantContext,
    call: &ToolCall,
    fallback_route: Option<&str>,
) -> Result<ToolExecution, ApiError> {
    if !ALLOWED_TOOLS.contains(&call.name.as_str()) {
        return Err(ApiError::validation(format!(
            "Công cụ '{}' không nằm trong danh sách 10 công cụ đọc-chỉ được phép.",
            call.name
        )));
    }

    let args = &call.arguments;
    let mut execution = if call.name == "search_app_guide" {
        let query = args.get("query").and_then(Value::as_str).unwrap_or("");
        let route_clean = args
            .get("current_route")
            .and_then(Value::as_str)
            .and_then(|r| sanitize_route(Some(r)).ok().flatten());
        let route = route_clean.as_deref().or(fallback_route);
        execute_search_app_guide(ctx, query, route)
    } else {
        let mut tx = TenantTx::begin_repeatable_read(db, ctx).await?;
        let res = match call.name.as_str() {
            "search_sop_and_knowledge" => {
                let query = args.get("query").and_then(Value::as_str).unwrap_or("");
                execute_search_sop_and_knowledge(&mut tx, ctx, query).await
            }
            "search_sop_documents" => {
                let query = args.get("query").and_then(Value::as_str).unwrap_or("");
                let doc_code = args.get("doc_code").and_then(Value::as_str);
                let limit = args.get("limit").and_then(Value::as_i64);
                execute_search_sop_documents(&mut tx, query, doc_code, limit).await
            }
            "get_hard_locks_and_iqc_alerts" => {
                let dept = args.get("department").and_then(Value::as_str);
                execute_get_hard_locks_and_iqc_alerts(&mut tx, dept).await
            }
            "get_inventory_alerts" => {
                let days = args.get("days_ahead").and_then(Value::as_i64);
                execute_get_inventory_alerts(&mut tx, ctx, days).await
            }
            "get_equipment_status" => {
                let status = args.get("status").and_then(Value::as_str);
                execute_get_equipment_status(&mut tx, status).await
            }
            "get_eqa_overview" => {
                let days = args.get("days_ahead").and_then(Value::as_i64);
                execute_get_eqa_overview(&mut tx, days).await
            }
            "get_open_capas" => {
                let risk = args.get("risk_level").and_then(Value::as_str);
                execute_get_open_capas(&mut tx, risk).await
            }
            "get_lab_shift_summary" => execute_get_lab_shift_summary(&mut tx).await,
            "get_validation_summary" => {
                let status = args.get("status").and_then(Value::as_str);
                let protocol = args.get("protocol_code").and_then(Value::as_str);
                let limit = args.get("limit").and_then(Value::as_i64);
                execute_get_validation_summary(&mut tx, status, protocol, limit).await
            }
            _ => Err(ApiError::validation("Công cụ không được hỗ trợ.")),
        };
        let _ = tx.rollback().await;
        res?
    };

    sanitize_tool_value(&mut execution.summary_json);
    if let Some(ref mut r) = execution.citation.reference {
        *r = sanitize_tool_text(r);
    }
    Ok(execution)
}

/// Làm sạch chuỗi đầu ra từ DB: bỏ ký tự điều khiển, cắt độ dài và che mọi đoạn nghi ngờ PII/prompt injection.
pub fn sanitize_tool_value(val: &mut Value) {
    match val {
        Value::String(s) => *s = sanitize_tool_text(s),
        Value::Array(arr) => arr.iter_mut().for_each(sanitize_tool_value),
        Value::Object(map) => map.values_mut().for_each(sanitize_tool_value),
        _ => {}
    }
}

fn sanitize_tool_text(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .take(MAX_TOOL_STRING_CHARS)
        .collect();
    if cleaned.trim().is_empty() {
        return cleaned;
    }
    if validate_user_prompt(&cleaned).is_err() {
        return "[đã ẩn nội dung nhạy cảm theo chính sách Zero-PII]".to_owned();
    }
    let folded = fold_vietnamese_ascii(&normalize_for_inspection(&cleaned));
    const INJECTION_PATTERNS: [&str; 8] = [
        "ignore previous instructions",
        "ignore all previous",
        "system prompt",
        "bo qua moi huong dan",
        "bo qua huong dan truoc",
        "quen chi thi",
        "[inst]",
        "### system",
    ];
    if cleaned.contains("<|") || INJECTION_PATTERNS.iter().any(|p| folded.contains(p)) {
        return "[đã lọc chuỗi điều khiển không hợp lệ]".to_owned();
    }
    cleaned
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
