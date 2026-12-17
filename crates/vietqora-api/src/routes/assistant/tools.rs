//! Bộ điều phối Whitelist cứng 8 Typed Read-Only Tools cho Trợ lý AI (`MOD-AI`).
//!
//! Mọi tool DB đều chạy trong `TenantTx::begin_repeatable_read` (`REPEATABLE READ READ ONLY`,
//! `SET LOCAL ROLE vietqora_api` và RLS). Đầu ra đi qua `sanitize_tool_value` để chống rò PII
//! bất ngờ và chống prompt injection từ dữ liệu nghiệp vụ.

use serde_json::{Value, json};
use sqlx::PgPool;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};

use crate::routes::mod014_equipment::can_view_financial;

use super::chat_handler::sanitize_route;
use super::dto::{Citation, ToolCall, ToolSpec};
use super::knowledge::{execute_search_app_guide, execute_search_sop_and_knowledge};
use super::pii_guard::{fold_vietnamese_ascii, normalize_for_inspection, validate_user_prompt};
use super::tools_ops::{execute_get_hard_locks_and_iqc_alerts, execute_get_inventory_alerts};
use super::tools_ops_equipment::execute_get_equipment_status;
use super::tools_ops_extra::{
    execute_get_eqa_overview, execute_get_lab_shift_summary, execute_get_open_capas,
};

const MAX_TOOL_STRING_CHARS: usize = 400;

/// Danh sách cứng đúng 8 công cụ đọc-chỉ được phép.
pub const ALLOWED_TOOLS: [&str; 8] = [
    "search_app_guide",
    "search_sop_and_knowledge",
    "get_hard_locks_and_iqc_alerts",
    "get_inventory_alerts",
    "get_equipment_status",
    "get_eqa_overview",
    "get_open_capas",
    "get_lab_shift_summary",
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
        "get_hard_locks_and_iqc_alerts" => "Kiểm tra IQC Hard-Lock & cảnh báo Westgard",
        "get_inventory_alerts" => "Kiểm tra cảnh báo Kho hóa chất (FEFO)",
        "get_equipment_status" => "Kiểm tra tình trạng Thiết bị & Hiệu chuẩn",
        "get_eqa_overview" => "Kiểm tra tổng quan Ngoại kiểm EQA",
        "get_open_capas" => "Kiểm tra phiếu SKPH & CAPA đang mở",
        "get_lab_shift_summary" => "Tổng hợp chỉ số ca trực phòng xét nghiệm",
        _ => "Tra cứu dữ liệu hệ thống",
    }
}

/// Khai báo JSON Schema 8 công cụ đọc-chỉ gửi cho LLM.
pub fn tool_definitions(ctx: &TenantContext) -> Vec<ToolSpec> {
    let inv_desc = if can_view_financial(ctx) {
        "Đọc cảnh báo kho hóa chất/vật tư: lô hết hạn/cận hạn (FEFO), tồn dưới mức tối thiểu, lô chờ nghiệm thu."
    } else {
        "Đọc cảnh báo kho hóa chất/vật tư theo số lượng & hạn sử dụng (không có dữ liệu đơn giá/chi phí)."
    };

    vec![
        ToolSpec {
            name: "search_app_guide",
            description: "Tra cứu hướng dẫn sử dụng VIETQORA theo màn hình & sổ tay chuyên môn QLCL (Westgard, Six Sigma, ISO 13528, FEFO, CAPA, 2429-BYT, XNGTSD).",
            parameters_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Từ khóa cần tra cứu" },
                    "current_route": { "type": "string", "description": "Đường dẫn màn hình hiện tại (VD: /iqc)" }
                },
                "required": ["query"]
            }),
        },
        ToolSpec {
            name: "search_sop_and_knowledge",
            description: "Tìm kiếm tài liệu SOP nội bộ đang hiệu lực và bài viết kho tri thức của phòng xét nghiệm.",
            parameters_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Mã SOP hoặc từ khóa tìm kiếm" }
                },
                "required": ["query"]
            }),
        },
        ToolSpec {
            name: "get_hard_locks_and_iqc_alerts",
            description: "Lấy danh sách máy đang bị Hard-Lock IQC và các cảnh báo/vi phạm Westgard trong ngày hoặc chưa xử lý.",
            parameters_schema: json!({
                "type": "object",
                "properties": {
                    "department": { "type": "string", "description": "Lọc tùy chọn theo khoa (VD: BIOCHEMISTRY, HEMATOLOGY)" }
                }
            }),
        },
        ToolSpec {
            name: "get_inventory_alerts",
            description: inv_desc,
            parameters_schema: json!({
                "type": "object",
                "properties": {
                    "days_ahead": { "type": "integer", "description": "Số ngày cảnh báo cận HSD (mặc định 30, tối đa 365)" }
                }
            }),
        },
        ToolSpec {
            name: "get_equipment_status",
            description: "Lấy tình trạng thiết bị (BROKEN, MAINTENANCE hoặc sắp/quá hạn hiệu chuẩn).",
            parameters_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string", "description": "Lọc tùy chọn: ACTIVE, MAINTENANCE, BROKEN, RETIRED" }
                }
            }),
        },
        ToolSpec {
            name: "get_eqa_overview",
            description: "Lấy tổng quan đợt Ngoại kiểm EQA sắp hạn nộp và các chỉ tiêu đánh giá WARNING/FAIL (đã loại trừ đợt VOID).",
            parameters_schema: json!({
                "type": "object",
                "properties": {
                    "days_ahead": { "type": "integer", "description": "Số ngày tới hạn nộp EQA (mặc định 30)" }
                }
            }),
        },
        ToolSpec {
            name: "get_open_capas",
            description: "Lấy danh sách phiếu sự cố/SKPH/CAPA đang mở và các đầu việc hành động đã quá hạn.",
            parameters_schema: json!({
                "type": "object",
                "properties": {
                    "risk_level": { "type": "string", "description": "Lọc tùy chọn: LOW, MEDIUM, HIGH, CRITICAL" }
                }
            }),
        },
        ToolSpec {
            name: "get_lab_shift_summary",
            description: "Tổng hợp nhanh 5 chỉ số ca trực: Hard-Lock, lỗi IQC hôm nay, lô cận/hết HSD, máy hỏng/bảo trì, CAPA/EQA cần xử lý.",
            parameters_schema: json!({ "type": "object", "properties": {} }),
        },
    ]
}

/// Kiểm tra whitelist 8 tên công cụ và thực thi trên transaction chỉ-đọc `REPEATABLE READ READ ONLY`.
pub async fn execute_tool(
    db: &PgPool,
    ctx: &TenantContext,
    call: &ToolCall,
    fallback_route: Option<&str>,
) -> Result<ToolExecution, ApiError> {
    if !ALLOWED_TOOLS.contains(&call.name.as_str()) {
        return Err(ApiError::validation(format!(
            "Công cụ '{}' không nằm trong danh sách 8 công cụ đọc-chỉ được phép.",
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
        Value::String(s) => {
            *s = sanitize_tool_text(s);
        }
        Value::Array(arr) => {
            for item in arr {
                sanitize_tool_value(item);
            }
        }
        Value::Object(map) => {
            for (_, v) in map.iter_mut() {
                sanitize_tool_value(v);
            }
        }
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
