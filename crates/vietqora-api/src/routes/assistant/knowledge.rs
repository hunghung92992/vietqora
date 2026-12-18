//! Tra cứu Sổ tay HDSD nhúng (`search_app_guide`) và Kho SOP/Tri thức (`search_sop_and_knowledge`).
//!
//! Cưỡng chế phân quyền tài liệu Cấp 2: `VIEWER` và nhân viên thiếu `LAB_ADMIN` / `documents_editor`
//! BẮT BUỘC chỉ nhận SOP có `status = 'ACTIVE'`.

use chrono::Utc;
use serde_json::{Value, json};
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, RoleCode, TenantContext};

use crate::routes::mod014_equipment::escape_like;

use super::dto::Citation;
use super::knowledge_handbook::query_embedded_guide;
use super::quota::db_unavailable;
use super::tools::ToolExecution;

const MAX_KB_ROWS: i64 = 10;
const MAX_KB_QUERY_CHARS: usize = 120;

/// Chỉ `LAB_ADMIN` (hoặc tài khoản không phải `VIEWER` có `scoped_permissions.documents_editor`)
/// mới được xem SOP ngoài trạng thái `ACTIVE` (`DRAFT`, `PENDING`, `OBSOLETE`).
pub fn can_see_non_active_sop(ctx: &TenantContext) -> bool {
    !ctx.is_viewer() && (ctx.role == RoleCode::LabAdmin || ctx.scoped_permissions.documents_editor)
}

