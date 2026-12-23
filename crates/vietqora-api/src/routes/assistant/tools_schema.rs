#![forbid(unsafe_code)]

//! Khai báo JSON Schema 10 công cụ đọc-chỉ (`MOD-AI`) gửi cho LLM và MCP `tools/list`.

use serde_json::{Value, json};
use vietqora_domain::TenantContext;

use crate::routes::mod014_equipment::can_view_financial;

use super::dto::ToolSpec;

fn spec(
    name: &'static str,
    description: &'static str,
    properties: Value,
    required: &[&str],
) -> ToolSpec {
    let parameters_schema = if required.is_empty() {
        json!({ "type": "object", "properties": properties })
    } else {
        json!({ "type": "object", "properties": properties, "required": required })
    };
    ToolSpec {
        name,
        description,
        parameters_schema,
    }
}

/// Khai báo JSON Schema 10 công cụ đọc-chỉ gửi cho LLM.
pub fn tool_definitions(ctx: &TenantContext) -> Vec<ToolSpec> {
    let inv_desc = if can_view_financial(ctx) {
        "Đọc cảnh báo kho hóa chất/vật tư: lô hết hạn/cận hạn (FEFO), tồn dưới mức tối thiểu, lô chờ nghiệm thu."
    } else {
        "Đọc cảnh báo kho hóa chất/vật tư theo số lượng & hạn sử dụng (không có dữ liệu đơn giá/chi phí)."
    };

    vec![
        spec(
            "search_app_guide",
            "Tra cứu hướng dẫn sử dụng VIETQORA theo màn hình & sổ tay chuyên môn QLCL (Westgard, Six Sigma, ISO 13528, FEFO, CAPA, 2429-BYT, XNGTSD).",
            json!({
                "query": { "type": "string", "description": "Từ khóa cần tra cứu" },
                "current_route": { "type": "string", "description": "Đường dẫn màn hình hiện tại (VD: /iqc)" }
            }),
            &["query"],
        ),
        spec(
            "search_sop_and_knowledge",
            "Tìm kiếm tài liệu SOP nội bộ đang hiệu lực và bài viết kho tri thức của phòng xét nghiệm.",
            json!({ "query": { "type": "string", "description": "Mã SOP hoặc từ khóa tìm kiếm" } }),
            &["query"],
        ),
        spec(
            "search_sop_documents",
            "Tìm kiếm hybrid nội dung các SOP ACTIVE theo từ khóa hoặc mã SOP; chỉ trả trích dẫn an toàn, không trả s3_key hay PII.",
            json!({
                "query": { "type": "string", "description": "Từ khóa nội dung SOP" },
                "doc_code": { "type": "string", "description": "Mã SOP tùy chọn" },
                "limit": { "type": "integer", "minimum": 1, "maximum": 10, "default": 5 }
            }),
            &["query"],
        ),
        spec(
            "get_hard_locks_and_iqc_alerts",
            "Lấy danh sách máy đang bị Hard-Lock IQC và các cảnh báo/vi phạm Westgard trong ngày hoặc chưa xử lý.",
            json!({ "department": { "type": "string", "description": "Lọc tùy chọn theo khoa (VD: BIOCHEMISTRY, HEMATOLOGY)" } }),
            &[],
        ),
        spec(
            "get_inventory_alerts",
            inv_desc,
            json!({ "days_ahead": { "type": "integer", "description": "Số ngày cảnh báo cận HSD (mặc định 30, tối đa 365)" } }),
            &[],
        ),
        spec(
            "get_equipment_status",
            "Lấy tình trạng thiết bị (BROKEN, MAINTENANCE hoặc sắp/quá hạn hiệu chuẩn).",
            json!({ "status": { "type": "string", "description": "Lọc tùy chọn: ACTIVE, MAINTENANCE, BROKEN, RETIRED" } }),
            &[],
        ),
        spec(
            "get_eqa_overview",
            "Lấy tổng quan đợt Ngoại kiểm EQA sắp hạn nộp và các chỉ tiêu đánh giá WARNING/FAIL (đã loại trừ đợt VOID).",
            json!({ "days_ahead": { "type": "integer", "description": "Số ngày tới hạn nộp EQA (mặc định 30)" } }),
            &[],
        ),
        spec(
            "get_open_capas",
            "Lấy danh sách phiếu sự cố/SKPH/CAPA đang mở và các đầu việc hành động đã quá hạn.",
            json!({ "risk_level": { "type": "string", "description": "Lọc tùy chọn: LOW, MEDIUM, HIGH, CRITICAL" } }),
            &[],
        ),
        spec(
            "get_lab_shift_summary",
            "Tổng hợp nhanh 5 chỉ số ca trực: Hard-Lock, lỗi IQC hôm nay, lô cận/hết HSD, máy hỏng/bảo trì, CAPA/EQA cần xử lý.",
            json!({}),
            &[],
        ),
        spec(
            "get_validation_summary",
            "Tra cứu tóm tắt hồ sơ xác nhận phương pháp, sinh phẩm và hóa chất. Chỉ trả mã hồ sơ, trạng thái, chuẩn và chỉ số toàn vẹn, không trả dữ liệu chi tiết hoặc PII.",
            json!({
                "status": { "type": "string", "enum": ["DRAFT", "REVIEW", "APPROVED", "LOCKED", "REJECTED"] },
                "protocol_code": { "type": "string", "enum": ["EP15_A3", "ISO_20914_MU", "EP06_ED2", "EP28_A3C", "EP17_A2", "EP12_ED3", "EP09C", "EP26_ED2", "EP05_A3", "EP07_EP37", "EP10_A3", "CARRYOVER", "EP21_ED2", "EP24_A2", "EP34_DILUTION", "EP35_EP25_SAMPLE", "REAGENT_EP26_LOT", "REAGENT_EP12_RAPID", "REAGENT_EP25_STABILITY", "REAGENT_ISO11133_MEDIA", "REAGENT_M100_AST", "REAGENT_MM03_PCR"] },
                "limit": { "type": "integer", "minimum": 1, "maximum": 20, "default": 10 }
            }),
            &[],
        ),
    ]
}