/// Tool 1: Tra cứu Sổ tay HDSD VIETQORA & Kiến thức QLCL (0 DB I/O).
pub fn execute_search_app_guide(
    ctx: &TenantContext,
    query: &str,
    current_route: Option<&str>,
) -> ToolExecution {
    let summary_json = query_embedded_guide(query, current_route, ctx.role);
    let reference = summary_json["matches"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v["title"].as_str())
        .map(ToOwned::to_owned);

    ToolExecution {
        tool_name: "search_app_guide",
        summary_json,
        citation: Citation {
            source_type: "APP_GUIDE".to_owned(),
            label: "Sổ tay HDSD & QLCL VIETQORA".to_owned(),
            reference,
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    }
}

/// Tool 7: Tìm kiếm SOP (`sop_documents`) và Tri thức (`knowledge_items`) bằng `unaccent` + `pg_trgm`.
pub async fn execute_search_sop_and_knowledge(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    query: &str,
) -> Result<ToolExecution, ApiError> {
    let trimmed: String = query.trim().chars().take(MAX_KB_QUERY_CHARS).collect();
    let allow_non_active = can_see_non_active_sop(ctx);
    let tenant_id = tx.tenant_id();
    let like_pat = if trimmed.is_empty() {
        "%".to_owned()
    } else {
        format!("%{}%", escape_like(&trimmed))
    };

    let sop_rows = sqlx::query(
        r#"
        SELECT doc_code, title, category, version, status,
               effective_date, next_review_date, iso2429_criteria
        FROM public.sop_documents
        WHERE tenant_id = $1
          AND ($2::bool OR status = 'ACTIVE')
          AND (
            $3 = ''
            OR public.unaccent(lower(doc_code || ' ' || title)) ILIKE public.unaccent(lower($4)) ESCAPE '\'
            OR public.similarity(public.unaccent(lower(title)), public.unaccent(lower($3))) > 0.15
          )
        ORDER BY
          CASE WHEN $3 = '' THEN 0.0
               ELSE public.similarity(public.unaccent(lower(doc_code || ' ' || title)), public.unaccent(lower($3)))
          END DESC,
          updated_at DESC
        LIMIT $5
        "#,
    )
    .bind(tenant_id)
    .bind(allow_non_active)
    .bind(&trimmed)
    .bind(&like_pat)
    .bind(MAX_KB_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("search_sop_documents", e))?;

    let mut sop_items = Vec::with_capacity(sop_rows.len());
    let mut first_ref: Option<String> = None;
    for row in sop_rows {
        let doc_code: String = row.try_get("doc_code").unwrap_or_default();
        let title: String = row.try_get("title").unwrap_or_default();
        let category: String = row.try_get("category").unwrap_or_default();
        let version: String = row.try_get("version").unwrap_or_default();
        let status: String = row.try_get("status").unwrap_or_default();
        let effective_date: Option<chrono::NaiveDate> =
            row.try_get("effective_date").ok().flatten();
        let next_review_date: Option<chrono::NaiveDate> =
            row.try_get("next_review_date").ok().flatten();
        let criteria: Vec<String> = row.try_get("iso2429_criteria").unwrap_or_default();

        if first_ref.is_none() {
            first_ref = Some(format!("{doc_code} ({version})"));
        }
        sop_items.push(json!({
            "doc_code": doc_code,
            "title": title,
            "category": category,
            "version": version,
            "status": status,
            "effective_date": effective_date.map(|d| d.to_string()),
            "next_review_date": next_review_date.map(|d| d.to_string()),
            "iso2429_criteria": criteria,
        }));
    }

    let kb_rows = sqlx::query(
        r#"
        SELECT module_code, title, slug, (tenant_id IS NULL) AS is_global,
               published_at,
               left(coalesce(content_json->>'summary', content_json->>'excerpt', ''), 280) AS excerpt
        FROM public.knowledge_items
        WHERE (tenant_id IS NULL OR tenant_id = $1)
          AND status = 'PUBLISHED'
          AND (
            $2 = ''
            OR public.unaccent(lower(title || ' ' || slug)) ILIKE public.unaccent(lower($3)) ESCAPE '\'
            OR public.similarity(public.unaccent(lower(title)), public.unaccent(lower($2))) > 0.15
          )
        ORDER BY
          CASE WHEN $2 = '' THEN 0.0
               ELSE public.similarity(public.unaccent(lower(title)), public.unaccent(lower($2)))
          END DESC,
          is_pinned DESC,
          published_at DESC NULLS LAST
        LIMIT $4
        "#,
    )
    .bind(tenant_id)
    .bind(&trimmed)
    .bind(&like_pat)
    .bind(MAX_KB_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("search_knowledge_items", e))?;

    let mut knowledge_list = Vec::with_capacity(kb_rows.len());
    for row in kb_rows {
        let module_code: String = row.try_get("module_code").unwrap_or_default();
        let title: String = row.try_get("title").unwrap_or_default();
        let slug: String = row.try_get("slug").unwrap_or_default();
        let is_global: bool = row.try_get("is_global").unwrap_or(false);
        let excerpt: String = row.try_get("excerpt").unwrap_or_default();
        if first_ref.is_none() {
            first_ref = Some(title.clone());
        }
        knowledge_list.push(json!({
            "module_code": module_code,
            "title": title,
            "slug": slug,
            "scope": if is_global { "GLOBAL" } else { "LAB_INTERNAL" },
            "excerpt": excerpt,
        }));
    }

    let summary_json: Value = json!({
        "query": trimmed,
        "sop_active_only": !allow_non_active,
        "sop_documents": sop_items,
        "knowledge_items": knowledge_list,
    });

    Ok(ToolExecution {
        tool_name: "search_sop_and_knowledge",
        summary_json,
        citation: Citation {
            source_type: "SOP_KNOWLEDGE".to_owned(),
            label: "Tài liệu SOP & Kho Tri thức".to_owned(),
            reference: first_ref,
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    use vietqora_domain::{LabStatus, ScopedPermissions};

    fn make_ctx(role: RoleCode, documents_editor: bool) -> TenantContext {
        TenantContext {
            tenant_id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            role,
            lab_status: LabStatus::Active,
            is_active: true,
            permission_flags: vec![],
            scoped_permissions: ScopedPermissions {
                documents_editor,
                ..ScopedPermissions::default()
            },
            super_session_id: None,
        }
    }

    #[test]
    fn app_guide_matches_vietnamese_diacritics_and_route() {
        let ctx = make_ctx(RoleCode::LabStaff, false);
        let res = execute_search_app_guide(&ctx, "hard lock", Some("/iqc"));
        let matches = res.summary_json["matches"].as_array().unwrap();
        assert_eq!(matches[0]["id"], "guide-iqc");

        let res_2429 = execute_search_app_guide(&ctx, "2429", None);
        let m2 = res_2429.summary_json["matches"].as_array().unwrap();
        assert_eq!(m2[0]["id"], "qlcl-fefo-capa-2429-mv");
    }

    #[test]
    fn app_guide_hides_write_and_approve_steps_for_viewer() {
        let viewer = make_ctx(RoleCode::Viewer, false);
        let res = execute_search_app_guide(&viewer, "nhập điểm mở khóa", Some("/iqc"));
        let text = res.summary_json.to_string();
        assert!(!text.contains("EMERGENCY_UNLOCK_HARDLOCK"));
        assert!(!text.contains("Nhập điểm IQC thủ công"));
    }

    #[test]
    fn validation_guide_is_visible_and_viewer_steps_remain_read_only() {
        let staff = make_ctx(RoleCode::LabStaff, false);
        let result =
            execute_search_app_guide(&staff, "22 chuẩn và Khung 9 Khối", Some("/validation"));
        let staff_text = result.summary_json.to_string();
        assert!(staff_text.contains("guide-validation"));
        assert!(staff_text.contains("Nạp dữ liệu ví dụ"));

        let viewer = make_ctx(RoleCode::Viewer, false);
        let read_only = execute_search_app_guide(&viewer, "22 chuẩn", Some("/validation"));
        let text = read_only.summary_json.to_string();
        assert!(text.contains("guide-validation"));
        assert!(text.contains("chỉ xem"));
        assert!(!text.contains("bấm [Tính toán & Lưu]"));
        assert!(!text.contains("thực hiện phê duyệt"));
    }

    #[test]
    fn validation_route_does_not_mix_guides_from_other_modules() {
        let staff = make_ctx(RoleCode::LabStaff, false);
        let result = execute_search_app_guide(&staff, "", Some("/validation"));
        let matches = result.summary_json["matches"].as_array();
        assert!(matches.is_some());
        assert!(matches.is_some_and(|items| {
            !items.is_empty() && items.iter().all(|item| item["route"] == "/validation")
        }));
    }

    #[test]
    fn sop_filter_forces_active_for_viewer_and_level2() {
        assert!(!can_see_non_active_sop(&make_ctx(RoleCode::Viewer, false)));
        assert!(!can_see_non_active_sop(&make_ctx(RoleCode::Viewer, true)));
        assert!(!can_see_non_active_sop(&make_ctx(
            RoleCode::LabStaff,
            false
        )));
        assert!(!can_see_non_active_sop(&make_ctx(RoleCode::Qa, false)));
        assert!(can_see_non_active_sop(&make_ctx(RoleCode::Qa, true)));
        assert!(can_see_non_active_sop(&make_ctx(RoleCode::LabAdmin, false)));
    }
}
